import React, { useEffect, useState } from 'react';
import { ClipboardCheck, Plus, XCircle } from 'lucide-react';
import { apiClient } from '../api/client';
import type { CountSessionSummary, StockCountItem, StockCountStatus } from '../api/types';
import { ErrorBanner, Modal, formatDateTime } from './ui';

const statusBadge = (status: StockCountStatus): string => {
  if (status === 'OPEN') return 'badge-warning';
  if (status === 'COMPLETED') return 'badge-success';
  return 'badge-error';
};

const varianceColor = (v: number): string =>
  v === 0 ? 'var(--text-secondary)' : v > 0 ? 'var(--status-success)' : 'var(--status-error)';

export const StockCounts: React.FC = () => {
  const [sessions, setSessions] = useState<CountSessionSummary[]>([]);
  const [listLoading, setListLoading] = useState(true);
  const [banner, setBanner] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<{ id: string; status: StockCountStatus; items: StockCountItem[] } | null>(null);
  const [tallies, setTallies] = useState<Record<string, string>>({});
  const [showNew, setShowNew] = useState(false);
  const [newCategory, setNewCategory] = useState('');
  const [newNotes, setNewNotes] = useState('');
  const [busy, setBusy] = useState(false);

  const loadSessions = async (showLoading = true) => {
    if (showLoading) setListLoading(true);
    try {
      const res = await apiClient.get<CountSessionSummary[]>('/inventory/counts');
      setSessions(res.data ?? []);
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Failed to load count sessions');
    } finally {
      setListLoading(false);
    }
  };

  const loadDetail = async (id: string) => {
    try {
      const res = await apiClient.get<{ id: string; status: StockCountStatus; items: StockCountItem[] }>(`/inventory/counts/${id}`);
      setDetail({ id: res.data.id, status: res.data.status, items: res.data.items });
      setTallies({});
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Failed to load count detail');
    }
  };

  useEffect(() => {
    loadSessions(false);
  }, []);

  useEffect(() => {
    if (selectedId) loadDetail(selectedId);
  }, [selectedId]);

  const createSession = async () => {
    setBusy(true);
    setBanner('');
    try {
      const res = await apiClient.post<{ id: string }>('/inventory/counts', {
        category_filter: newCategory.trim() || undefined,
        notes: newNotes.trim() || undefined,
      });
      setShowNew(false);
      setNewCategory('');
      setNewNotes('');
      await loadSessions();
      if (res.data?.id) setSelectedId(res.data.id);
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Failed to open count session');
    } finally {
      setBusy(false);
    }
  };

  const saveTally = async (item: StockCountItem) => {
    const raw = tallies[item.id];
    if (raw === undefined || raw === '') return;
    const value = Number(raw);
    if (!Number.isInteger(value) || value < 0) {
      setBanner('Counted quantity must be a non-negative whole number');
      return;
    }
    setBanner('');
    try {
      await apiClient.put(`/inventory/counts/${item.count_id}/items/${item.id}`, { counted_quantity: value });
      await loadDetail(item.count_id);
      await loadSessions();
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Failed to record tally');
    }
  };

  const complete = async () => {
    if (!detail || !window.confirm('Apply all variances to live stock and complete this count?')) return;
    setBusy(true);
    try {
      await apiClient.post(`/inventory/counts/${detail.id}/complete`);
      await loadSessions();
      await loadDetail(detail.id);
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Failed to complete count');
    } finally {
      setBusy(false);
    }
  };

  const cancel = async () => {
    if (!detail || !window.confirm('Cancel this count without changing stock?')) return;
    setBusy(true);
    try {
      await apiClient.post(`/inventory/counts/${detail.id}/cancel`);
      await loadSessions();
      await loadDetail(detail.id);
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Failed to cancel count');
    } finally {
      setBusy(false);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-4)' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 'var(--space-3)' }}>
        <p style={{ color: 'var(--text-secondary)', margin: 0, fontSize: '0.9rem' }}>
          Physical inventory audits — snapshot stock, tally the shelf, then apply variances with a full ledger trail.
        </p>
        <button className="btn btn-primary" onClick={() => setShowNew(true)}>
          <Plus size={15} style={{ marginRight: 6 }} />
          New Count
        </button>
      </div>

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}

      {/* Sessions list */}
      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {listLoading ? (
          <div style={{ padding: 'var(--space-5)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading sessions…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Started</th>
                  <th>Status</th>
                  <th>Scope</th>
                  <th>Progress</th>
                  <th>Variance</th>
                  <th>Value impact</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {sessions.map((s) => (
                  <tr
                    key={s.id}
                    onClick={() => setSelectedId(s.id)}
                    style={{
                      cursor: 'pointer',
                      background: selectedId === s.id ? 'var(--bg-surface-hover)' : undefined,
                    }}
                  >
                    <td style={{ whiteSpace: 'nowrap' }}>{formatDateTime(s.started_at)}</td>
                    <td><span className={`badge ${statusBadge(s.status)}`}>{s.status}</span></td>
                    <td>{s.category_filter ?? 'All products'}{s.notes ? ` · ${s.notes}` : ''}</td>
                    <td>{s.items_counted}/{s.items_total}</td>
                    <td style={{ color: varianceColor(s.variance_units), fontWeight: 600 }}>
                      {s.variance_units > 0 ? '+' : ''}{s.variance_units} units
                    </td>
                    <td style={{ color: varianceColor(s.variance_value) }}>
                      {s.variance_value >= 0 ? '+' : ''}{s.variance_value.toFixed(2)}
                    </td>
                    <td>
                      <button
                        className="btn btn-secondary"
                        onClick={(e) => { e.stopPropagation(); setSelectedId(s.id); }}
                      >
                        Open
                      </button>
                    </td>
                  </tr>
                ))}
                {!listLoading && sessions.length === 0 && (
                  <tr><td colSpan={7} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-5)' }}>No count sessions yet</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Session detail */}
      {detail && detail.id === selectedId && (
        <div className="glass-panel" style={{ padding: 'var(--space-4)', display: 'flex', flexDirection: 'column', gap: 'var(--space-4)' }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 'var(--space-3)' }}>
            <h3 style={{ margin: 0, fontWeight: 600, display: 'flex', alignItems: 'center', gap: 8 }}>
              <ClipboardCheck size={18} />
              Session {detail.id.slice(0, 8)}…
              <span className={`badge ${statusBadge(detail.status)}`}>{detail.status}</span>
            </h3>
            {detail.status === 'OPEN' && (
              <div style={{ display: 'flex', gap: 'var(--space-3)' }}>
                <button className="btn btn-primary" onClick={complete} disabled={busy}>Complete & Apply</button>
                <button className="btn btn-danger" onClick={cancel} disabled={busy}>
                  <XCircle size={15} style={{ marginRight: 6 }} />
                  Cancel
                </button>
              </div>
            )}
          </div>

          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>SKU</th>
                  <th>Product</th>
                  <th>Expected</th>
                  <th>Counted</th>
                  <th>Variance</th>
                  {detail.status === 'OPEN' && <th />}
                </tr>
              </thead>
              <tbody>
                {detail.items.map((it) => {
                  const v = it.counted_quantity === null ? null : it.counted_quantity - it.expected_quantity;
                  return (
                    <tr key={it.id}>
                      <td style={{ fontFamily: 'monospace' }}>{it.sku}</td>
                      <td>{it.name}</td>
                      <td>{it.expected_quantity}</td>
                      <td style={{ fontWeight: 600 }}>{it.counted_quantity ?? '—'}</td>
                      <td style={{ color: v === null ? 'var(--text-muted)' : varianceColor(v), fontWeight: 600 }}>
                        {v === null ? '—' : `${v > 0 ? '+' : ''}${v}`}
                      </td>
                      {detail.status === 'OPEN' && (
                        <td style={{ display: 'flex', gap: 6 }}>
                          <input
                            className="input-field"
                            type="number"
                            min="0"
                            step="1"
                            style={{ width: 90 }}
                            placeholder="qty"
                            value={tallies[it.id] ?? ''}
                            onChange={(e) => setTallies({ ...tallies, [it.id]: e.target.value })}
                          />
                          <button className="btn btn-secondary" onClick={() => saveTally(it)}>Save</button>
                        </td>
                      )}
                    </tr>
                  );
                })}
                {detail.items.length === 0 && (
                  <tr><td colSpan={6} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-4)' }}>No products in scope</td></tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {showNew && (
        <Modal title="Open Stock Count" onClose={() => setShowNew(false)}>
          <p style={{ color: 'var(--text-secondary)', marginTop: 0 }}>
            Snapshots current stock for every product{newCategory.trim() ? ` in “${newCategory.trim().toUpperCase()}”` : ' in all categories'}.
          </p>
          <div className="input-group">
            <label className="input-label">Category filter (optional)</label>
            <input
              className="input-field"
              placeholder="e.g. BEVERAGES"
              value={newCategory}
              onChange={(e) => setNewCategory(e.target.value)}
            />
          </div>
          <div className="input-group">
            <label className="input-label">Notes (optional)</label>
            <input
              className="input-field"
              placeholder="e.g. August physical audit"
              value={newNotes}
              onChange={(e) => setNewNotes(e.target.value)}
            />
          </div>
          <button className="btn btn-primary" onClick={createSession} disabled={busy} style={{ width: '100%' }}>
            {busy ? 'Opening…' : 'Open Count Session'}
          </button>
        </Modal>
      )}
    </div>
  );
};
