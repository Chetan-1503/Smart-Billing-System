import React, { useState } from 'react';
import { Plus, Pencil, X, Award } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Brand } from '../api/types';
import { formatDateTime } from '../components/ui';

export const BrandsPage: React.FC = () => {
  const { data: brands, refetch } = useApi<Brand[]>('/brands');
  const [modal, setModal] = useState<'create' | 'edit' | null>(null);
  const [form, setForm] = useState({ name: '', description: '' });
  const [editId, setEditId] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const openCreate = () => { setForm({ name: '', description: '' }); setEditId(null); setModal('create'); };
  const openEdit = (b: Brand) => { setForm({ name: b.name, description: b.description ?? '' }); setEditId(b.id); setModal('edit'); };

  const save = async () => {
    if (!form.name.trim()) return;
    setSaving(true);
    try {
      if (modal === 'create') {
        await apiClient.post('/brands', { name: form.name.trim(), description: form.description || null });
      } else if (editId) {
        await apiClient.put(`/brands/${editId}`, { name: form.name.trim(), description: form.description || null });
      }
      setModal(null);
      refetch();
    } finally { setSaving(false); }
  };

  const deactivate = async (id: string) => {
    if (!confirm('Deactivate this brand?')) return;
    await apiClient.delete(`/brands/${id}`);
    refetch();
  };

  return (
    <div className="animate-fade-in">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
        <div>
          <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Brands</h1>
          <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>Manage product brands</p>
        </div>
        <button className="btn btn-primary" onClick={openCreate}><Plus size={16} /> New Brand</button>
      </div>

      <div className="glass-panel" style={{ padding: 0, overflow: 'hidden' }}>
        <table className="data-table">
          <thead><tr><th>Name</th><th>Description</th><th>Status</th><th>Created</th><th></th></tr></thead>
          <tbody>
            {(brands ?? []).map(b => (
              <tr key={b.id}>
                <td style={{ fontWeight: 600 }}>{b.name}</td>
                <td style={{ color: 'var(--text-secondary)' }}>{b.description ?? '—'}</td>
                <td><span className={`badge ${b.is_active ? 'badge-success' : 'badge-error'}`}>{b.is_active ? 'Active' : 'Inactive'}</span></td>
                <td style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>{formatDateTime(b.created_at)}</td>
                <td>
                  <div style={{ display: 'flex', gap: 4 }}>
                    <button className="btn btn-secondary" style={{ padding: '4px 8px' }} onClick={() => openEdit(b)}><Pencil size={13} /></button>
                    {b.is_active && <button className="btn btn-secondary" style={{ padding: '4px 8px', color: 'var(--status-error)' }} onClick={() => deactivate(b.id)}><X size={13} /></button>}
                  </div>
                </td>
              </tr>
            ))}
            {(!brands || brands.length === 0) && (
              <tr><td colSpan={5} style={{ textAlign: 'center', padding: 40 }}><Award size={32} style={{ opacity: 0.3 }} /><div style={{ color: 'var(--text-muted)', marginTop: 8 }}>No brands yet</div></td></tr>
            )}
          </tbody>
        </table>
      </div>

      {modal && (
        <div className="modal-overlay" onClick={() => setModal(null)}>
          <div className="modal" style={{ width: 420 }} onClick={e => e.stopPropagation()}>
            <h3 style={{ margin: 0 }}>{modal === 'create' ? 'New Brand' : 'Edit Brand'}</h3>
            <div style={{ marginTop: 16, display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>NAME *</div>
                <input className="input-field" style={{ width: '100%' }} value={form.name} onChange={e => setForm(f => ({ ...f, name: e.target.value }))} onKeyDown={e => e.key === 'Enter' && save()} />
              </div>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>DESCRIPTION</div>
                <input className="input-field" style={{ width: '100%' }} value={form.description} onChange={e => setForm(f => ({ ...f, description: e.target.value }))} />
              </div>
            </div>
            <div style={{ marginTop: 16, display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button className="btn btn-secondary" onClick={() => setModal(null)}>Cancel</button>
              <button className="btn btn-primary" disabled={saving || !form.name.trim()} onClick={save}>{saving ? 'Saving...' : 'Save'}</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
