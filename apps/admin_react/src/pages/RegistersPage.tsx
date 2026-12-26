import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { RegisterDetail, RegisterSession } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader, formatDateTime, formatMoney } from '../components/ui';
import { Banknote } from 'lucide-react';

export const RegistersPage: React.FC = () => {
  const { data: sessions, isLoading, error, refetch } = useApi<RegisterSession[]>('/registers?limit=100');
  const [banner, setBanner] = useState('');
  const [showOpen, setShowOpen] = useState(false);
  const [openingCash, setOpeningCash] = useState('0');
  const [busy, setBusy] = useState(false);
  const [detail, setDetail] = useState<RegisterDetail | null>(null);
  const [closeTarget, setCloseTarget] = useState<RegisterSession | null>(null);
  const [actualCash, setActualCash] = useState('');
  const [reconcileTarget, setReconcileTarget] = useState<RegisterSession | null>(null);
  const [note, setNote] = useState('');

  const run = async (fn: () => Promise<unknown>) => {
    setBusy(true);
    setBanner('');
    try {
      await fn();
      await refetch();
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Operation failed');
    } finally {
      setBusy(false);
    }
  };

  const openShift = () => run(async () => {
    await apiClient.post<RegisterSession>('/registers', {
      opening_cash: Number(openingCash) || 0,
      notes: note.trim() || undefined,
    });
    setShowOpen(false);
    setOpeningCash('0');
    setNote('');
  });

  const viewDetail = (s: RegisterSession) => run(async () => {
    const res = await apiClient.get<RegisterDetail>(`/registers/${s.id}`);
    setDetail(res.data);
  });

  const closeShift = () => {
    if (!closeTarget) return;
    run(async () => {
      await apiClient.post<RegisterSession>(`/registers/${closeTarget.id}/close`, {
        actual_cash: Number(actualCash),
        notes: note.trim() || undefined,
      });
      setCloseTarget(null);
      setActualCash('');
      setNote('');
    });
  };

  const reconcileShift = () => {
    if (!reconcileTarget) return;
    run(async () => {
      await apiClient.post<RegisterSession>(`/registers/${reconcileTarget.id}/reconcile`, {
        notes: note.trim() || undefined,
      });
      setReconcileTarget(null);
      setNote('');
    });
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Cash Registers"
        subtitle="Shift lifecycle: OPEN → CLOSE (counted vs expected) → RECONCILE"
        actions={
          <button className="btn btn-primary" onClick={() => setShowOpen(true)} disabled={busy}>
            <Banknote size={16} style={{ marginRight: 6 }} />
            Open Shift
          </button>
        }
      />

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading registers…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Session</th>
                  <th>Opened At</th>
                  <th>Opening</th>
                  <th>Expected</th>
                  <th>Counted</th>
                  <th>Variance</th>
                  <th>Status</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(sessions ?? []).map((s) => (
                  <tr key={s.id}>
                    <td style={{ fontFamily: 'monospace' }}>{s.session_no}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(s.opened_at)}</td>
                    <td>{formatMoney(s.opening_cash)}</td>
                    <td>{s.expected_cash == null ? '—' : formatMoney(s.expected_cash)}</td>
                    <td>{s.closing_cash == null ? '—' : formatMoney(s.closing_cash)}</td>
                    <td style={{ color: (s.variance ?? 0) !== 0 ? 'var(--status-warning)' : 'var(--status-success)', fontWeight: 600 }}>
                      {s.variance == null ? '—' : formatMoney(s.variance)}
                    </td>
                    <td><Badge label={s.status} /></td>
                    <td>
                      <div style={{ display: 'flex', gap: 'var(--space-1)' }}>
                        <button className="btn btn-secondary" style={{ padding: '4px 10px' }} onClick={() => viewDetail(s)}>Detail</button>
                        {s.status === 'OPEN' && (
                          <button className="btn btn-primary" style={{ padding: '4px 10px' }}
                            onClick={() => { setCloseTarget(s); setActualCash(''); setNote(''); }}>
                            Close
                          </button>
                        )}
                        {s.status === 'CLOSED' && (
                          <button className="btn btn-primary" style={{ padding: '4px 10px' }}
                            onClick={() => { setReconcileTarget(s); setNote(''); }}>
                            Reconcile
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
                {!isLoading && (sessions ?? []).length === 0 && (
                  <tr><td colSpan={8} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>No shifts yet — open one to start the register.</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {showOpen && (
        <Modal title="Open Shift" onClose={() => setShowOpen(false)}>
          <div className="input-group">
            <label className="input-label">Opening Cash (₹)</label>
            <input className="input-field" type="number" min="0" step="0.01" value={openingCash}
              onChange={(e) => setOpeningCash(e.target.value)} />
          </div>
          <div className="input-group">
            <label className="input-label">Notes</label>
            <input className="input-field" value={note} onChange={(e) => setNote(e.target.value)} />
          </div>
          <button className="btn btn-primary" onClick={openShift} disabled={busy} style={{ width: '100%' }}>
            {busy ? 'Opening…' : 'Open Shift'}
          </button>
        </Modal>
      )}

      {closeTarget && (
        <Modal title={`Close ${closeTarget.session_no}`} onClose={() => setCloseTarget(null)}>
          <p style={{ color: 'var(--text-secondary)', marginBottom: 'var(--space-4)' }}>
            Physical cash counted in the drawer. Expected cash is computed from in-session sales, refunds, expenses and movements.
          </p>
          <div className="input-group">
            <label className="input-label">Counted Cash (₹) *</label>
            <input className="input-field" type="number" min="0" step="0.01" autoFocus value={actualCash}
              onChange={(e) => setActualCash(e.target.value)} required />
          </div>
          <div className="input-group">
            <label className="input-label">Notes</label>
            <input className="input-field" value={note} onChange={(e) => setNote(e.target.value)} />
          </div>
          <button className="btn btn-primary" onClick={closeShift} disabled={busy || actualCash.trim() === ''} style={{ width: '100%' }}>
            {busy ? 'Closing…' : 'Close & Compute Variance'}
          </button>
        </Modal>
      )}

      {reconcileTarget && (
        <Modal title={`Reconcile ${reconcileTarget.session_no}`} onClose={() => setReconcileTarget(null)}>
          <p style={{ color: 'var(--text-secondary)', marginBottom: 'var(--space-4)' }}>
            Variance: <strong>{formatMoney(reconcileTarget.variance ?? 0)}</strong> (counted {formatMoney(reconcileTarget.closing_cash ?? 0)} vs expected {formatMoney(reconcileTarget.expected_cash ?? 0)}). A manager sign-off writes the reconciliation to the audit trail.
          </p>
          <div className="input-group">
            <label className="input-label">Notes</label>
            <input className="input-field" value={note} onChange={(e) => setNote(e.target.value)} />
          </div>
          <button className="btn btn-primary" onClick={reconcileShift} disabled={busy} style={{ width: '100%' }}>
            {busy ? 'Reconciling…' : 'Mark Reconciled'}
          </button>
        </Modal>
      )}

      {detail && (
        <Modal title={`${detail.session.session_no} — ${detail.session.status}`} onClose={() => setDetail(null)} width={760}>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', columnGap: 'var(--space-4)', marginBottom: 'var(--space-4)' }}>
            {(Object.entries(detail.breakdown) as [string, number][]).map(([key, value]) => (
              <div key={key} style={{ display: 'flex', justifyContent: 'space-between', padding: 'var(--space-2) 0', borderBottom: '1px solid var(--border-light)' }}>
                <span style={{ color: 'var(--text-secondary)' }}>{key.replace(/_/g, ' ')}</span>
                <strong style={{ color: (key === 'variance' || key === 'expected_cash') ? 'var(--text-primary)' : undefined }}>
                  {formatMoney(value)}
                </strong>
              </div>
            ))}
          </div>
          <h3 style={{ fontSize: '0.875rem', fontWeight: 600, marginBottom: 'var(--space-2)' }}>Cash Movements</h3>
          {detail.movements.length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>No movements logged.</p>
          ) : (
            <div className="table-wrap">
              <table className="data-table">
                <thead>
                  <tr><th>Type</th><th>Amount</th><th>Reference</th><th>Note</th><th>At</th></tr>
                </thead>
                <tbody>
                  {detail.movements.map((m) => (
                    <tr key={m.id}>
                      <td><Badge label={m.movement_type} /></td>
                      <td style={{ fontWeight: 600 }}>{formatMoney(m.amount)}</td>
                      <td>{m.reference_type ?? '—'}</td>
                      <td>{m.note ?? '—'}</td>
                      <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(m.created_at)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Modal>
      )}
    </div>
  );
};
