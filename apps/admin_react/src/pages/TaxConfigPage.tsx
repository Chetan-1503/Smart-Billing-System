import React, { useState } from 'react';
import { Plus, Pencil, X, Receipt } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Tax } from '../api/types';

export const TaxConfigPage: React.FC = () => {
  const { data: taxes, refetch } = useApi<Tax[]>('/taxes');
  const [modal, setModal] = useState<'create' | 'edit' | null>(null);
  const [form, setForm] = useState({ name: '', hsn_code: '', cgst_rate: '', sgst_rate: '', igst_rate: '', cess_rate: '' });
  const [editId, setEditId] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const openCreate = () => { setForm({ name: '', hsn_code: '', cgst_rate: '', sgst_rate: '', igst_rate: '0', cess_rate: '0' }); setEditId(null); setModal('create'); };
  const openEdit = (t: Tax) => {
    setForm({ name: t.name, hsn_code: t.hsn_code ?? '', cgst_rate: String(t.cgst_rate), sgst_rate: String(t.sgst_rate), igst_rate: String(t.igst_rate), cess_rate: String(t.cess_rate) });
    setEditId(t.id); setModal('edit');
  };

  const save = async () => {
    if (!form.name.trim()) return;
    setSaving(true);
    try {
      const payload = {
        name: form.name.trim(),
        hsn_code: form.hsn_code || null,
        cgst_rate: parseFloat(form.cgst_rate) || 0,
        sgst_rate: parseFloat(form.sgst_rate) || 0,
        igst_rate: parseFloat(form.igst_rate) || 0,
        cess_rate: parseFloat(form.cess_rate) || 0,
      };
      if (modal === 'create') {
        await apiClient.post('/taxes', payload);
      } else if (editId) {
        await apiClient.put(`/taxes/${editId}`, payload);
      }
      setModal(null);
      refetch();
    } finally { setSaving(false); }
  };

  const deactivate = async (id: string) => {
    if (!confirm('Deactivate this tax rate?')) return;
    await apiClient.delete(`/taxes/${id}`);
    refetch();
  };

  return (
    <div className="animate-fade-in">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
        <div>
          <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Tax Configuration</h1>
          <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>GST slabs — CGST + SGST (intra-state) / IGST (inter-state)</p>
        </div>
        <button className="btn btn-primary" onClick={openCreate}><Plus size={16} /> New Tax Rate</button>
      </div>

      <div className="glass-panel" style={{ padding: 0, overflow: 'hidden' }}>
        <table className="data-table">
          <thead><tr><th>Name</th><th>HSN</th><th>CGST %</th><th>SGST %</th><th>IGST %</th><th>Cess %</th><th>Status</th><th></th></tr></thead>
          <tbody>
            {(taxes ?? []).map(t => {
              const total = t.cgst_rate + t.sgst_rate;
              return (
                <tr key={t.id}>
                  <td style={{ fontWeight: 600 }}>{t.name}</td>
                  <td style={{ fontFamily: 'monospace', fontSize: '0.8rem' }}>{t.hsn_code ?? '—'}</td>
                  <td className="tnum">{t.cgst_rate.toFixed(1)}%</td>
                  <td className="tnum">{t.sgst_rate.toFixed(1)}%</td>
                  <td className="tnum">{t.igst_rate.toFixed(1)}%</td>
                  <td className="tnum">{t.cess_rate.toFixed(1)}%</td>
                  <td>
                    <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                      <span className={`badge ${t.is_active ? 'badge-success' : 'badge-error'}`}>{t.is_active ? 'Active' : 'Inactive'}</span>
                      <span className="badge badge-info">Total {total.toFixed(1)}%</span>
                    </div>
                  </td>
                  <td>
                    <div style={{ display: 'flex', gap: 4 }}>
                      <button className="btn btn-secondary" style={{ padding: '4px 8px' }} onClick={() => openEdit(t)}><Pencil size={13} /></button>
                      {t.is_active && <button className="btn btn-secondary" style={{ padding: '4px 8px', color: 'var(--status-error)' }} onClick={() => deactivate(t.id)}><X size={13} /></button>}
                    </div>
                  </td>
                </tr>
              );
            })}
            {(!taxes || taxes.length === 0) && (
              <tr><td colSpan={8} style={{ textAlign: 'center', padding: 40 }}><Receipt size={32} style={{ opacity: 0.3 }} /><div style={{ color: 'var(--text-muted)', marginTop: 8 }}>No tax rates</div></td></tr>
            )}
          </tbody>
        </table>
      </div>

      {modal && (
        <div className="modal-overlay" onClick={() => setModal(null)}>
          <div className="modal" style={{ width: 460 }} onClick={e => e.stopPropagation()}>
            <h3 style={{ margin: 0 }}>{modal === 'create' ? 'New Tax Rate' : 'Edit Tax Rate'}</h3>
            <div style={{ marginTop: 16, display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
              <div style={{ gridColumn: '1 / -1' }}>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>NAME *</div>
                <input className="input-field" style={{ width: '100%' }} placeholder="e.g. GST 18%" value={form.name} onChange={e => setForm(f => ({ ...f, name: e.target.value }))} />
              </div>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>HSN CODE</div>
                <input className="input-field" style={{ width: '100%' }} value={form.hsn_code} onChange={e => setForm(f => ({ ...f, hsn_code: e.target.value }))} />
              </div>
              <div />
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>CGST % *</div>
                <input className="input-field tnum" style={{ width: '100%' }} inputMode="decimal" value={form.cgst_rate} onChange={e => setForm(f => ({ ...f, cgst_rate: e.target.value }))} />
              </div>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>SGST % *</div>
                <input className="input-field tnum" style={{ width: '100%' }} inputMode="decimal" value={form.sgst_rate} onChange={e => setForm(f => ({ ...f, sgst_rate: e.target.value }))} />
              </div>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>IGST % (Inter-state)</div>
                <input className="input-field tnum" style={{ width: '100%' }} inputMode="decimal" value={form.igst_rate} onChange={e => setForm(f => ({ ...f, igst_rate: e.target.value }))} />
              </div>
              <div>
                <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 4 }}>CESS %</div>
                <input className="input-field tnum" style={{ width: '100%' }} inputMode="decimal" value={form.cess_rate} onChange={e => setForm(f => ({ ...f, cess_rate: e.target.value }))} />
              </div>
              <div style={{ gridColumn: '1 / -1', background: 'var(--bg-secondary)', borderRadius: 8, padding: 10, fontSize: '0.85rem' }}>
                Intra-state: CGST + SGST = <strong>{(parseFloat(form.cgst_rate) || 0) + (parseFloat(form.sgst_rate) || 0)}%</strong>
                &nbsp;&nbsp;|&nbsp;&nbsp;
                Inter-state: IGST = <strong>{parseFloat(form.igst_rate) || 0}%</strong>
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
