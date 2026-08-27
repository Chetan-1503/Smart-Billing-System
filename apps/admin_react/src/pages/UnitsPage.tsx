import React, { useState } from 'react';
import { Plus, Pencil, X, Ruler } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Unit } from '../api/types';
import { formatDateTime } from '../components/ui';

export const UnitsPage: React.FC = () => {
  const { data: units, refetch } = useApi<Unit[]>('/units');
  const [modal, setModal] = useState<'create' | 'edit' | null>(null);
  const [form, setForm] = useState({ name: '', abbreviation: '' });
  const [editId, setEditId] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const openCreate = () => { setForm({ name: '', abbreviation: '' }); setEditId(null); setModal('create'); };
  const openEdit = (u: Unit) => { setForm({ name: u.name, abbreviation: u.abbreviation }); setEditId(u.id); setModal('edit'); };

  const save = async () => {
    if (!form.name.trim() || !form.abbreviation.trim()) return;
    setSaving(true);
    try {
      if (modal === 'create') {
        await apiClient.post('/units', { name: form.name.trim(), abbreviation: form.abbreviation.trim() });
      } else if (editId) {
        await apiClient.put(`/units/${editId}`, { name: form.name.trim(), abbreviation: form.abbreviation.trim() });
      }
      setModal(null);
      refetch();
    } finally { setSaving(false); }
  };

  const deleteUnit = async (id: string) => {
    if (!confirm('Delete this unit? Products using it will keep their records.')) return;
    await apiClient.delete(`/units/${id}`);
    refetch();
  };

  return (
    <div className="animate-fade-in">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
        <div>
          <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Units</h1>
          <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>Measurement units for products (kg, g, L, pcs, etc.)</p>
        </div>
        <button className="btn btn-primary" onClick={openCreate}><Plus size={16} /> New Unit</button>
      </div>

      <div className="glass-panel" style={{ padding: 0, overflow: 'hidden' }}>
        <table className="data-table">
          <thead><tr><th>Name</th><th>Abbreviation</th><th>Created</th><th></th></tr></thead>
          <tbody>
            {(units ?? []).map(u => (
              <tr key={u.id}>
                <td style={{ fontWeight: 600 }}>{u.name}</td>
                <td><span className="badge badge-info">{u.abbreviation}</span></td>
                <td style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>{formatDateTime(u.created_at)}</td>
                <td>
                  <div style={{ display: 'flex', gap: 4 }}>
                    <button className="btn btn-secondary" style={{ padding: '4px 8px' }} onClick={() => openEdit(u)}><Pencil size={13} /></button>
                    <button className="btn btn-secondary" style={{ padding: '4px 8px', color: 'var(--status-error)' }} onClick={() => deleteUnit(u.id)}><X size={13} /></button>
                  </div>
                </td>
              </tr>
            ))}
            {(!units || units.length === 0) && (
              <tr><td colSpan={4} style={{ textAlign: 'center', padding: 40 }}><Ruler size={32} style={{ opacity: 0.3 }} /><div style={{ color: 'var(--text-muted)', marginTop: 8 }}>No units</div></td></tr>
            )}
          </tbody>
        </table>
      </div>

      {modal && (
        <div className="modal-overlay" onClick={() => setModal(null)}>
          <div className="modal" style={{ width: 400 }} onClick={e => e.stopPropagation()}>
            <h3 style={{ margin: 0 }}>{modal === 'create' ? 'New Unit' : 'Edit Unit'}</h3>
            <div style={{ marginTop: 16, display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>NAME *</div>
                <input className="input-field" style={{ width: '100%' }} placeholder="e.g. Kilograms" value={form.name} onChange={e => setForm(f => ({ ...f, name: e.target.value }))} />
              </div>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>ABBREVIATION *</div>
                <input className="input-field" style={{ width: '100%' }} placeholder="e.g. kg" value={form.abbreviation} onChange={e => setForm(f => ({ ...f, abbreviation: e.target.value }))} onKeyDown={e => e.key === 'Enter' && save()} />
              </div>
            </div>
            <div style={{ marginTop: 16, display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button className="btn btn-secondary" onClick={() => setModal(null)}>Cancel</button>
              <button className="btn btn-primary" disabled={saving || !form.name.trim() || !form.abbreviation.trim()} onClick={save}>{saving ? 'Saving...' : 'Save'}</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
