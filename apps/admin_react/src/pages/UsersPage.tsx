import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { User } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader, formatDateTime } from '../components/ui';

const ROLES = ['OWNER', 'ADMIN', 'MANAGER', 'CASHIER'];

export const UsersPage: React.FC = () => {
  const { data: users, isLoading, error, refetch } = useApi<User[]>('/users');
  const [banner, setBanner] = useState('');
  const [showCreate, setShowCreate] = useState(false);
  const [editing, setEditing] = useState<User | null>(null);
  const [saving, setSaving] = useState(false);

  const [createForm, setCreateForm] = useState({ username: '', password: '', full_name: '', email: '', phone: '', role: 'CASHIER' });
  const [editForm, setEditForm] = useState({ full_name: '', email: '', phone: '', role: '', password: '' });

  const submitCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post('/users', {
        username: createForm.username.trim(),
        password: createForm.password,
        full_name: createForm.full_name.trim() || undefined,
        email: createForm.email.trim() || undefined,
        phone: createForm.phone.trim() || undefined,
        role: createForm.role,
      });
      setShowCreate(false);
      setCreateForm({ username: '', password: '', full_name: '', email: '', phone: '', role: 'CASHIER' });
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to create user');
    } finally {
      setSaving(false);
    }
  };

  const openEdit = (u: User) => {
    setEditForm({
      full_name: u.full_name ?? '',
      email: u.email ?? '',
      phone: u.phone ?? '',
      role: u.role.toUpperCase(),
      password: '',
    });
    setEditing(u);
  };

  const submitEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editing) return;
    setSaving(true);
    setBanner('');
    try {
      await apiClient.put(`/users/${editing.id}`, {
        full_name: editForm.full_name.trim() || undefined,
        email: editForm.email.trim() || undefined,
        phone: editForm.phone.trim() || undefined,
        role: editForm.role,
        password: editForm.password || undefined,
      });
      setEditing(null);
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to update user');
    } finally {
      setSaving(false);
    }
  };

  const toggleActive = async (u: User) => {
    setBanner('');
    try {
      await apiClient.put(`/users/${u.id}`, { is_active: !u.is_active });
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to change status');
    }
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Users"
        subtitle={`${users?.length ?? 0} accounts`}
        actions={
          <button className="btn btn-primary" onClick={() => setShowCreate(true)}>
            New User
          </button>
        }
      />

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading users…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Username</th>
                  <th>Full Name</th>
                  <th>Email</th>
                  <th>Role</th>
                  <th>Status</th>
                  <th>Created</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(users ?? []).map((u) => (
                  <tr key={u.id}>
                    <td style={{ fontFamily: 'monospace', fontWeight: 600 }}>{u.username}</td>
                    <td>{u.full_name ?? '—'}</td>
                    <td>{u.email ?? '—'}</td>
                    <td><Badge label={u.role.toUpperCase()} /></td>
                    <td><Badge label={u.is_active ? 'ACTIVE' : 'INACTIVE'} /></td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(u.created_at)}</td>
                    <td>
                      <div style={{ display: 'flex', gap: 'var(--space-1)' }}>
                        <button className="btn btn-secondary" style={{ padding: '4px 12px' }} onClick={() => openEdit(u)}>
                          Edit
                        </button>
                        <button
                          className={u.is_active ? 'btn btn-danger' : 'btn btn-secondary'}
                          style={{ padding: '4px 12px' }}
                          onClick={() => toggleActive(u)}
                        >
                          {u.is_active ? 'Disable' : 'Enable'}
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {showCreate && (
        <Modal title="New User" onClose={() => setShowCreate(false)}>
          <form onSubmit={submitCreate}>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', columnGap: 'var(--space-4)' }}>
              <div className="input-group">
                <label className="input-label">Username *</label>
                <input className="input-field" value={createForm.username}
                  onChange={(e) => setCreateForm({ ...createForm, username: e.target.value })} required />
              </div>
              <div className="input-group">
                <label className="input-label">Password *</label>
                <input className="input-field" type="password" value={createForm.password}
                  onChange={(e) => setCreateForm({ ...createForm, password: e.target.value })} required minLength={6} />
              </div>
              <div className="input-group">
                <label className="input-label">Full Name</label>
                <input className="input-field" value={createForm.full_name}
                  onChange={(e) => setCreateForm({ ...createForm, full_name: e.target.value })} />
              </div>
              <div className="input-group">
                <label className="input-label">Role</label>
                <select className="input-field" value={createForm.role}
                  onChange={(e) => setCreateForm({ ...createForm, role: e.target.value })}>
                  {ROLES.map((r) => <option key={r} value={r}>{r}</option>)}
                </select>
              </div>
              <div className="input-group">
                <label className="input-label">Email</label>
                <input className="input-field" type="email" value={createForm.email}
                  onChange={(e) => setCreateForm({ ...createForm, email: e.target.value })} />
              </div>
              <div className="input-group">
                <label className="input-label">Phone</label>
                <input className="input-field" value={createForm.phone}
                  onChange={(e) => setCreateForm({ ...createForm, phone: e.target.value })} />
              </div>
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Creating…' : 'Create User'}
            </button>
          </form>
        </Modal>
      )}

      {editing && (
        <Modal title={`Edit ${editing.username}`} onClose={() => setEditing(null)}>
          <form onSubmit={submitEdit}>
            <div className="input-group">
              <label className="input-label">Full Name</label>
              <input className="input-field" value={editForm.full_name}
                onChange={(e) => setEditForm({ ...editForm, full_name: e.target.value })} />
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', columnGap: 'var(--space-4)' }}>
              <div className="input-group">
                <label className="input-label">Email</label>
                <input className="input-field" type="email" value={editForm.email}
                  onChange={(e) => setEditForm({ ...editForm, email: e.target.value })} />
              </div>
              <div className="input-group">
                <label className="input-label">Phone</label>
                <input className="input-field" value={editForm.phone}
                  onChange={(e) => setEditForm({ ...editForm, phone: e.target.value })} />
              </div>
            </div>
            <div className="input-group">
              <label className="input-label">Role</label>
              <select className="input-field" value={editForm.role}
                onChange={(e) => setEditForm({ ...editForm, role: e.target.value })}>
                {ROLES.map((r) => <option key={r} value={r}>{r}</option>)}
              </select>
            </div>
            <div className="input-group">
              <label className="input-label">New Password (leave blank to keep current)</label>
              <input className="input-field" type="password" value={editForm.password}
                onChange={(e) => setEditForm({ ...editForm, password: e.target.value })} />
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Saving…' : 'Save Changes'}
            </button>
          </form>
        </Modal>
      )}
    </div>
  );
};
