import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import type { LedgerReportRow } from '../api/types';
import { Badge, PageHeader, formatDateTime } from '../components/ui';

export const InventoryLedgerPage: React.FC = () => {
  const [from, setFrom] = useState('');
  const [to, setTo] = useState('');
  const query = `/reports/ledger?limit=500${from ? `&from=${from}` : ''}${to ? `&to=${to}` : ''}`;
  const { data, isLoading, error, refetch } = useApi<LedgerReportRow[]>(query);

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader title="Inventory Movement Ledger" subtitle="Every stock movement — sales, returns, purchases, adjustments, batch lane moves" />

      <div style={{ display: 'flex', gap: 'var(--space-3)', alignItems: 'flex-end' }}>
        <div>
          <label className="input-label">From</label>
          <input className="input-field" type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
        </div>
        <div>
          <label className="input-label">To</label>
          <input className="input-field" type="date" value={to} onChange={(e) => setTo(e.target.value)} />
        </div>
        <button className="btn btn-secondary" onClick={() => refetch()}>Refresh</button>
      </div>

      {error && <div style={{ color: 'var(--status-error)' }}>{error.message}</div>}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading ledger…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>When</th>
                  <th>Type</th>
                  <th>Reference</th>
                  <th>Product</th>
                  <th>Batch</th>
                  <th>Change</th>
                  <th>Before</th>
                  <th>After</th>
                  <th>By</th>
                </tr>
              </thead>
              <tbody>
                {(data ?? []).map((r) => (
                  <tr key={r.id}>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(r.created_at)}</td>
                    <td><Badge label={r.transaction_type} /></td>
                    <td style={{ fontFamily: 'monospace', fontSize: '0.8rem' }}>{r.reference_type}</td>
                    <td>{r.product_name} <span style={{ color: 'var(--text-muted)', fontSize: '0.8rem' }}>{r.sku}</span></td>
                    <td style={{ fontFamily: 'monospace' }}>{r.batch_no ?? '—'}</td>
                    <td style={{ fontWeight: 600, color: r.quantity_change < 0 ? 'var(--status-error)' : 'var(--status-success)' }}>
                      {r.quantity_change > 0 ? '+' : ''}{r.quantity_change}
                    </td>
                    <td>{r.quantity_before}</td>
                    <td>{r.quantity_after}</td>
                    <td>{r.performed_by ?? '—'}</td>
                  </tr>
                ))}
                {!isLoading && (data ?? []).length === 0 && (
                  <tr><td colSpan={9} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>No movements recorded.</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};