import React, { useCallback, useEffect, useState } from 'react';
import { DatabaseBackup, HardDriveDownload, ShieldAlert } from 'lucide-react';
import { apiClient } from '../api/client';
import type { ApiResponse } from '../api/types';
import { ErrorBanner, Modal, PageHeader } from '../components/ui';

interface BackupFile {
  filename: string;
  size_bytes: number;
  created_at: string;
}

interface BackupResult {
  filename: string;
  size_bytes: number;
}

const formatSize = (bytes: number): string => {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
};

export const BackupsPage: React.FC = () => {
  const [backups, setBackups] = useState<BackupFile[]>([]);
  const [loading, setLoading] = useState(true);
  const [banner, setBanner] = useState('');
  const [creating, setCreating] = useState(false);
  const [restoring, setRestoring] = useState<BackupFile | null>(null);
  const [confirmName, setConfirmName] = useState('');
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await apiClient.get<BackupFile[]>('/admin/backups');
      setBackups(res.data ?? []);
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Failed to load backups');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  const create = async () => {
    if (!window.confirm('Create a fresh database backup now?')) return;
    setCreating(true);
    setBanner('');
    try {
      await apiClient.post<BackupResult>('/admin/backups');
      await load();
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Backup failed');
    } finally {
      setCreating(false);
    }
  };

  const restore = async () => {
    if (!restoring) return;
    setBusy(true);
    setBanner('');
    try {
      const res: ApiResponse<unknown> = await apiClient.post(
        `/admin/backups/${encodeURIComponent(restoring.filename)}/restore`,
        { confirm_filename: restoring.filename },
      );
      window.alert(res.message || 'Restore complete');
      setRestoring(null);
      setConfirmName('');
    } catch (e) {
      setBanner(e instanceof Error ? e.message : 'Restore failed');
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Backups"
        subtitle="Database safety net — pg_dump snapshots with one-click restore"
        actions={
          <button className="btn btn-primary" onClick={create} disabled={creating}>
            <DatabaseBackup size={16} style={{ marginRight: 6 }} />
            {creating ? 'Backing up…' : 'Backup Now'}
          </button>
        }
      />

      {banner && <ErrorBanner message={banner} />}

      <div className="glass-panel" style={{ padding: 'var(--space-5)', display: 'flex', alignItems: 'center', gap: 'var(--space-3)' }}>
        <ShieldAlert size={18} color="var(--status-warning)" />
        <span style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>
          Restoring wipes current data and rewrites it from the snapshot. The confirmation box requires typing the exact filename.
        </span>
      </div>

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {loading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading backups…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Filename</th>
                  <th>Created</th>
                  <th>Size</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {backups.map((b) => (
                  <tr key={b.filename}>
                    <td style={{ fontFamily: 'monospace' }}>{b.filename}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{b.created_at}</td>
                    <td>{formatSize(b.size_bytes)}</td>
                    <td>
                      <button
                        className="btn btn-danger"
                        onClick={() => { setRestoring(b); setConfirmName(''); }}
                      >
                        <HardDriveDownload size={14} style={{ marginRight: 6 }} />
                        Restore
                      </button>
                    </td>
                  </tr>
                ))}
                {!loading && backups.length === 0 && (
                  <tr><td colSpan={4} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-5)' }}>
                    No backups yet — create your first safety snapshot.
                  </td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {restoring && (
        <Modal title={`Restore from ${restoring.filename}`} onClose={() => setRestoring(null)}>
          <p style={{ color: 'var(--status-warning)', fontWeight: 600 }}>
            This replaces ALL current database content with the snapshot taken at {restoring.created_at}.
          </p>
          <div className="input-group">
            <label className="input-label">Type <strong>{restoring.filename}</strong> to confirm</label>
            <input
              className="input-field"
              value={confirmName}
              onChange={(e) => setConfirmName(e.target.value)}
              placeholder={restoring.filename}
            />
          </div>
          <button
            className="btn btn-danger"
            onClick={restore}
            disabled={busy || confirmName !== restoring.filename}
            style={{ width: '100%' }}
          >
            {busy ? 'Restoring…' : 'I understand — Restore Now'}
          </button>
        </Modal>
      )}
    </div>
  );
};
