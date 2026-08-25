import React, { useMemo, useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Product, Purchase, PurchaseResponse, Supplier } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader, formatDateTime, formatMoney } from '../components/ui';
import { Plus, ScanLine } from 'lucide-react';

const DEFAULT_STORE_ID = '00000000-0000-0000-0000-000000000001';

interface ItemRow {
  product_id: string;
  quantity_ordered: string;
  unit_cost: string;
  gst_rate: string;
}

const EMPTY_ITEM: ItemRow = { product_id: '', quantity_ordered: '1', unit_cost: '', gst_rate: '18' };

export const PurchasesPage: React.FC = () => {
  const { data: purchases, isLoading, error, refetch } = useApi<Purchase[]>('/purchases');
  const { data: suppliers } = useApi<Supplier[]>('/suppliers');
  const { data: products } = useApi<Product[]>('/products');

  const [banner, setBanner] = useState('');
  const [showCreate, setShowCreate] = useState(false);
  const [detail, setDetail] = useState<PurchaseResponse | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [receivingId, setReceivingId] = useState('');

  const [purchaseNo, setPurchaseNo] = useState('');
  const [supplierId, setSupplierId] = useState('');
  const [items, setItems] = useState<ItemRow[]>([{ ...EMPTY_ITEM }]);
  const [saving, setSaving] = useState(false);
  const [scanCode, setScanCode] = useState('');
  const [scanBusy, setScanBusy] = useState(false);
  const [scanMsg, setScanMsg] = useState('');

  const storeId = useMemo(
    () => purchases?.[0]?.store_id ?? DEFAULT_STORE_ID,
    [purchases],
  );

  const openCreate = () => {
    setPurchaseNo(`PO-${Date.now().toString().slice(-8)}`);
    setSupplierId(suppliers?.[0]?.id ?? '');
    setItems([{ ...EMPTY_ITEM }]);
    setShowCreate(true);
  };

  const setItem = (idx: number, patch: Partial<ItemRow>) =>
    setItems((rows) => rows.map((r, i) => (i === idx ? { ...r, ...patch } : r)));

  const addProductToItem = (idx: number) => {
    const p = products?.find((x) => x.id === items[idx].product_id);
    setItem(idx, p ? { unit_cost: String(p.cost_price), gst_rate: String(p.gst_rate) } : {});
  };

  // Barcode gun / typed code → resolve product → fill a line automatically.
  const scanAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    const code = scanCode.trim();
    if (!code || scanBusy) return;
    setScanBusy(true);
    setScanMsg('');
    try {
      const res = await apiClient.get<Product>(`/products/barcode/${encodeURIComponent(code)}`);
      const p = res.data;
      if (!p?.id) throw new Error('not found');
      const existingIdx = items.findIndex((it) => it.product_id === p.id);
      if (existingIdx >= 0) {
        setItem(existingIdx, {
          quantity_ordered: String(Number(items[existingIdx].quantity_ordered || 0) + 1),
          unit_cost: String(p.cost_price),
          gst_rate: String(p.gst_rate),
        });
        setScanMsg(`+1 ${p.name} (now ×${Number(items[existingIdx].quantity_ordered) + 1})`);
      } else {
        const emptyIdx = items.findIndex((it) => !it.product_id);
        const row = { product_id: p.id, quantity_ordered: '1', unit_cost: String(p.cost_price), gst_rate: String(p.gst_rate) };
        if (emptyIdx >= 0) setItem(emptyIdx, row);
        else setItems((rows) => [...rows, row]);
        setScanMsg(`Added ${p.name}`);
      }
      setScanCode('');
    } catch {
      setScanMsg(`No product for barcode ${code}`);
    } finally {
      setScanBusy(false);
    }
  };

  const orderTotal = useMemo(
    () =>
      items.reduce(
        (sum, it) => sum + (it.product_id ? Number(it.quantity_ordered || 0) * Number(it.unit_cost || 0) : 0),
        0,
      ),
    [items],
  );

  const submitCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!supplierId) {
      setBanner('Select a supplier');
      return;
    }
    const validItems = items
      .filter((it) => it.product_id && Number(it.quantity_ordered) > 0 && Number(it.unit_cost) >= 0)
      .map((it) => ({
        product_id: it.product_id,
        quantity_ordered: Math.trunc(Number(it.quantity_ordered)),
        unit_cost: Number(it.unit_cost),
        gst_rate: it.gst_rate.trim() === '' ? undefined : Number(it.gst_rate),
      }));
    if (validItems.length === 0) {
      setBanner('Add at least one item with a product and quantity');
      return;
    }
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post('/purchases', {
        purchase_no: purchaseNo.trim(),
        supplier_id: supplierId,
        store_id: storeId,
        items: validItems,
      });
      setShowCreate(false);
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to create purchase order');
    } finally {
      setSaving(false);
    }
  };

  const receive = async (p: Purchase) => {
    setReceivingId(p.id);
    setBanner('');
    try {
      await apiClient.post(`/purchases/${p.id}/receive`);
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to receive purchase');
    } finally {
      setReceivingId('');
    }
  };

  const openDetail = async (p: Purchase) => {
    setLoadingDetail(true);
    try {
      const res = await apiClient.get<PurchaseResponse>(`/purchases/${p.id}`);
      setDetail(res.data);
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to load purchase');
    } finally {
      setLoadingDetail(false);
    }
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Purchases"
        subtitle="Purchase orders and goods receipts"
        actions={
          <button className="btn btn-primary" onClick={openCreate}>
            <Plus size={16} /> New Purchase Order
          </button>
        }
      />

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading || loadingDetail ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading purchases…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>PO No</th>
                  <th>Supplier</th>
                  <th>Status</th>
                  <th>Subtotal</th>
                  <th>Tax</th>
                  <th>Discount</th>
                  <th>Grand Total</th>
                  <th>Created</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(purchases ?? []).map((p) => (
                  <tr key={p.id} className="clickable" onClick={() => openDetail(p)}>
                    <td style={{ fontFamily: 'monospace' }}>{p.purchase_no}</td>
                    <td>{suppliers?.find((s) => s.id === p.supplier_id)?.name ?? p.supplier_id.slice(0, 8)}</td>
                    <td><Badge label={p.status} /></td>
                    <td>{formatMoney(p.subtotal)}</td>
                    <td>{formatMoney(p.tax_amount)}</td>
                    <td>{formatMoney(p.discount_amount)}</td>
                    <td style={{ fontWeight: 600 }}>{formatMoney(p.grand_total)}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(p.created_at)}</td>
                    <td onClick={(e) => e.stopPropagation()}>
                      {p.status === 'ORDERED' && (
                        <button
                          className="btn btn-primary"
                          style={{ padding: '4px 12px' }}
                          disabled={receivingId === p.id}
                          onClick={() => receive(p)}
                        >
                          {receivingId === p.id ? 'Receiving…' : 'Receive'}
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
                {!isLoading && (purchases ?? []).length === 0 && (
                  <tr>
                    <td colSpan={9} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>
                      No purchase orders yet
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {showCreate && (
        <Modal title="New Purchase Order" onClose={() => setShowCreate(false)} width={720}>
          <form onSubmit={submitCreate}>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', columnGap: 'var(--space-4)' }}>
              <div className="input-group">
                <label className="input-label">PO Number *</label>
                <input className="input-field" value={purchaseNo} onChange={(e) => setPurchaseNo(e.target.value)} required />
              </div>
              <div className="input-group">
                <label className="input-label">Supplier *</label>
                <select className="input-field" value={supplierId} onChange={(e) => setSupplierId(e.target.value)} required>
                  <option value="" disabled>Select supplier…</option>
                  {(suppliers ?? []).map((s) => (
                    <option key={s.id} value={s.id}>{s.name}</option>
                  ))}
                </select>
              </div>
            </div>

            <h3 style={{ fontSize: '0.9rem', fontWeight: 600, margin: 'var(--space-2) 0 var(--space-3)' }}>Items</h3>

            {/* Barcode scan / quick add */}
            <form onSubmit={scanAdd} style={{ display: 'flex', gap: 8, marginBottom: 'var(--space-2)' }}>
              <div style={{ position: 'relative', flex: 1 }}>
                <ScanLine size={15} color="var(--text-muted)" style={{ position: 'absolute', left: 10, top: 11 }} />
                <input
                  className="input-field"
                  style={{ paddingLeft: 32 }}
                  placeholder="Scan barcode or type code → Enter"
                  value={scanCode}
                  onChange={(e) => setScanCode(e.target.value)}
                />
              </div>
              <button type="submit" className="btn btn-secondary" disabled={scanBusy || !scanCode.trim()}>
                {scanBusy ? '…' : 'Add'}
              </button>
            </form>
            {scanMsg && (
              <div style={{ fontSize: '0.78rem', color: scanMsg.startsWith('No product') ? 'var(--status-error)' : 'var(--accent-primary)', marginBottom: 'var(--space-2)' }}>
                {scanMsg}
              </div>
            )}

            {items.map((item, idx) => (
              <div key={idx} style={{ display: 'grid', gridTemplateColumns: '2fr 1fr 1fr 1fr auto', gap: 'var(--space-2)', marginBottom: 'var(--space-2)' }}>
                <select
                  className="input-field"
                  value={item.product_id}
                  onChange={(e) => { setItem(idx, { product_id: e.target.value }); }}
                  onBlur={() => addProductToItem(idx)}
                  required
                >
                  <option value="" disabled>Select product…</option>
                  {(products ?? []).map((p) => (
                    <option key={p.id} value={p.id}>{p.sku} — {p.name}</option>
                  ))}
                </select>
                <input
                  className="input-field"
                  type="number"
                  min="1"
                  step="1"
                  placeholder="Qty"
                  value={item.quantity_ordered}
                  onChange={(e) => setItem(idx, { quantity_ordered: e.target.value })}
                  required
                />
                <input
                  className="input-field"
                  type="number"
                  min="0"
                  step="0.01"
                  placeholder="Unit cost ₹"
                  value={item.unit_cost}
                  onChange={(e) => setItem(idx, { unit_cost: e.target.value })}
                  required
                />
                <input
                  className="input-field"
                  type="number"
                  min="0"
                  max="100"
                  step="0.01"
                  placeholder="GST %"
                  value={item.gst_rate}
                  onChange={(e) => setItem(idx, { gst_rate: e.target.value })}
                />
                <button
                  type="button"
                  className="btn btn-danger"
                  style={{ padding: '4px 10px' }}
                  disabled={items.length === 1}
                  onClick={() => setItems((rows) => rows.filter((_, i) => i !== idx))}
                >
                  ✕
                </button>
              </div>
            ))}
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', margin: 'var(--space-2) 0 var(--space-4)' }}>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setItems((rows) => [...rows, { ...EMPTY_ITEM }])}
              >
                + Add Item
              </button>
              <div className="tnum" style={{ fontSize: '0.95rem' }}>
                <span style={{ color: 'var(--text-secondary)' }}>Order total: </span>
                <strong style={{ color: 'var(--accent-primary)' }}>{formatMoney(orderTotal)}</strong>
              </div>
            </div>

            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Creating…' : 'Create Purchase Order'}
            </button>
          </form>
        </Modal>
      )}

      {detail && (
        <Modal title={`PO ${detail.purchase.purchase_no}`} onClose={() => setDetail(null)} width={640}>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 'var(--space-2)', marginBottom: 'var(--space-4)' }}>
            <div><span style={{ color: 'var(--text-secondary)' }}>Status:</span> <Badge label={detail.purchase.status} /></div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Created:</span> {formatDateTime(detail.purchase.created_at)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Subtotal:</span> {formatMoney(detail.purchase.subtotal)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Tax:</span> {formatMoney(detail.purchase.tax_amount)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Discount:</span> {formatMoney(detail.purchase.discount_amount)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Grand Total:</span> <strong>{formatMoney(detail.purchase.grand_total)}</strong></div>
          </div>
          <table className="data-table">
            <thead>
              <tr>
                <th>Product</th>
                <th>Ordered</th>
                <th>Received</th>
                <th>Unit Cost</th>
                <th>Line Total</th>
              </tr>
            </thead>
            <tbody>
              {detail.items.map((it) => {
                const prod = products?.find((p) => p.id === it.product_id);
                return (
                  <tr key={it.id}>
                    <td>{prod ? `${prod.sku} — ${prod.name}` : it.product_id.slice(0, 8)}</td>
                    <td>{it.quantity_ordered}</td>
                    <td>{it.quantity_received}</td>
                    <td>{formatMoney(it.unit_cost)}</td>
                    <td>{formatMoney(it.line_total)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </Modal>
      )}
    </div>
  );
};
