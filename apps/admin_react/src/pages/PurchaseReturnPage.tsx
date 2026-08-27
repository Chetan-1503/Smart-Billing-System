import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Purchase, PurchaseReturn, Supplier, Product } from '../api/types';
import { formatDateTime } from '../components/ui';

export const PurchaseReturnPage: React.FC = () => {
  const { data: returns, refetch } = useApi<PurchaseReturn[]>('/purchase-returns');
  const { data: suppliers } = useApi<Supplier[]>('/suppliers');
  const { data: purchases } = useApi<Purchase[]>('/purchases');
  const { data: products } = useApi<Product[]>('/products');
  const [modal, setModal] = useState(false);
  const [step, setStep] = useState<'select' | 'items' | 'confirm'>('select');
  const [form, setForm] = useState({
    purchase_id: '', supplier_id: '', return_type: 'DEFECTIVE', reason: '',
    items: [] as { product_id: string; quantity: string; unit_cost: string; reason: string }[],
  });
  const [saving, setSaving] = useState(false);
  const [selectedPurchase, setSelectedPurchase] = useState<Purchase | null>(null);
  const [detailId, setDetailId] = useState<string | null>(null);

  const openCreate = () => {
    setForm({ purchase_id: '', supplier_id: '', return_type: 'DEFECTIVE', reason: '', items: [] });
    setStep('select');
    setModal(true);
  };

  const onPurchaseSelect = (pid: string) => {
    const purchase = (purchases ?? []).find(p => p.id === pid);
    setSelectedPurchase(purchase ?? null);
    setForm(f => ({ ...f, purchase_id: pid, supplier_id: purchase?.supplier_id ?? '' }));
    if (purchase) setStep('items');
  };

  const addItem = () => {
    setForm(f => ({ ...f, items: [...f.items, { product_id: '', quantity: '1', unit_cost: '0', reason: '' }] }));
  };

  const removeItem = (idx: number) => {
    setForm(f => ({ ...f, items: f.items.filter((_, i) => i !== idx) }));
  };

  const updateItem = (idx: number, patch: Partial<typeof form.items[0]>) => {
    setForm(f => ({ ...f, items: f.items.map((item, i) => i === idx ? { ...item, ...patch } : item) }));
  };

  const submitReturn = async () => {
    if (!form.purchase_id || !form.supplier_id || form.items.length === 0) return;
    setSaving(true);
    try {
      await apiClient.post('/purchase-returns', {
        purchase_id: form.purchase_id,
        supplier_id: form.supplier_id,
        return_type: form.return_type,
        reason: form.reason || null,
        items: form.items.map(it => ({
          product_id: it.product_id,
          quantity: parseInt(it.quantity) || 0,
          unit_cost: parseFloat(it.unit_cost) || 0,
          reason: it.reason || null,
        })),
      });
      setModal(false);
      refetch();
    } catch (err) {
      alert(err instanceof Error ? err.message : 'Failed');
    } finally { setSaving(false); }
  };

  const grandTotal = form.items.reduce((s, it) => s + (parseInt(it.quantity) || 0) * (parseFloat(it.unit_cost) || 0), 0);

  return (
    <div className="animate-fade-in">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
        <div>
          <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Purchase Returns</h1>
          <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>Return goods to suppliers — deducts stock and adjusts supplier balance</p>
        </div>
        <button className="btn btn-primary" onClick={openCreate}>New Purchase Return</button>
      </div>

      <div className="glass-panel" style={{ padding: 0, overflow: 'hidden' }}>
        <table className="data-table">
          <thead><tr><th>Return No</th><th>Purchase</th><th>Supplier</th><th>Type</th><th>Amount</th><th>Date</th><th></th></tr></thead>
          <tbody>
            {(returns ?? []).map(r => {
              const supplier = (suppliers ?? []).find(s => s.id === r.supplier_id);
              return (
                <tr key={r.id}>
                  <td style={{ fontFamily: 'monospace', fontWeight: 600 }}>{r.return_no}</td>
                  <td style={{ fontSize: '0.8rem' }}>{r.purchase_id.slice(0, 8)}…</td>
                  <td>{supplier?.name ?? '—'}</td>
                  <td><span className="badge badge-warning">{r.return_type}</span></td>
                  <td className="tnum" style={{ fontWeight: 700 }}>₹{r.grand_total.toFixed(2)}</td>
                  <td style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>{formatDateTime(r.created_at)}</td>
                  <td><button className="btn btn-secondary" style={{ padding: '4px 10px' }} onClick={() => setDetailId(detailId === r.id ? null : r.id)}>View</button></td>
                </tr>
              );
            })}
            {(!returns || returns.length === 0) && (
              <tr><td colSpan={7} style={{ textAlign: 'center', padding: 40, color: 'var(--text-muted)' }}>No purchase returns yet</td></tr>
            )}
          </tbody>
        </table>
      </div>

      {/* Create modal */}
      {modal && (
        <div className="modal-overlay" onClick={() => setModal(false)}>
          <div className="modal" style={{ width: 680, maxHeight: '80vh', overflow: 'auto' }} onClick={e => e.stopPropagation()}>
            <h3 style={{ margin: 0 }}>New Purchase Return</h3>

            {step === 'select' && (
              <div style={{ marginTop: 16 }}>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 6 }}>RETURN TYPE</div>
                <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
                  {['DEFECTIVE', 'EXCESS', 'WRONG_DELIVERY', 'QUALITY'].map(t => (
                    <button key={t} className={`btn ${form.return_type === t ? 'btn-primary' : 'btn-secondary'}`} onClick={() => setForm(f => ({ ...f, return_type: t }))}>{t.replace('_', ' ')}</button>
                  ))}
                </div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 6 }}>SELECT PURCHASE *</div>
                <select className="input-field" style={{ width: '100%' }} value={form.purchase_id} onChange={e => onPurchaseSelect(e.target.value)}>
                  <option value="">— Select a purchase order —</option>
                  {(purchases ?? []).map(p => <option key={p.id} value={p.id}>{p.purchase_no} — ₹{p.grand_total.toFixed(2)} ({p.status})</option>)}
                </select>
                <div style={{ marginTop: 12 }}>
                  <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 6 }}>REASON</div>
                  <input className="input-field" style={{ width: '100%' }} placeholder="Reason for return..." value={form.reason} onChange={e => setForm(f => ({ ...f, reason: e.target.value }))} />
                </div>
              </div>
            )}

            {step === 'items' && (
              <div style={{ marginTop: 16 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 12 }}>
                  <div style={{ fontSize: '0.85rem', color: 'var(--text-secondary)' }}>Purchase: <strong>{selectedPurchase?.purchase_no}</strong> | Supplier: <strong>{(suppliers ?? []).find(s => s.id === form.supplier_id)?.name}</strong></div>
                  <button className="btn btn-secondary" onClick={() => setStep('select')}>Change</button>
                </div>

                {form.items.map((item, idx) => (
                  <div key={idx} style={{ display: 'grid', gridTemplateColumns: '2fr 80px 100px 1fr 36px', gap: 8, marginBottom: 8, alignItems: 'center' }}>
                    <select className="input-field" style={{ width: '100%' }} value={item.product_id} onChange={e => updateItem(idx, { product_id: e.target.value })}>
                      <option value="">Select product</option>
                      {(products ?? []).map(p => <option key={p.id} value={p.id}>{p.name}</option>)}
                    </select>
                    <input className="input-field tnum" inputMode="numeric" placeholder="Qty" value={item.quantity} onChange={e => updateItem(idx, { quantity: e.target.value })} />
                    <input className="input-field tnum" inputMode="decimal" placeholder="Rate" value={item.unit_cost} onChange={e => updateItem(idx, { unit_cost: e.target.value })} />
                    <input className="input-field" placeholder="Reason" value={item.reason} onChange={e => updateItem(idx, { reason: e.target.value })} />
                    <button className="btn btn-secondary" style={{ color: 'var(--status-error)', padding: '4px 8px' }} onClick={() => removeItem(idx)}>✕</button>
                  </div>
                ))}

                <button className="btn btn-secondary" style={{ marginTop: 4 }} onClick={addItem}>+ Add Item</button>

                {form.items.length > 0 && (
                  <div style={{ marginTop: 16, textAlign: 'right', fontSize: '1.1rem', fontWeight: 800 }}>
                    Total: ₹{grandTotal.toFixed(2)}
                  </div>
                )}
              </div>
            )}

            <div style={{ marginTop: 16, display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button className="btn btn-secondary" onClick={() => setModal(false)}>Cancel</button>
              {step === 'items' && (
                <button className="btn btn-primary" disabled={saving || form.items.length === 0 || !form.items.some(it => it.product_id)} onClick={submitReturn}>
                  {saving ? 'Processing...' : `Process Return — ₹${grandTotal.toFixed(2)}`}
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
