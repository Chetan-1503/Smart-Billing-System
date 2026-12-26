import React, { useState } from 'react';
import { Search, RotateCcw } from 'lucide-react';
import { apiClient } from '../api/client';
import type { Sale, SaleItem, ReturnRecord } from '../api/types';
import { formatDateTime, formatMoney } from '../components/ui';

export const SalesReturnPage: React.FC = () => {
  const [searchBill, setSearchBill] = useState('');
  const [foundSale, setFoundSale] = useState<Sale | null>(null);
  const [saleItems, setSaleItems] = useState<SaleItem[]>([]);
  const [selectedItems, setSelectedItems] = useState<{ item: SaleItem; qty: string }[]>([]);
  const [refundMethod, setRefundMethod] = useState('CASH');
  const [reason, setReason] = useState('');
  const [saving, setSaving] = useState(false);
  const [result, setResult] = useState<ReturnRecord | null>(null);

  const searchSale = async () => {
    if (!searchBill.trim()) return;
    try {
      const salesRes = await apiClient.get<Sale[]>(`/sales?search=${encodeURIComponent(searchBill.trim())}`);
      const sales = (salesRes as unknown as { data: Sale[] }).data ?? [];
      if (sales.length === 0) { alert('No sale found'); return; }
      const sale = sales[0];
      setFoundSale(sale);
      const itemsRes = await apiClient.get<SaleItem[]>(`/sales/${sale.id}`);
      const resp = (itemsRes as unknown as { data: { items: SaleItem[] } }).data;
      setSaleItems(resp?.items ?? []);
      setSelectedItems([]);
    } catch {
      alert('Sale not found');
    }
  };

  const toggleItem = (item: SaleItem) => {
    setSelectedItems(prev => {
      const exists = prev.find(s => s.item.id === item.id);
      if (exists) return prev.filter(s => s.item.id !== item.id);
      return [...prev, { item, qty: String(item.quantity) }];
    });
  };

  const updateQty = (itemId: string, qty: string) => {
    setSelectedItems(prev => prev.map(s => s.item.id === itemId ? { ...s, qty } : s));
  };

  // Estimate only: the server works out the refund from what was actually paid.
  const refundFor = (item: SaleItem, qty: string) => (Number(qty) || 0) * (item.line_total / item.quantity);
  const refundTotal = selectedItems.reduce((sum, s) => sum + refundFor(s.item, s.qty), 0);

  const processReturn = async () => {
    if (!foundSale || selectedItems.length === 0) return;
    setSaving(true);
    try {
      const res = await apiClient.post('/returns', {
        original_sale_id: foundSale.id,
        return_type: 'REFUND',
        refund_method: refundMethod,
        reason: reason || null,
        items: selectedItems.map(s => ({
          sale_item_id: s.item.id,
          quantity: Number(s.qty) || 0,
        })),
      });
      const resp = (res as unknown as { data: { return_record: ReturnRecord } }).data;
      setResult(resp?.return_record ?? null);
    } catch (err) {
      alert(err instanceof Error ? err.message : 'Failed');
    } finally { setSaving(false); }
  };

  if (result) {
    return (
      <div className="animate-fade-in" style={{ maxWidth: 500, margin: '40px auto' }}>
        <div className="glass-panel" style={{ padding: 34, textAlign: 'center' }}>
          <div style={{ width: 60, height: 60, borderRadius: '50%', margin: '0 auto', background: 'var(--status-success)', color: '#fff', fontSize: 32, fontWeight: 800, lineHeight: '60px' }}>✓</div>
          <h2 style={{ margin: '13px 0 2px', color: 'var(--status-success)' }}>Sales Return Processed</h2>
          <div style={{ fontFamily: 'monospace', color: 'var(--accent-primary)' }}>{result.return_no}</div>
          <div className="tnum" style={{ fontSize: '2rem', fontWeight: 800, margin: '12px 0' }}>{formatMoney(result.grand_total)}</div>
          <button className="btn btn-primary" style={{ width: '100%', marginTop: 16 }} onClick={() => { setResult(null); setFoundSale(null); setSelectedItems([]); setSearchBill(''); }}>
            Process Another Return
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="animate-fade-in">
      <div style={{ marginBottom: 16 }}>
        <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Sales Return / Refund</h1>
        <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>Locate original invoice → select items to return → process refund</p>
      </div>

      {/* Search */}
      <div className="glass-panel" style={{ padding: 14, marginBottom: 16 }}>
        <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 6 }}>FIND INVOICE</div>
        <div style={{ display: 'flex', gap: 8 }}>
          <Search size={16} style={{ marginTop: 10, color: 'var(--text-muted)' }} />
          <input className="input-field" style={{ flex: 1 }} placeholder="Enter bill number or customer phone..." value={searchBill} onChange={e => setSearchBill(e.target.value)} onKeyDown={e => e.key === 'Enter' && searchSale()} />
          <button className="btn btn-primary" onClick={searchSale}>Search</button>
        </div>
      </div>

      {foundSale && (
        <>
          {/* Sale info */}
          <div className="glass-panel" style={{ padding: 14, marginBottom: 16 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <div>
                <div style={{ fontWeight: 700 }}>{foundSale.bill_no}</div>
                <div style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>{formatDateTime(foundSale.created_at)} | {foundSale.customer_phone ?? 'Walk-in'}</div>
              </div>
              <div style={{ textAlign: 'right' }}>
                <div className="tnum" style={{ fontWeight: 800, color: 'var(--accent-primary)' }}>{formatMoney(foundSale.grand_total)}</div>
                <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>{foundSale.payment_method ?? 'CASH'}</div>
              </div>
            </div>
          </div>

          {/* Select items to return */}
          <div className="glass-panel" style={{ padding: 14, marginBottom: 16 }}>
            <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 10 }}>SELECT ITEMS TO RETURN</div>
            <table className="data-table">
              <thead><tr><th style={{ width: 40 }}></th><th>Item</th><th>Qty Sold</th><th>Paid / unit</th><th>Return Qty</th><th>Refund</th></tr></thead>
              <tbody>
                {saleItems.map(item => {
                  const selected = selectedItems.find(s => s.item.id === item.id);
                  return (
                    <tr key={item.id} style={{ background: selected ? 'rgba(22,163,74,0.04)' : undefined }}>
                      <td><input type="checkbox" checked={!!selected} onChange={() => toggleItem(item)} style={{ width: 16, height: 16, accentColor: 'var(--accent-primary)' }} /></td>
                      <td style={{ fontWeight: 600 }}>{item.product_name}</td>
                      <td className="tnum">{item.quantity}</td>
                      <td className="tnum">{formatMoney(item.line_total / item.quantity)}</td>
                      <td>
                        {selected && (
                          <input className="input-field tnum" style={{ width: 70, padding: '4px 8px' }} inputMode="decimal" value={selected.qty} onChange={e => updateQty(item.id, e.target.value)} />
                        )}
                      </td>
                      <td className="tnum" style={{ fontWeight: 600 }}>
                        {selected ? formatMoney(refundFor(item, selected.qty)) : '—'}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>

            {selectedItems.length > 0 && (
              <div style={{ marginTop: 16, display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 12, alignItems: 'end' }}>
                <div>
                  <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>REFUND METHOD</div>
                  <div style={{ display: 'flex', gap: 4 }}>
                    {['CASH', 'UPI', 'CARD', 'CREDIT_NOTE'].map(m => (
                      <button key={m} className={`btn ${refundMethod === m ? 'btn-primary' : 'btn-secondary'}`} style={{ flex: 1, fontSize: '0.75rem' }} onClick={() => setRefundMethod(m)}>{m}</button>
                    ))}
                  </div>
                </div>
                <div>
                  <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>REASON</div>
                  <input className="input-field" style={{ width: '100%' }} placeholder="Reason..." value={reason} onChange={e => setReason(e.target.value)} />
                </div>
                <div style={{ textAlign: 'right' }}>
                  <div style={{ fontSize: '0.85rem', color: 'var(--text-muted)' }}>Refund Total</div>
                  <div className="tnum" style={{ fontSize: '1.5rem', fontWeight: 800, color: 'var(--status-error)' }}>{formatMoney(refundTotal)}</div>
                  <button className="btn btn-primary" style={{ marginTop: 8 }} disabled={saving || selectedItems.length === 0} onClick={processReturn}>
                    <RotateCcw size={14} /> {saving ? 'Processing...' : 'Process Return'}
                  </button>
                </div>
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
};
