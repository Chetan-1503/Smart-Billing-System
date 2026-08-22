import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Product, CreateProductRequest, UpdateProductRequest } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader, formatMoney } from '../components/ui';
import { Plus, Pencil } from 'lucide-react';

interface ProductFormState {
  sku: string;
  name: string;
  barcode: string;
  mrp: string;
  cost_price: string;
  selling_price: string;
  gst_rate: string;
  stock_quantity: string;
}

const EMPTY_FORM: ProductFormState = {
  sku: '',
  name: '',
  barcode: '',
  mrp: '',
  cost_price: '',
  selling_price: '',
  gst_rate: '5',
  stock_quantity: '0',
};

const numOrNull = (v: string): number | undefined => (v.trim() === '' ? undefined : Number(v));

export const ProductsPage: React.FC = () => {
  const { data: products, isLoading, error, refetch } = useApi<Product[]>('/products');
  const [banner, setBanner] = useState('');
  const [showCreate, setShowCreate] = useState(false);
  const [editing, setEditing] = useState<Product | null>(null);
  const [form, setForm] = useState<ProductFormState>(EMPTY_FORM);
  const [saving, setSaving] = useState(false);

  const openCreate = () => {
    setForm(EMPTY_FORM);
    setShowCreate(true);
  };

  const openEdit = (p: Product) => {
    setForm({
      sku: p.sku,
      name: p.name,
      barcode: p.barcode ?? '',
      mrp: String(p.mrp),
      cost_price: String(p.cost_price),
      selling_price: String(p.selling_price),
      gst_rate: String(p.gst_rate),
      stock_quantity: String(p.stock_quantity),
    });
    setEditing(p);
  };

  const setField = (field: keyof ProductFormState) => (e: React.ChangeEvent<HTMLInputElement>) =>
    setForm((f) => ({ ...f, [field]: e.target.value }));

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setBanner('');
    try {
      if (editing) {
        const body: UpdateProductRequest = {
          name: form.name,
          barcode: form.barcode || undefined,
          mrp: numOrNull(form.mrp),
          cost_price: numOrNull(form.cost_price),
          selling_price: numOrNull(form.selling_price),
          gst_rate: numOrNull(form.gst_rate),
        };
        await apiClient.put(`/products/${editing.id}`, body);
      } else {
        const body: CreateProductRequest = {
          sku: form.sku.trim(),
          name: form.name.trim(),
          barcode: form.barcode || undefined,
          mrp: Number(form.mrp),
          cost_price: Number(form.cost_price),
          selling_price: numOrNull(form.selling_price),
          gst_rate: numOrNull(form.gst_rate),
          stock_quantity: numOrNull(form.stock_quantity),
        };
        await apiClient.post('/products', body);
      }
      setEditing(null);
      setShowCreate(false);
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to save product');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Products"
        subtitle={`${products?.length ?? 0} products in catalog`}
        actions={
          <button className="btn btn-primary" onClick={openCreate}>
            <Plus size={16} /> New Product
          </button>
        }
      />

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading products…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>SKU</th>
                  <th>Name</th>
                  <th>Barcode</th>
                  <th>MRP</th>
                  <th>Cost</th>
                  <th>Selling</th>
                  <th>GST %</th>
                  <th>Stock</th>
                  <th>Status</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(products ?? []).map((p) => (
                  <tr key={p.id}>
                    <td style={{ fontFamily: 'monospace' }}>{p.sku}</td>
                    <td>{p.name}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{p.barcode ?? '—'}</td>
                    <td>{formatMoney(p.mrp)}</td>
                    <td>{formatMoney(p.cost_price)}</td>
                    <td style={{ fontWeight: 600 }}>{formatMoney(p.selling_price)}</td>
                    <td>{p.gst_rate}%</td>
                    <td>{p.stock_quantity}</td>
                    <td>
                      <Badge label={p.is_active ? 'ACTIVE' : 'INACTIVE'} />
                    </td>
                    <td>
                      <button className="btn btn-secondary" style={{ padding: '4px 10px' }} onClick={() => openEdit(p)}>
                        <Pencil size={14} />
                      </button>
                    </td>
                  </tr>
                ))}
                {!isLoading && (products ?? []).length === 0 && (
                  <tr>
                    <td colSpan={10} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>
                      No products yet
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {(showCreate || editing) && (
        <Modal title={editing ? `Edit ${editing.sku}` : 'New Product'} onClose={() => { setShowCreate(false); setEditing(null); }}>
          <form onSubmit={submit}>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', columnGap: 'var(--space-4)' }}>
              <div className="input-group">
                <label className="input-label">SKU *</label>
                <input className="input-field" value={form.sku} onChange={setField('sku')} required disabled={!!editing} />
              </div>
              <div className="input-group">
                <label className="input-label">Barcode</label>
                <input className="input-field" value={form.barcode} onChange={setField('barcode')} />
              </div>
              <div className="input-group" style={{ gridColumn: '1 / -1' }}>
                <label className="input-label">Name *</label>
                <input className="input-field" value={form.name} onChange={setField('name')} required />
              </div>
              <div className="input-group">
                <label className="input-label">MRP (₹) *</label>
                <input className="input-field" type="number" step="0.01" min="0" value={form.mrp} onChange={setField('mrp')} required />
              </div>
              <div className="input-group">
                <label className="input-label">Cost Price (₹) *</label>
                <input className="input-field" type="number" step="0.01" min="0" value={form.cost_price} onChange={setField('cost_price')} required />
              </div>
              <div className="input-group">
                <label className="input-label">Selling Price (₹)</label>
                <input className="input-field" type="number" step="0.01" min="0" value={form.selling_price} onChange={setField('selling_price')} />
              </div>
              {!editing && (
                <div className="input-group">
                  <label className="input-label">Opening Stock</label>
                  <input className="input-field" type="number" value={form.stock_quantity} onChange={setField('stock_quantity')} />
                </div>
              )}
              <div className="input-group">
                <label className="input-label">GST Rate (%)</label>
                <input className="input-field" type="number" step="0.01" min="0" max="100" value={form.gst_rate} onChange={setField('gst_rate')} />
              </div>
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Saving…' : editing ? 'Save Changes' : 'Create Product'}
            </button>
          </form>
        </Modal>
      )}
    </div>
  );
};
