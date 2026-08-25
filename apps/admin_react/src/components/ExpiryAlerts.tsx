import React from 'react';
import { Link } from 'react-router-dom';
import { AlertTriangle } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import type { ExpiryReportRow } from '../api/types';

const WINDOW_DAYS = 10;

export const ExpiryAlerts: React.FC = () => {
  const { data, isLoading } = useApi<ExpiryReportRow[]>(`/reports/expiry?days=${WINDOW_DAYS}`);
  const rows = (data ?? []).slice().sort((a, b) => a.days_left - b.days_left);

  const expired = rows.filter((r) => r.days_left < 0);
  const soon = rows.filter((r) => r.days_left >= 0);

  return (
    <div className="glass-panel" style={{ padding: 'var(--space-4)', borderLeft: '4px solid var(--khata)' }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 10 }}>
        <AlertTriangle size={17} color="var(--khata)" />
        <h3 style={{ margin: 0, fontWeight: 700, fontSize: '0.95rem' }}>
          Expiry Alerts — next {WINDOW_DAYS} days
        </h3>
        <span style={{ fontSize: '0.72rem', color: 'var(--text-muted)' }}>
          {expired.length} expired · {soon.length} expiring
        </span>
      </div>

      {isLoading ? (
        <div style={{ padding: 14, color: 'var(--text-muted)', fontSize: '0.85rem' }}>Checking batches…</div>
      ) : rows.length === 0 ? (
        <div style={{ padding: 14, color: 'var(--text-muted)', fontSize: '0.85rem' }}>
          ✅ Nothing expires in the next {WINDOW_DAYS} days.
        </div>
      ) : (
        <div className="table-wrap">
          <table className="data-table">
            <thead>
              <tr>
                <th>Product</th>
                <th>Batch</th>
                <th>Expiry date</th>
                <th>Qty</th>
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {rows.slice(0, 25).map((r) => (
                <tr key={`${r.product_id}-${r.batch_no}`}>
                  <td>
                    <span style={{ fontWeight: 600 }}>{r.name}</span>{' '}
                    <span style={{ fontFamily: 'monospace', fontSize: '0.72rem', color: 'var(--text-muted)' }}>
                      {r.sku}
                    </span>
                  </td>
                  <td style={{ fontFamily: 'monospace' }}>{r.batch_no}</td>
                  <td>{r.expiry_date}</td>
                  <td className="tnum">{r.quantity_on_hand}</td>
                  <td>
                    {r.days_left < 0 ? (
                      <span style={{
                        background: 'rgba(220,38,38,0.1)', color: 'var(--status-error)',
                        fontSize: '0.68rem', fontWeight: 800, padding: '3px 9px', borderRadius: 999,
                      }}>
                        EXPIRED {-r.days_left}d AGO
                      </span>
                    ) : r.days_left <= 3 ? (
                      <span style={{
                        background: 'rgba(220,38,38,0.08)', color: 'var(--status-error)',
                        fontSize: '0.68rem', fontWeight: 800, padding: '3px 9px', borderRadius: 999,
                      }}>
                        {r.days_left === 0 ? 'EXPIRES TODAY' : `IN ${r.days_left} DAY${r.days_left === 1 ? '' : 'S'}`}
                      </span>
                    ) : (
                      <span style={{
                        background: 'rgba(217,119,6,0.12)', color: 'var(--khata)',
                        fontSize: '0.68rem', fontWeight: 800, padding: '3px 9px', borderRadius: 999,
                      }}>
                        IN {r.days_left} DAYS
                      </span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {(expired.length > 0 || soon.length > 0) && (
        <div style={{ marginTop: 10, fontSize: '0.75rem' }}>
          <Link to="/inventory" style={{ color: 'var(--accent-primary)', textDecoration: 'none', fontWeight: 600 }}>
            Manage stock →
          </Link>
        </div>
      )}
    </div>
  );
};
