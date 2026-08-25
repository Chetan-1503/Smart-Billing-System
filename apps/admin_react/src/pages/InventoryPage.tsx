import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import { useAuth } from '../context/AuthContext';
import type { InventoryStock } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader } from '../components/ui';
import { Download } from 'lucide-react';
import { downloadCsv } from '../utils/csv';
import { StockCounts } from '../components/StockCounts';
import { ExpiryAlerts } from '../components/ExpiryAlerts';

interface AdjustTarget {
  product: InventoryStock;
}

export const InventoryPage: React.FC = () => {
  const { data: stock, isLoading, error, refetch } = useApi<InventoryStock[]>('/inventory');
  const { user } = useAuth();
  const [tab, setTab] = useState<'levels' | 'counts'>('levels');
  const [banner, setBanner] = useState('');
  const [target, setTarget] = useState<AdjustTarget | null>(null);
  const [qty, setQty] = useState('');
  const [reason, setReason] = useState('');
  const [saving, setSaving] = useState(false);

  const openAdjust = (product: InventoryStock) => {
    setQty('');
    setReason('');
    setTarget({ product });
  };

  const submitAdjust = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!target) return;
    const adjustment = Number(qty);
    if (!Number.isFinite(adjustment) || adjustment === 0) {
      setBanner('Adjustment quantity must be a non-zero number');
      return;
    }
    if (!reason.trim()) {
      setBanner('A reason is required for every adjustment');
      return;
    }
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post('/inventory/adjust', {
        product_id: target.product.product_id,
        adjustment_qty: Math.trunc(adjustment),
        reason: reason.trim(),
        adjusted_by: user?.user_id ?? 'system',
      });
      setTarget(null);
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Adjustment failed');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <ExpiryAlerts />
      <PageHeader title="Inventory" subtitle="Live stock levels across the catalog" />

      <div style={{ display: 'flex', gap: 'var(--space-2)', justifyContent: 'space-between' }}>
        <div style={{ display: 'flex', gap: 'var(--space-2)' }}>
          {([['levels', 'Stock Levels'], ['counts', 'Stock Counts']] as const).map(([key, label]) => (
            <button
              key={key}
              className={`btn ${tab === key ? 'btn-primary' : 'btn-ghost'}`}
              onClick={() => setTab(key)}
            >
              {label}
            </button>
          ))}
        </div>
        {tab === 'levels' && (
          <button
            className="btn btn-secondary"
            onClick={() => downloadCsv('s-mart-inventory', stock ?? [], [
              { header: 'SKU', value: (r) => r.sku },
              { header: 'Product', value: (r) => r.name },
              { header: 'Stock', value: (r) => r.stock_quantity },
              { header: 'Min Level', value: (r) => r.min_stock_level },
              { header: 'Status', value: (r) => r.stock_status },
            ])}
          >
            <Download size={15} style={{ marginRight: 6 }} />
            Export CSV
          </button>
        )}
      </div>

      {tab === 'counts' ? (
        <StockCounts />
      ) : (
        <>
          {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
          {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading stock…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>SKU</th>
                  <th>Product</th>
                  <th>Stock</th>
                  <th>Min Level</th>
                  <th>Status</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(stock ?? []).map((row) => (
                  <tr key={row.product_id}>
                    <td style={{ fontFamily: 'monospace' }}>{row.sku}</td>
                    <td>{row.name}</td>
                    <td style={{ fontWeight: 600 }}>{row.stock_quantity}</td>
                    <td>{row.min_stock_level}</td>
                    <td><Badge label={row.stock_status} /></td>
                    <td>
                      <button className="btn btn-secondary" onClick={() => openAdjust(row)}>
                        Adjust
                      </button>
                    </td>
                  </tr>
                ))}
                {!isLoading && (stock ?? []).length === 0 && (
                  <tr>
                    <td colSpan={6} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>
                      No active products
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

          {target && (
            <Modal title={`Adjust Stock — ${target.product.name}`} onClose={() => setTarget(null)}>
              <p style={{ color: 'var(--text-secondary)', marginBottom: 'var(--space-4)' }}>
                Current stock: <strong style={{ color: 'var(--text-primary)' }}>{target.product.stock_quantity}</strong>.
                Use a negative quantity to deduct (damages, expiry, audit corrections).
              </p>
              <form onSubmit={submitAdjust}>
                <div className="input-group">
                  <label className="input-label">Adjustment Quantity * (e.g. -2 or 10)</label>
                  <input
                    className="input-field"
                    type="number"
                    step="1"
                    value={qty}
                    onChange={(e) => setQty(e.target.value)}
                    placeholder="0"
                    required
                  />
                </div>
                <div className="input-group">
                  <label className="input-label">Reason *</label>
                  <input
                    className="input-field"
                    value={reason}
                    onChange={(e) => setReason(e.target.value)}
                    placeholder="Damage, expiry, physical count correction…"
                    required
                  />
                </div>
                <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
                  {saving ? 'Applying…' : 'Apply Adjustment'}
                </button>
              </form>
            </Modal>
          )}
        </>
      )}
    </div>
  );
};
