import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ShoppingBasket, X } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import { formatMoney as money } from './ui';
import { priceLine, toPaise, toRupees } from '../utils/money';
import type { Product, SaleResponse } from '../api/types';

interface CartLine {
  product: Product;
  qty: number;
  discountPercent: number;
}

interface HeldBill {
  label: string;
  lines: CartLine[];
  phone: string;
  savedAt: string;
}

const PAYMENT_METHODS = ['CASH', 'UPI', 'CARD'] as const;
type PayMethod = (typeof PAYMENT_METHODS)[number];

const HELD_KEY = 'smart_held_bills';

/** Held bills survive a page reload; a waiting customer should not have to be scanned twice. */
const loadHeld = (): HeldBill[] => {
  try {
    return JSON.parse(localStorage.getItem(HELD_KEY) ?? '[]') as HeldBill[];
  } catch {
    return [];
  }
};

const priceOf = (line: CartLine) => {
  const gross = toPaise(line.qty * line.product.selling_price);
  return priceLine(
    line.qty,
    line.product.selling_price,
    Math.round((gross * line.discountPercent) / 100),
    line.product.gst_rate,
  );
};

const qtyLabel = (line: CartLine) =>
  line.product.is_weighted ? line.qty.toFixed(3) : String(line.qty);

export const ExpressPos: React.FC = () => {
  const { data: products } = useApi<Product[]>('/products');
  const [query, setQuery] = useState('');
  const [cart, setCart] = useState<CartLine[]>([]);
  const [phone, setPhone] = useState('');
  const [method, setMethod] = useState<PayMethod>('CASH');
  const [amount, setAmount] = useState('');
  const [amountDirty, setAmountDirty] = useState(false);
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  const [receipt, setReceipt] = useState<{ bill_no: string; total: number; units: number; summary: string } | null>(null);
  const [held, setHeld] = useState<HeldBill[]>(loadHeld);
  const searchRef = useRef<HTMLInputElement>(null);
  const amountRef = useRef<HTMLInputElement>(null);
  const [active, setActive] = useState(0);

  // ── Search ────────────────────────────────────────────────────────────────
  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return (products ?? [])
      .filter((p) => `${p.name} ${p.sku} ${p.barcode ?? ''}`.toLowerCase().includes(q))
      .slice(0, 8);
  }, [query, products]);

  const addToCart = useCallback(
    (p: Product) => {
      setError('');
      setCart((rows) => {
        const idx = rows.findIndex((r) => r.product.id === p.id);
        if (idx >= 0) return rows.map((r, i) => (i === idx ? { ...r, qty: r.qty + 1 } : r));
        return [...rows, { product: p, qty: 1, discountPercent: 0 }];
      });
      setQuery('');
      searchRef.current?.focus();
    },
    [],
  );

  const patchLine = (line: CartLine, patch: Partial<CartLine>) =>
    setCart((rows) => rows.map((r) => (r === line ? { ...r, ...patch } : r)));

  const removeLine = (line: CartLine) => setCart((rows) => rows.filter((r) => r !== line));

  // ── Totals: shelf prices include GST; tax is shown, not added ────────────
  const priced = cart.map(priceOf);
  const sum = (pick: (line: ReturnType<typeof priceOf>) => number) =>
    toRupees(priced.reduce((total, line) => total + pick(line), 0));
  const subtotal = sum((l) => l.gross);
  const discount = sum((l) => l.discount);
  const gst = sum((l) => l.cgst + l.sgst);
  const total = sum((l) => l.net);
  // A weighed item counts as one item, whatever it weighs.
  const units = cart.reduce((count, l) => count + (l.product.is_weighted ? 1 : l.qty), 0);

  const tendered = amountDirty && amount.trim() !== '' ? Number(amount) : 0;
  const balance = tendered - total;
  const amountEntered = amountDirty && amount.trim() !== '' && Number(amount) > 0;

  useEffect(() => {
    localStorage.setItem(HELD_KEY, JSON.stringify(held));
  }, [held]);

  // ── Actions ───────────────────────────────────────────────────────────────
  const newBill = useCallback(() => {
    setCart([]);
    setPhone('');
    setAmount('');
    setAmountDirty(false);
    setMethod('CASH');
    setError('');
    setReceipt(null);
    searchRef.current?.focus();
  }, []);

  const holdBill = useCallback(() => {
    if (cart.length === 0) return;
    const label = `${new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })} · ${units} items · ${money(total)}`;
    setHeld((h) => [{ label, lines: cart, phone, savedAt: label }, ...h].slice(0, 20));
    setCart([]);
    setPhone('');
    setAmount('');
    setAmountDirty(false);
  }, [cart, phone, total, units]);

  const restoreHeld = useCallback((idx: number) => {
    const h = held[idx];
    if (!h) return;
    setHeld((list) => list.filter((_, i) => i !== idx));
    setCart(h.lines);
    setPhone(h.phone);
    setAmountDirty(false);
    setAmount('');
  }, [held]);

  const completeSale = useCallback(async () => {
    if (cart.length === 0 || saving || receipt) return;
    if (!amountEntered) {
      setError('Enter the collected amount before printing (click the amount box).');
      amountRef.current?.focus();
      return;
    }
    if (tendered < total - 0.005) {
      setError(`Collected ${money(tendered)} is less than bill ${money(total)}.`);
      return;
    }
    setSaving(true);
    setError('');
    try {
      const now = new Date();
      const stamp = `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, '0')}${String(now.getDate()).padStart(2, '0')}-${String(now.getHours()).padStart(2, '0')}${String(now.getMinutes()).padStart(2, '0')}${String(now.getSeconds()).padStart(2, '0')}`;
      const res = await apiClient.post<SaleResponse>('/sales', {
        bill_no: `WEB-${stamp}`,
        counter_id: 'WEB-01',
        customer_phone: phone.trim() || undefined,
        payment_method: method,
        items: cart.map((l) => ({
          sku: l.product.sku,
          product_name: l.product.name,
          quantity: l.qty,
          unit_price: l.product.selling_price,
          discount_amount: toRupees(priceOf(l).discount),
        })),
      });
      const { sale } = res.data;
      const change = tendered - total;
      setReceipt({
        bill_no: sale.bill_no,
        total: sale.grand_total,
        units,
        summary: `${method} ${money(Math.min(tendered, total))}${change > 0.005 ? `  •  Change ${money(change)}` : ''}`,
      });
      setCart([]);
      setPhone('');
      setAmount('');
      setAmountDirty(false);
      setMethod('CASH');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to save bill');
    } finally {
      setSaving(false);
    }
  }, [cart, saving, receipt, amountEntered, tendered, total, phone, method, units]);

  // ── Keyboard shortcuts (mirror the desktop POS) ──────────────────────────
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'F2') {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      } else if (e.key === 'F3') {
        e.preventDefault();
        if (matches.length > 0) addToCart(matches[0]);
      } else if (e.key === 'F4') {
        e.preventDefault();
        newBill();
      } else if (e.key === 'F6') {
        e.preventDefault();
        setCart([]);
      } else if (e.key === 'F8') {
        e.preventDefault();
        holdBill();
      } else if (e.key === 'F9') {
        e.preventDefault();
        void completeSale();
      } else if (e.key === 'F10') {
        e.preventDefault();
        if (held.length > 0) restoreHeld(0);
      } else if (e.key === 'Escape') {
        setQuery('');
        setError('');
        setReceipt(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [matches, addToCart, newBill, holdBill, completeSale, restoreHeld, held]);

  // ── Receipt overlay ───────────────────────────────────────────────────────
  if (receipt) {
    return (
      <div style={{
        position: 'fixed', inset: 0, zIndex: 60,
        background: 'rgba(15,23,42,0.55)', backdropFilter: 'blur(2px)',
        display: 'flex', alignItems: 'center', justifyContent: 'center',
      }}>
        <div className="glass-panel" style={{ width: 400, padding: 34, textAlign: 'center' }}>
          <div style={{
            width: 60, height: 60, borderRadius: '50%', margin: '0 auto',
            background: 'var(--status-success)', color: '#fff',
            fontSize: 32, fontWeight: 800, lineHeight: '60px',
          }}>
            ✓
          </div>
          <h3 style={{ margin: '13px 0 2px', color: 'var(--status-success)', fontWeight: 800 }}>
            SALE COMPLETED
          </h3>
          <div style={{ fontFamily: 'monospace', color: 'var(--accent-primary)', fontSize: '0.9rem' }}>
            {receipt.bill_no}
          </div>
          <div className="tnum" style={{ fontSize: '2.3rem', fontWeight: 800, margin: '12px 0 0' }}>
            {money(receipt.total)}
          </div>
          <div style={{ color: 'var(--text-muted)', fontSize: '0.8rem' }}>{receipt.units} items</div>
          <div style={{ color: 'var(--text-secondary)', fontSize: '0.8rem', marginTop: 8 }}>{receipt.summary}</div>
          <button className="btn btn-primary" style={{ width: '100%', marginTop: 20 }} onClick={newBill}>
            NEW BILL (F4)
          </button>
        </div>
      </div>
    );
  }

  // ── Billing workspace (mirrors the desktop POS) ──────────────────────────
  return (
    <div className="animate-fade-in pos-grid">
      {/* ── Left: cart ── */}
      <div className="glass-panel" style={{ padding: 14 }}>
        <div style={{ display: 'flex', gap: 10 }}>
          <input
            ref={searchRef}
            className="input-field"
            style={{ height: 44, fontSize: '1rem', flex: 1 }}
            placeholder="Scan a barcode, or type an item name or code"
            value={query}
            onChange={(e) => { setQuery(e.target.value); setActive(0); }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') {
                e.preventDefault();
                if (matches.length > 0) setActive((a) => Math.min(a + 1, matches.length - 1));
              } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                setActive((a) => Math.max(a - 1, 0));
              } else if (e.key === 'Enter') {
                if (matches[active]) addToCart(matches[active]);
              }
            }}
          />
          <button
            className="btn btn-primary"
            style={{ padding: '0 22px', fontWeight: 700 }}
            onClick={() => matches.length > 0 && addToCart(matches[0])}
          >
            ADD ITEM
          </button>
        </div>

        {/* search dropdown */}
        {matches.length > 0 && (
          <div style={{
            marginTop: 6, border: '1px solid var(--border-light)', borderRadius: 10,
            overflow: 'hidden', boxShadow: 'var(--shadow-lg)', background: 'var(--bg-surface)',
          }}>
            {matches.map((p, idx) => (
              <button
                key={p.id}
                onMouseEnter={() => setActive(idx)}
                onClick={() => addToCart(p)}
                style={{
                  display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10,
                  width: '100%', padding: '9px 13px', border: 'none',
                  background: active === idx ? 'var(--bg-surface-hover)' : 'transparent',
                  borderLeft: active === idx ? '4px solid var(--accent-primary)' : '4px solid transparent',
                  cursor: 'pointer', textAlign: 'left',
                }}
              >
                <span style={{ display: 'flex', gap: 10, alignItems: 'baseline', minWidth: 0 }}>
                  <span className="tnum" style={{ width: 18, textAlign: 'right', color: 'var(--text-muted)', fontSize: '0.78rem', flexShrink: 0 }}>{idx + 1}</span>
                  <span style={{ minWidth: 0 }}>
                    <span style={{ display: 'block', fontSize: '0.86rem', fontWeight: 600 }}>{p.name}</span>
                    <span style={{ fontFamily: 'monospace', fontSize: '0.7rem', color: 'var(--text-muted)' }}>
                      {p.sku}{p.barcode ? ` · ${p.barcode}` : ''} · stock {p.stock_quantity}
                    </span>
                  </span>
                </span>
                <span className="tnum" style={{ fontWeight: 700, whiteSpace: 'nowrap' }}>{money(p.selling_price)}</span>
              </button>
            ))}
          </div>
        )}

        {/* cart table */}
        <div style={{ marginTop: 12, overflowX: 'auto' }}>
          <table className="data-table">
            <thead>
              <tr>
                <th style={{ width: 56, textAlign: 'center' }}>SR NO</th>
                <th>ITEM NAME</th>
                <th style={{ width: 110 }}>SKU / CODE</th>
                <th style={{ width: 90 }}>QTY</th>
                <th style={{ width: 70 }}>UNIT</th>
                <th style={{ width: 90 }}>PRICE</th>
                <th style={{ width: 84 }}>DISC %</th>
                <th style={{ width: 100 }}>AMOUNT</th>
                <th style={{ width: 44 }}></th>
              </tr>
            </thead>
            <tbody>
              {cart.map((l, i) => (
                <tr key={l.product.id}>
                  <td style={{ color: 'var(--text-muted)', textAlign: 'center' }}>{i + 1}</td>
                  <td style={{ fontWeight: 600 }}>{l.product.name}</td>
                  <td style={{ fontFamily: 'monospace', fontSize: '0.75rem' }}>{l.product.sku}</td>
                  <td>
                    <div style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                      <button className="btn btn-secondary" aria-label={`One less ${l.product.name}`} style={{ padding: '1px 8px' }} onClick={() => l.qty > 1 ? patchLine(l, { qty: l.qty - 1 }) : removeLine(l)}>−</button>
                      {l.product.is_weighted ? (
                        <input
                          key={l.qty}
                          className="input-field tnum"
                          aria-label={`Weight of ${l.product.name}`}
                          style={{ padding: '3px 6px', textAlign: 'center', width: 70 }}
                          inputMode="decimal"
                          defaultValue={qtyLabel(l)}
                          onBlur={(e) => {
                            const weight = Math.round(Number(e.target.value) * 1000) / 1000;
                            if (weight > 0) patchLine(l, { qty: weight });
                            else e.target.value = qtyLabel(l);
                          }}
                          onKeyDown={(e) => { if (e.key === 'Enter') e.currentTarget.blur(); }}
                        />
                      ) : (
                        <span className="tnum" style={{ minWidth: 22, textAlign: 'center', fontWeight: 700 }}>{l.qty}</span>
                      )}
                      <button aria-label={`One more ${l.product.name}`} className="btn btn-secondary" style={{ padding: '1px 8px' }} onClick={() => patchLine(l, { qty: l.qty + 1 })}>+</button>
                    </div>
                  </td>
                  <td style={{ color: 'var(--text-muted)' }}>{l.product.is_weighted ? 'kg' : 'pcs'}</td>
                  <td className="tnum" style={{ textAlign: 'right' }}>{money(l.product.selling_price)}</td>
                  <td>
                    <input
                      className="input-field tnum"
                      style={{ padding: '3px 6px', textAlign: 'center', width: 62 }}
                      inputMode="decimal"
                      value={l.discountPercent || ''}
                      placeholder="0"
                      onChange={(e) => patchLine(l, { discountPercent: Math.max(0, Math.min(100, Number(e.target.value) || 0)) })}
                    />
                  </td>
                  <td className="tnum" style={{ textAlign: 'right', fontWeight: 700, color: 'var(--accent-primary)' }}>
                    {money(toRupees(priced[i].net))}
                  </td>
                  <td>
                    <button
                      className="btn btn-secondary"
                      style={{ padding: '2px 8px', color: 'var(--status-error)' }}
                      onClick={() => removeLine(l)}
                    >
                      <X size={13} />
                    </button>
                  </td>
                </tr>
              ))}
              {cart.length === 0 && (
                <tr>
                  <td colSpan={9} style={{ textAlign: 'center', padding: 34 }}>
                    <ShoppingBasket size={34} color="var(--text-muted)" />
                    <div style={{ fontWeight: 700, color: 'var(--text-secondary)', marginTop: 6 }}>The basket is empty</div>
                    <div style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>Scan a barcode or search for an item</div>
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* ── Right: bill summary ── */}
      <div className="glass-panel" style={{ padding: 16 }}>
        <h3 style={{ margin: 0, fontWeight: 800, fontSize: '0.95rem' }}>BILL SUMMARY</h3>
        <div style={{ marginTop: 12, fontSize: '0.85rem', display: 'flex', flexDirection: 'column', gap: 4 }}>
          <Row label="Items" value={String(units)} />
          <Row label="Subtotal" value={money(subtotal)} />
          <Row label="Discount" value={`−${money(discount)}`} />
          <Row label="GST (included)" value={money(gst)} />
          <div style={{ borderTop: '1px solid var(--border-medium)', margin: '8px 0', paddingTop: 8 }}>
            <div style={{ fontSize: '0.7rem', fontWeight: 700, letterSpacing: '0.06em', color: 'var(--text-muted)' }}>
              TOTAL AMOUNT
            </div>
            <div className="tnum" style={{ fontSize: '2rem', fontWeight: 800, color: 'var(--accent-primary)', lineHeight: 1.15 }}>
              {money(total)}
            </div>
          </div>
        </div>

        <div style={{ marginTop: 4 }}>
          <div style={{ fontSize: '0.7rem', fontWeight: 700, letterSpacing: '0.06em', color: 'var(--text-muted)', marginBottom: 6 }}>
            CUSTOMER PHONE (OPTIONAL)
          </div>
          <input
            className="input-field"
            placeholder="Enter customer phone"
            value={phone}
            onChange={(e) => setPhone(e.target.value)}
          />
        </div>

        <div style={{ marginTop: 14 }}>
          <div style={{ fontSize: '0.7rem', fontWeight: 700, letterSpacing: '0.06em', color: 'var(--text-muted)', marginBottom: 7 }}>
            PAYMENT METHOD
          </div>
          <div style={{ display: 'flex', gap: 6 }}>
            {PAYMENT_METHODS.map((m) => (
              <button
                key={m}
                onClick={() => setMethod(m)}
                style={{
                  flex: 1, padding: '9px 0', borderRadius: 8, cursor: 'pointer',
                  fontFamily: 'inherit', fontSize: '0.78rem', fontWeight: 700,
                  border: method === m ? 'none' : '1px solid var(--border-medium)',
                  background: method === m ? 'var(--accent-gradient)' : 'transparent',
                  color: method === m ? '#fff' : 'var(--text-secondary)',
                }}
              >
                {m === 'UPI' ? 'UPI / QR' : m}
              </button>
            ))}
          </div>

          <div style={{ marginTop: 10 }}>
            <div style={{ fontSize: '0.7rem', fontWeight: 700, letterSpacing: '0.06em', color: 'var(--text-muted)', marginBottom: 6 }}>
              {method === 'CASH' ? 'CASH RECEIVED' : `${method} / ONLINE AMOUNT`}
            </div>
            <div style={{ display: 'flex', gap: 8 }}>
              <input
                ref={amountRef}
                className="input-field tnum"
                style={{ height: 40, fontSize: '1rem' }}
                inputMode="decimal"
                placeholder={total.toFixed(2)}
                value={amount}
                onChange={(e) => { setAmount(e.target.value); setAmountDirty(true); }}
              />
              <button
                className="btn btn-secondary"
                onClick={() => { setAmount(total.toFixed(2)); setAmountDirty(true); }}
              >
                FULL
              </button>
            </div>
            {amountEntered && (
              <div
                className="tnum"
                style={{
                  marginTop: 6, fontSize: '1.05rem', fontWeight: 800, textAlign: 'right',
                  color: balance >= 0 ? 'var(--status-success)' : 'var(--status-warning)',
                }}
              >
                {balance >= 0 ? `CHANGE ${money(balance)}` : `REMAINING ${money(-balance)}`}
              </div>
            )}
          </div>
        </div>

        {error && (
          <div style={{
            marginTop: 10, background: 'rgba(220,38,38,0.08)', color: 'var(--status-error)',
            fontSize: '0.82rem', padding: '9px 12px', borderRadius: 8,
          }}>
            {error}
          </div>
        )}

        <button
          className="btn btn-primary"
          disabled={cart.length === 0 || saving || !amountEntered || tendered < total - 0.005}
          onClick={completeSale}
          style={{ width: '100%', marginTop: 14, padding: '15px 0', fontSize: '1rem', fontWeight: 700 }}
        >
          {saving ? 'SAVING…' : `COMPLETE SALE (F9)   ${money(total)}`}
        </button>
        {held.length > 0 && (
          <div style={{ marginTop: 10 }}>
            <div style={{ fontSize: '0.7rem', fontWeight: 700, letterSpacing: '0.06em', color: 'var(--text-muted)', marginBottom: 5 }}>
              HELD BILLS ({held.length}) — F10 RESTORES LATEST
            </div>
            {held.slice(0, 3).map((h, idx) => (
              <button
                key={h.savedAt + idx}
                className="btn btn-secondary"
                style={{ width: '100%', justifyContent: 'space-between', marginBottom: 4, fontSize: '0.75rem' }}
                onClick={() => restoreHeld(idx)}
              >
                <span>{h.label}</span>
                <span>Restore</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};

const Row: React.FC<{ label: string; value: string }> = ({ label, value }) => (
  <div style={{ display: 'flex', justifyContent: 'space-between' }}>
    <span style={{ color: 'var(--text-secondary)' }}>{label}</span>
    <span className="tnum" style={{ fontWeight: 600 }}>{value}</span>
  </div>
);
