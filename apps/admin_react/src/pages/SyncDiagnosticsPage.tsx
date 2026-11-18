import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { SyncLogEntry, SyncStatus } from '../api/types';
import { Badge, ErrorBanner, PageHeader, formatDateTime } from '../components/ui';
import { CheckCircle2, Clock, RotateCcw, XCircle } from 'lucide-react';

const STATUS_META: Record<string, { label: string; icon: React.ReactNode }> = {
  pending: { label: 'Pending', icon: <Clock size={14} /> },
  processed: { label: 'Processed', icon: <CheckCircle2 size={14} /> },
  failed: { label: 'Failed', icon: <XCircle size={14} /> },
};

const statusClass = (status: string) => {
  switch (status) {
    case 'processed': return 'badge badge-success';
    case 'failed': return 'badge badge-error';
    default: return 'badge badge-warning';
  }
};

export const SyncDiagnosticsPage: React.FC = () => {
  const { data: status, refetch: refetchStatus } = useApi<SyncStatus>('/sync/status');
  const { data: events, isLoading, error, refetch } = useApi<SyncLogEntry[]>('/sync/events?limit=200');
  const [banner, setBanner] = useState('');
  const [busyId, setBusyId] = useState<string | null>(null);

  const retry = async (id: string) => {
    setBusyId(id);
    setBanner('');
    try {
      await apiClient.post<SyncLogEntry>(`/sync/events/${id}/retry`);
      await refetch();
      await refetchStatus();
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Retry failed');
    } finally {
      setBusyId(null);
    }
  };

  const cards = [
    { label: 'Pending', value: status?.pending ?? 0, cls: 'var(--status-warning)' },
    { label: 'Processed', value: status?.processed ?? 0, cls: 'var(--status-success)' },
    { label: 'Failed', value: status?.failed ?? 0, cls: 'var(--status-error)' },
  ];

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader title="Sync Diagnostics" subtitle="Offline event queue — idempotent pushes, deltas, retry for hard failures" />

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 'var(--space-4)' }}>
        {cards.map((c) => (
          <div key={c.label} className="glass-panel" style={{ padding: 'var(--space-4)', textAlign: 'center' }}>
            <div style={{ fontSize: '1.75rem', fontWeight: 700, color: c.cls }}>{c.value}</div>
            <div style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>{c.label}</div>
          </div>
        ))}
      </div>

      {error && <div style={{ color: 'var(--status-error)' }}>{error.message}</div>}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading events…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Event</th>
                  <th>Type</th>
                  <th>Aggregate</th>
                  <th>Device</th>
                  <th>Occurred</th>
                  <th>Processed</th>
                  <th>Status</th>
                  <th>Detail</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(events ?? []).map((e) => (
                  <tr key={e.id}>
                    <td style={{ fontFamily: 'monospace', fontSize: '0.8rem' }}>{e.aggregate_id.slice(0, 13)}…</td>
                    <td><Badge label={e.event_type} /></td>
                    <td>{e.aggregate_type}</td>
                    <td>{e.device_id}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(e.occurred_at)}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{e.processed_at ? formatDateTime(e.processed_at) : '—'}</td>
                    <td>
                      <span className={statusClass(e.status)}>
                        {STATUS_META[e.status]?.icon} {STATUS_META[e.status]?.label ?? e.status}
                        {e.retry_count > 0 ? ` · ×${e.retry_count}` : ''}
                      </span>
                    </td>
                    <td style={{ maxWidth: 260, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', color: 'var(--text-muted)' }}>
                      {e.error_detail ?? '—'}
                    </td>
                    <td>
                      {e.status === 'failed' && (
                        <button className="btn btn-secondary" style={{ padding: '4px 10px' }} disabled={busyId === e.id} onClick={() => retry(e.id)}>
                          <RotateCcw size={13} style={{ marginRight: 4 }} />
                          {busyId === e.id ? '…' : 'Retry'}
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
                {!isLoading && (events ?? []).length === 0 && (
                  <tr><td colSpan={9} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>No sync events yet.</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};