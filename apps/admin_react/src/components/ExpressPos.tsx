import React, { useMemo, useRef, useState } from 'react';
import { ScanLine, Minus, X, Printer } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Product } from '../api/types';

interface CartLine {
  product: Product;
  qty: number;
}

const PAYMENT_METHODS = ['CASH', 'UPI', 'CARD'] as const;
type PayMethod = (typeof PAYMENT_METHODS)[number];

const decodeJwtSub = (): string => {
  try {
    const token = localStorage.getItem('access_token') ?? '';
    let payload = token.split('.')[1] ?? '';
    payload += '='.repeat((4 - (payload.length % 4)) % 4);
    return JSON.parse(atob(payload.replace(/-/g, '+').replace(/_/g, '/'))).sub ?? '';
  } catch {
    return '';
  }
};

const money = (v: number) => `₹${v.toFixed(2)}`;

export const ExpressPos: React.FC<{ onDone?: () => void }> = ({ onDone }) => {
  const { data: products } = useApi<Product[]>('/products');
  const [query, setQuery] = useState('');
  const [cart, setCart] = useState<CartLine[]>([]);
  const [method, setMethod] = useState<PayMethod>('CASH');
  const [amount, setAmount] = useState('');
  const [amountDirty, setAmountDirty] = useState(false);
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  const [savedBill, setSavedBill] = useState<{ bill_no: string; total: number } | null>(null);
  const amountRef = useRef<HTMLInputElement>(null);

  // ── Search ────────────────────────────────────────────────────────────────
  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return (products ?? [])
      .filter((p) =>
        `${p.name} ${p.sku} ${p.barcode ?? ''}`.toLowerCase().includes(q),
      )
      .slice(0, 8);
  }, [query, products]);

  const addToCart = (p: Product) => {
    setError('');
    setSavedBill(null);
    setCart((rows) => {
      const idx = rows.findIndex((r) => r.product.id === p.id);
      if (idx >= 0) {
        return rows.map((r, i) => (i === idx ? { ...r, qty: r.qty + 1 } : r));
      }
      return [...rows, { product: p, qty: 1 }];
    });
    setQuery('');
  };

  const changeQty = (line: CartLine, qty: number) => {
    if (qty <= 0) {
      setCart((rows) => rows.filter((r) => r !== line));
      return;
    }
    setCart((rows) => rows.map((r) => (r === line ? { ...r, qty } : r)));
  };

  // ── Totals (exclusive GST, same as backend) ──────────────────────────────
  const subtotal = cart.reduce((s, l) => s + l.product.selling_price * l.qty, 0);
  const gst = cart.reduce(
    (s, l) => s + l.product.selling_price * l.qty * (l.product.gst_rate / 100),
    0,
  );
  const total = subtotal + gst;

  const tendered = amountDirty && amount.trim() !== '' ? Number(amount) : total;
  const remaining = tendered - total;
  const canSave =
    cart.length > 0 && !saving && !savedBill &&
    (amountDirty ? Number(amount) >= total - 0.005 : true);

  // ── Save bill ─────────────────────────────────────────────────────────────
  const saveBill = async () => {
    if (!canSave) {
      if (amountDirty && Number(amount) < total - 0.005) {
        setError(`Collected ${money(Number(amount))} is less than bill ${money(total)}.`);
      }
      return;
    }
    setSaving(true);
    setError('');
    try {
      const now = new Date();
      const stamp = `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, '0')}${String(now.getDate()).padStart(2, '0')}-${String(now.getHours()).padStart(2, '0')}${String(now.getMinutes()).padStart(2, '0')}${String(now.getSeconds()).padStart(2, '0')}`;
      const res = await apiClient.post<{
        sale: { bill_no: string; grand_total: number };
      }>('/sales', {
        bill_no: `WEB-${stamp}`,
        counter_id: 'WEB-01',
        cashier_id: decodeJwtSub(),
        payment_method: method,
        items: cart.map((l) => ({
          sku: l.product.sku,
          product_name: l.product.name,
          quantity: l.qty,
          unit_price: l.product.selling_price,
          gst_rate: l.product.gst_rate,
        })),
      });
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const body = res as any;
      const sale = body?.data?.sale ?? body?.sale;
      setSavedBill({
        bill_no: sale?.bill_no ?? '—',
        total: sale?.grand_total ?? total,
      });
      setCart([]);
      setAmount('');
      setAmountDirty(false);
      setMethod('CASH');
      onDone?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to save bill');
    } finally {
      setSaving(false);
    }
  };

  // ── Success receipt ───────────────────────────────────────────────────────
  if (savedBill) {
    return (
      <div style={{ textAlign: 'center', padding: '26px 10px' }}>
        <div style={{
          width: 58, height: 58, borderRadius: '50%',
          background: 'var(--accent-primary)', color: '#fff',
          fontSize: 30, fontWeight: 800, lineHeight: '58px', margin: '0 auto',
        }}>
          ✓
        </div>
        <h3 style={{ margin: '12px 0 2px', fontWeight: 800 }}>Bill saved</h3>
        <div style={{ fontFamily: 'monospace', color: 'var(--accent-primary)', fontWeight: 700 }}>
          {savedBill.bill_no}
        </div>
        <div className="tnum" style={{ fontSize: '1.9rem', fontWeight: 800, margin: '8px 0 16px' }}>
          {money(savedBill.total)}
        </div>
        <button
          className="btn btn-primary"
          style={{ width: '100%' }}
          onClick={() => setSavedBill(null)}
        >
          NEW BILL
        </button>
      </div>
    );
  }

  // ── Main UI ───────────────────────────────────────────────────────────────
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
      {/* Scan / search */}
      <div style={{ position: 'relative' }}>
        <ScanLine size={17} color="var(--text-muted)" style={{ position: 'absolute', left: 11, top: 12 }} />
        <input
          className="input-field"
          style={{ paddingLeft: 36, height: 42, fontSize: '0.95rem' }}
          placeholder="Scan barcode or search item…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && matches.length > 0) addToCart(matches[0]);
          }}
        />
        {matches.length > 0 && (
          <div style={{
            position: 'absolute', top: 'calc(100% + 4px)', left: 0, right: 0, zIndex: 20,
            background: 'var(--bg-surface)', border: '1px solid var(--border-light)',
            borderRadius: 10, boxShadow: 'var(--shadow-lg)', overflow: 'hidden',
          }}>
            {matches.map((p) => (
              <button
                key={p.id}
                onClick={() => addToCart(p)}
                style={{
                  display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10,
                  width: '100%', padding: '9px 13px', border: 'none',
                  background: 'transparent', cursor: 'pointer', textAlign: 'left',
                }}
              >
                <span>
                  <span style={{ display: 'block', fontSize: '0.86rem', fontWeight: 600 }}>{p.name}</span>
                  <span style={{ fontFamily: 'monospace', fontSize: '0.7rem', color: 'var(--text-muted)' }}>
                    {p.sku}{p.barcode ? ` · ${p.barcode}` : ''}
                  </span>
                </span>
                <span className="tnum" style={{ fontWeight: 700, whiteSpace: 'nowrap' }}>
                  {money(p.selling_price)}
                </span>
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Cart */}
      <div style={{
        border: '1px solid var(--border-light)', borderRadius: 10,
        minHeight: 130, maxHeight: 300, overflowY: 'auto',
      }}>
        {cart.length === 0 ? (
          <div style={{ padding: 26, textAlign: 'center', color: 'var(--text-muted)', fontSize: '0.84rem' }}>
            🧺 Cart empty — scan or pick an item
          </div>
        ) : (
          cart.map((line) => (
            <div
              key={line.product.id}
              style={{
                display: 'grid', gridTemplateColumns: '1fr auto auto auto',
                alignItems: 'center', gap: 8,
                padding: '8px 12px', borderBottom: '1px solid var(--border-light)',
              }}
            >
              <div>
                <div style={{ fontSize: '0.85rem', fontWeight: 600 }}>{line.product.name}</div>
                <div className="tnum" style={{ fontSize: '0.72rem', color: 'var(--text-muted)' }}>
                  {money(line.product.selling_price)} × {line.qty} · GST {line.product.gst_rate}%
                </div>
              </div>
              <button className="icon-btn" onClick={() => changeQty(line, line.qty - 1)} title="Less">
                <Minus size={14} />
              </button>
              <span className="tnum" style={{ minWidth: 22, textAlign: 'center', fontWeight: 700 }}>
                {line.qty}
              </span>
              <button
                className="icon-btn"
                onClick={() => changeQty(line, 0)}
                title="Remove"
                style={{ color: 'var(--status-error)' }}
              >
                <X size={14} />
              </button>
            </div>
          ))
        )}
      </div>

      {/* Totals */}
      <div style={{ fontSize: '0.85rem', display: 'flex', flexDirection: 'column', gap: 3 }}>
        <Row label="Subtotal" value={money(subtotal)} />
        <Row label={`GST`} value={money(gst)} />
        <div style={{ borderTop: '1px solid var(--border-medium)', marginTop: 4, paddingTop: 6 }}>
          <Row label={<strong>TOTAL</strong>} value={<span className="tnum" style={{ color: 'var(--accent-primary)', fontSize: '1.35rem', fontWeight: 800 }}>{money(total)}</span>} />
        </div>
      </div>

      {/* Payment */}
      <div style={{ display: 'flex', gap: 6 }}>
        {PAYMENT_METHODS.map((m) => (
          <button
            key={m}
            onClick={() => setMethod(m)}
            style={{
              flex: 1, padding: '9px 0', borderRadius: 8, cursor: 'pointer',
              fontFamily: 'inherit', fontSize: '0.8rem', fontWeight: 700,
              border: method === m ? 'none' : '1px solid var(--border-medium)',
              background: method === m ? 'var(--accent-gradient)' : 'transparent',
              color: method === m ? '#fff' : 'var(--text-secondary)',
            }}
          >
            {m === 'UPI' ? 'UPI / QR' : m}
          </button>
        ))}
      </div>

      <div>
        <div style={{ fontSize: '0.72rem', fontWeight: 700, letterSpacing: '0.06em', color: 'var(--text-muted)', marginBottom: 5 }}>
          AMOUNT COLLECTED ({method})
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
        {amountDirty && (
          <div
            className="tnum"
            style={{
              fontSize: '0.82rem', fontWeight: 700, marginTop: 5,
              color: remaining >= 0 ? 'var(--accent-primary)' : 'var(--status-error)',
            }}
          >
            {remaining >= 0 ? `Change ${money(remaining)}` : `Remaining ${money(-remaining)}`}
          </div>
        )}
      </div>

      {error && (
        <div style={{
          background: 'rgba(220,38,38,0.08)', color: 'var(--status-error)',
          fontSize: '0.82rem', padding: '9px 12px', borderRadius: 8,
        }}>
          {error}
        </div>
      )}

      <button
        className="btn btn-primary"
        disabled={!canSave}
        onClick={saveBill}
        style={{ padding: '13px 0', fontSize: '0.95rem' }}
      >
        <Printer size={16} style={{ verticalAlign: '-3px', marginRight: 7 }} />
        {saving ? 'Saving…' : `PRINT & SEND · ${money(total)}`}
      </button>
      {!amountDirty && (
        <div style={{ fontSize: '0.72rem', color: 'var(--text-muted)', textAlign: 'center' }}>
          Enter the collected amount (or tap FULL) before printing.
        </div>
      )}
    </div>
  );
};

const Row: React.FC<{ label: React.ReactNode; value: React.ReactNode }> = ({ label, value }) => (
  <div style={{ display: 'flex', justifyContent: 'space-between' }}>
    <span style={{ color: 'var(--text-secondary)' }}>{label}</span>
    <span className="tnum">{value}</span>
  </div>
);
