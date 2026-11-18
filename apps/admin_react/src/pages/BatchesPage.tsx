import React from 'react';
import { useApi } from '../hooks/useApi';
import type { BatchReportRow } from '../api/types';
import { PageHeader, formatMoney } from '../components/ui';
import { AlertTriangle, CheckCircle2, PackageX, Timer } from 'lucide-react';

const STATUS_META: Record<string, { label: string; icon: React.ReactNode }> = {
  VALID: { label: 'Valid', icon: <CheckCircle2 size={14} /> },
  EXPIRING_SOON: { label: 'Expiring Soon', icon: <Timer size={14} /> },
  EXPIRED: { label: 'Expired', icon: <AlertTriangle size={14} /> },
  EMPTY: { label: 'Empty', icon: <PackageX size={14} /> },
};

const statusClass = (status: string) => {
  switch (status) {
    case 'VALID': return 'badge badge-success';
    case 'EXPIRING_SOON': return 'badge badge-warning';
    case 'EXPIRED': return 'badge badge-error';
    default: return 'badge badge-muted';
  }
};

export const BatchesPage: React.FC = () => {
  const { data, isLoading, error } = useApi<BatchReportRow[]>('/reports/batches?limit=500');
  const expired = (data ?? []).find((b) => b.batch_status === 'EXPIRED');
  const expiring = (data ?? []).find((b) => b.batch_status === 'EXPIRING_SOON');

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader title="Batch / Lot Tracker" subtitle="FEFO lanes — soonest-expiry-first stock, with live on-hand balances" />

      {expired && (
        <div style={{ display: 'flex', gap: 'var(--space-3)', alignItems: 'center', background: 'rgba(239,68,68,0.1)', border: '1px solid rgba(239,68,68,0.2)', color: 'var(--status-error)', padding: 'var(--space-3) var(--space-4)', borderRadius: 'var(--radius-md)' }}>
          <AlertTriangle size={18} />
          <span>Expired stock on-hand — move it out via stock adjustment or purchase return.</span>
        </div>
      )}
      {!expired && expiring && (
        <div style={{ display: 'flex', gap: 'var(--space-3)', alignItems: 'center', background: 'rgba(245,158,11,0.1)', border: '1px solid rgba(245,158,11,0.2)', color: 'var(--status-warning)', padding: 'var(--space-3) var(--space-4)', borderRadius: 'var(--radius-md)' }}>
          <Timer size={18} />
          <span>Some batches expire within 30 days — prioritise them first (FEFO).</span>
        </div>
      )}

      {error && <div style={{ color: 'var(--status-error)' }}>{error.message}</div>}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading batches…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Batch</th>
                  <th>Product</th>
                  <th>On Hand</th>
                  <th>Cost</th>
                  <th>MRP</th>
                  <th>Expiry</th>
                  <th>Days Left</th>
                  <th>Status</th>
                </tr>
              </thead>
              <tbody>
                {(data ?? []).map((b) => (
                  <tr key={b.batch_id}>
                    <td style={{ fontFamily: 'monospace' }}>{b.batch_no}</td>
                    <td>{b.product_name} <span style={{ color: 'var(--text-muted)', fontSize: '0.8rem' }}>{b.sku}</span></td>
                    <td style={{ fontWeight: 600 }}>{b.quantity_on_hand}</td>
                    <td>{b.cost_price == null ? '—' : formatMoney(b.cost_price)}</td>
                    <td>{b.mrp == null ? '—' : formatMoney(b.mrp)}</td>
                    <td>{b.expiry_date ?? '—'}</td>
                    <td style={{ color: (b.days_to_expiry ?? 999) < 0 ? 'var(--status-error)' : 'var(--text-secondary)' }}>
                      {b.days_to_expiry == null ? '—' : b.days_to_expiry}
                    </td>
                    <td>
                      <span className={statusClass(b.batch_status)}>
                        {STATUS_META[b.batch_status]?.icon} {STATUS_META[b.batch_status]?.label ?? b.batch_status}
                      </span>
                    </td>
                  </tr>
                ))}
                {!isLoading && (data ?? []).length === 0 && (
                  <tr><td colSpan={8} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>No batches received yet — receive a purchase with batch assignments.</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};