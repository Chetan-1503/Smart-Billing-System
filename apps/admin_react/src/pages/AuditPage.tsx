import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import type { AuditLog } from '../api/types';
import { ErrorBanner, PageHeader, formatDateTime } from '../components/ui';

const ACTION_FILTERS = ['', 'CREATE', 'UPDATE', 'DELETE', 'LOGIN', 'LOGOUT', 'ADJUST'];

const actionVariant = (action: string): string => {
  const a = action.toUpperCase();
  if (a.includes('CREATE') || a.includes('LOGIN')) return 'badge-success';
  if (a.includes('UPDATE') || a.includes('ADJUST')) return 'badge-warning';
  if (a.includes('DELETE') || a.includes('CANCEL') || a.includes('FAIL')) return 'badge-error';
  return 'badge-info';
};

export const AuditPage: React.FC = () => {
  const [limit, setLimit] = useState('100');
  const [action, setAction] = useState('');

  const endpoint = `/audit?limit=${encodeURIComponent(limit)}${action ? `&action=${encodeURIComponent(action)}` : ''}`;
  const { data: logs, isLoading, error } = useApi<AuditLog[]>(endpoint);

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader title="Audit Logs" subtitle="Trail of privileged actions across the system" />

      <div style={{ display: 'flex', gap: 'var(--space-3)', alignItems: 'center', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--space-2)' }}>
          <span style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>Action:</span>
          <select
            className="input-field"
            style={{ width: 'auto' }}
            value={action}
            onChange={(e) => setAction(e.target.value)}
          >
            {ACTION_FILTERS.map((a) => (
              <option key={a} value={a}>{a === '' ? 'All actions' : a}</option>
            ))}
          </select>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--space-2)' }}>
          <span style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>Limit:</span>
          <select
            className="input-field"
            style={{ width: 'auto' }}
            value={limit}
            onChange={(e) => setLimit(e.target.value)}
          >
            {['50', '100', '250', '500', '1000'].map((l) => (
              <option key={l} value={l}>{l}</option>
            ))}
          </select>
        </div>
      </div>

      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading logs…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Time</th>
                  <th>User</th>
                  <th>Action</th>
                  <th>Entity</th>
                  <th>Entity ID</th>
                  <th>Details</th>
                </tr>
              </thead>
              <tbody>
                {(logs ?? []).map((log) => (
                  <tr key={log.id}>
                    <td style={{ color: 'var(--text-secondary)', whiteSpace: 'nowrap' }}>{formatDateTime(log.created_at)}</td>
                    <td>{log.username ?? (log.user_id ? log.user_id.slice(0, 8) : 'system')}</td>
                    <td><span className={`badge ${actionVariant(log.action)}`}>{log.action}</span></td>
                    <td>{log.entity_type}</td>
                    <td style={{ fontFamily: 'monospace', fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                      {log.entity_id?.slice(0, 13) ?? '—'}
                    </td>
                    <td style={{ maxWidth: '320px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      <code style={{ fontSize: '0.75rem', color: 'var(--accent-secondary)' }}>
                        {log.new_value ? JSON.stringify(log.new_value) : log.old_value ? JSON.stringify(log.old_value) : '—'}
                      </code>
                    </td>
                  </tr>
                ))}
                {!isLoading && (logs ?? []).length === 0 && (
                  <tr>
                    <td colSpan={6} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>
                      No audit entries match the current filters
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};
