import React, { useState } from 'react';
import { Plus, Pencil, X, Tag } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Category } from '../api/types';
import { formatDateTime } from '../components/ui';

export const CategoriesPage: React.FC = () => {
  const { data: categories, refetch } = useApi<Category[]>('/categories');
  const [modal, setModal] = useState<'create' | 'edit' | null>(null);
  const [form, setForm] = useState({ name: '', parent_id: '', description: '' });
  const [editId, setEditId] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const openCreate = () => { setForm({ name: '', parent_id: '', description: '' }); setEditId(null); setModal('create'); };
  const openEdit = (c: Category) => { setForm({ name: c.name, parent_id: c.parent_id ?? '', description: c.description ?? '' }); setEditId(c.id); setModal('edit'); };

  const save = async () => {
    if (!form.name.trim()) return;
    setSaving(true);
    try {
      if (modal === 'create') {
        await apiClient.post('/categories', { name: form.name.trim(), parent_id: form.parent_id || null, description: form.description || null });
      } else if (editId) {
        await apiClient.put(`/categories/${editId}`, { name: form.name.trim(), parent_id: form.parent_id || null, description: form.description || null });
      }
      setModal(null);
      refetch();
    } finally { setSaving(false); }
  };

  const deactivate = async (id: string) => {
    if (!confirm('Deactivate this category?')) return;
    await apiClient.delete(`/categories/${id}`);
    refetch();
  };

  const parents = (categories ?? []).filter(c => !c.parent_id);

  return (
    <div className="animate-fade-in">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
        <div>
          <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Categories</h1>
          <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>Manage product categories and hierarchy</p>
        </div>
        <button className="btn btn-primary" onClick={openCreate}><Plus size={16} /> New Category</button>
      </div>

      <div className="glass-panel" style={{ padding: 0, overflow: 'hidden' }}>
        <table className="data-table">
          <thead>
            <tr>
              <th>Name</th>
              <th>Parent</th>
              <th>Description</th>
              <th>Status</th>
              <th>Created</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {(categories ?? []).map(c => {
              const parent = parents.find(p => p.id === c.parent_id);
              return (
                <tr key={c.id}>
                  <td style={{ fontWeight: 600 }}>{c.name}</td>
                  <td style={{ color: 'var(--text-muted)' }}>{parent?.name ?? '—'}</td>
                  <td style={{ color: 'var(--text-secondary)' }}>{c.description ?? '—'}</td>
                  <td>
                    <span className={`badge ${c.is_active ? 'badge-success' : 'badge-error'}`}>
                      {c.is_active ? 'Active' : 'Inactive'}
                    </span>
                  </td>
                  <td style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>{formatDateTime(c.created_at)}</td>
                  <td>
                    <div style={{ display: 'flex', gap: 4 }}>
                      <button className="btn btn-secondary" style={{ padding: '4px 8px' }} onClick={() => openEdit(c)}><Pencil size={13} /></button>
                      {c.is_active && <button className="btn btn-secondary" style={{ padding: '4px 8px', color: 'var(--status-error)' }} onClick={() => deactivate(c.id)}><X size={13} /></button>}
                    </div>
                  </td>
                </tr>
              );
            })}
            {(!categories || categories.length === 0) && (
              <tr><td colSpan={6} style={{ textAlign: 'center', padding: 40 }}><Tag size={32} style={{ opacity: 0.3 }} /><div style={{ color: 'var(--text-muted)', marginTop: 8 }}>No categories yet</div></td></tr>
            )}
          </tbody>
        </table>
      </div>

      {modal && (
        <div className="modal-overlay" onClick={() => setModal(null)}>
          <div className="modal" style={{ width: 420 }} onClick={e => e.stopPropagation()}>
            <h3 style={{ margin: 0 }}>{modal === 'create' ? 'New Category' : 'Edit Category'}</h3>
            <div style={{ marginTop: 16, display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>NAME *</div>
                <input className="input-field" style={{ width: '100%' }} value={form.name} onChange={e => setForm(f => ({ ...f, name: e.target.value }))} onKeyDown={e => e.key === 'Enter' && save()} />
              </div>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>PARENT CATEGORY</div>
                <select className="input-field" style={{ width: '100%' }} value={form.parent_id} onChange={e => setForm(f => ({ ...f, parent_id: e.target.value }))}>
                  <option value="">None (Top Level)</option>
                  {parents.filter(p => p.id !== editId).map(p => <option key={p.id} value={p.id}>{p.name}</option>)}
                </select>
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
