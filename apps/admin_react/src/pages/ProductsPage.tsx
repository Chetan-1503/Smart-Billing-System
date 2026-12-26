import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Category, Product, CreateProductRequest, UpdateProductRequest, ProductHistory } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader, formatMoney } from '../components/ui';
import { Plus, Pencil, History, Download } from 'lucide-react';
import { downloadCsv } from '../utils/csv';
import { BarcodeDesignerModal } from '../components/BarcodeDesigner';

interface ProductFormState {
  sku: string;
  name: string;
  barcode: string;
  mrp: string;
  cost_price: string;
  selling_price: string;
  gst_rate: string;
  stock_quantity: string;
  min_stock_level: string;
  hsn_code: string;
  category_id: string;
  is_weighted: boolean;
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
  min_stock_level: '5',
  hsn_code: '',
  category_id: '',
  is_weighted: false,
};

const numOrNull = (v: string): number | undefined => (v.trim() === '' ? undefined : Number(v));

export const ProductsPage: React.FC = () => {
  const { data: products, isLoading, error, refetch } = useApi<Product[]>('/products');
  const { data: categories } = useApi<Category[]>('/categories');
  const [banner, setBanner] = useState('');
  const [showCreate, setShowCreate] = useState(false);
  const [editing, setEditing] = useState<Product | null>(null);
  const [form, setForm] = useState<ProductFormState>(EMPTY_FORM);
  const [saving, setSaving] = useState(false);
  const [historyFor, setHistoryFor] = useState<Product | null>(null);
  const [history, setHistory] = useState<ProductHistory | null>(null);
  const [historyError, setHistoryError] = useState('');
  const [historyLoading, setHistoryLoading] = useState(false);
  const [barcodeProduct, setBarcodeProduct] = useState<Product | null>(null);

  const openHistory = async (p: Product) => {
    setHistoryFor(p);
    setHistory(null);
    setHistoryError('');
    setHistoryLoading(true);
    try {
      const res = await apiClient.get<ProductHistory>(`/products/${p.id}/history`);
      setHistory(res.data ?? null);
    } catch (e) {
      setHistoryError(e instanceof Error ? e.message : 'Failed to load history');
    } finally {
      setHistoryLoading(false);
    }
  };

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
      min_stock_level: String(p.min_stock_level),
      hsn_code: p.hsn_code ?? '',
      category_id: p.category_id ?? '',
      is_weighted: p.is_weighted,
    });
    setEditing(p);
  };

  const setField = (field: Exclude<keyof ProductFormState, 'is_weighted'>) => (e: React.ChangeEvent<HTMLInputElement | HTMLSelectElement>) =>
    setForm((f) => ({ ...f, [field]: e.target.value }));

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setBanner('');
    const details = {
      min_stock_level: numOrNull(form.min_stock_level),
      hsn_code: form.hsn_code.trim() || undefined,
      category_id: form.category_id || undefined,
      is_weighted: form.is_weighted,
      quantity_precision: form.is_weighted ? 3 : 0,
    };
    try {
      if (editing) {
        const body: UpdateProductRequest = {
          name: form.name,
          barcode: form.barcode || undefined,
          mrp: numOrNull(form.mrp),
          cost_price: numOrNull(form.cost_price),
          selling_price: numOrNull(form.selling_price),
          gst_rate: numOrNull(form.gst_rate),
          ...details,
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
          ...details,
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
          <div style={{ display: 'flex', gap: 'var(--space-3)' }}>
            <button
              className="btn btn-secondary"
              onClick={() => downloadCsv('s-mart-products', products ?? [], [
                { header: 'SKU', value: (p) => p.sku },
                { header: 'Name', value: (p) => p.name },
                { header: 'Barcode', value: (p) => p.barcode ?? '' },
                { header: 'MRP', value: (p) => p.mrp },
                { header: 'Cost Price', value: (p) => p.cost_price },
                { header: 'Selling Price', value: (p) => p.selling_price },
                { header: 'GST %', value: (p) => p.gst_rate },
                { header: 'Stock', value: (p) => p.stock_quantity },
                { header: 'Status', value: (p) => (p.is_active ? 'ACTIVE' : 'INACTIVE') },
              ])}
            >
              <Download size={15} style={{ marginRight: 6 }} />
              Export CSV
            </button>
            <button className="btn btn-primary" onClick={openCreate}>
              <Plus size={16} /> New Product
            </button>
          </div>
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
                      <div style={{ display: 'flex', gap: 6 }}>
                        <button
                          className="btn btn-secondary"
                          style={{ padding: '4px 10px' }}
                          title="Design & print barcode"
                          onClick={() => setBarcodeProduct(p)}
                        >
                          🏷
                        </button>
                        <button
                          className="btn btn-secondary"
                          style={{ padding: '4px 10px' }}
                          title="History"
                          onClick={() => openHistory(p)}
                        >
                          <History size={14} />
                        </button>
                        <button className="btn btn-secondary" style={{ padding: '4px 10px' }} onClick={() => openEdit(p)}>
                          <Pencil size={14} />
                        </button>
                      </div>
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
              <div className="input-group">
                <label className="input-label">HSN Code</label>
                <input className="input-field" value={form.hsn_code} onChange={setField('hsn_code')} />
              </div>
              <div className="input-group">
                <label className="input-label">Low-stock Alert At</label>
                <input className="input-field" type="number" min="0" value={form.min_stock_level} onChange={setField('min_stock_level')} />
              </div>
              <div className="input-group">
                <label className="input-label">Category</label>
                <select className="input-field" value={form.category_id} onChange={setField('category_id')}>
                  <option value="">None</option>
                  {(categories ?? []).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                </select>
              </div>
              <label className="check-row">
                <input type="checkbox" checked={form.is_weighted} onChange={(e) => setForm((f) => ({ ...f, is_weighted: e.target.checked }))} />
                Sold by weight (allows 0.350)
              </label>
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Saving…' : editing ? 'Save Changes' : 'Create Product'}
            </button>
          </form>
        </Modal>
      )}
      {historyFor && (
        <Modal
          title={`History — ${historyFor.name} (${historyFor.sku})`}
          onClose={() => setHistoryFor(null)}
          width={960}
        >
          {historyLoading && <div style={{ padding: 'var(--space-5)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading history…</div>}
          {historyError && <ErrorBanner message={historyError} />}
          {history && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
              <section>
                <h4 style={{ margin: '0 0 var(--space-3)', fontWeight: 600 }}>Stock movements ({history.ledger.length})</h4>
                <div className="table-wrap">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>When</th>
                        <th>Type</th>
                        <th>Reference</th>
                        <th style={{ textAlign: 'right' }}>Change</th>
                        <th style={{ textAlign: 'right' }}>Before → After</th>
                      </tr>
                    </thead>
                    <tbody>
                      {history.ledger.map((l) => (
                        <tr key={l.id}>
                          <td style={{ whiteSpace: 'nowrap', color: 'var(--text-secondary)' }}>{new Date(l.created_at).toLocaleString()}</td>
                          <td><span className="badge badge-info">{l.transaction_type}</span></td>
                          <td style={{ color: 'var(--text-secondary)' }}>
                            {l.reference_type ?? '—'}
                            {l.reference_id ? ` · ${l.reference_id.slice(0, 8)}…` : ''}
                          </td>
                          <td style={{
                            textAlign: 'right',
                            fontWeight: 600,
                            color: l.quantity_change > 0 ? 'var(--status-success)' : l.quantity_change < 0 ? 'var(--status-error)' : undefined,
                          }}>
                            {l.quantity_change > 0 ? '+' : ''}{l.quantity_change}
                          </td>
                          <td style={{ textAlign: 'right', color: 'var(--text-secondary)' }}>{l.quantity_before} → {l.quantity_after}</td>
                        </tr>
                      ))}
                      {history.ledger.length === 0 && (
                        <tr><td colSpan={5} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-4)' }}>No stock movements recorded</td></tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </section>

              <section>
                <h4 style={{ margin: '0 0 var(--space-3)', fontWeight: 600 }}>Sales timeline ({history.sales.length})</h4>
                <div className="table-wrap">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>When</th>
                        <th style={{ textAlign: 'right' }}>Qty</th>
                        <th style={{ textAlign: 'right' }}>Unit price</th>
                        <th style={{ textAlign: 'right' }}>Line total</th>
                        <th></th>
                      </tr>
                    </thead>
                    <tbody>
                      {history.sales.map((s, i) => (
                        <tr key={`${s.sale_id}-${i}`}>
                          <td style={{ whiteSpace: 'nowrap', color: 'var(--text-secondary)' }}>{new Date(s.created_at).toLocaleString()}</td>
                          <td style={{ textAlign: 'right' }}>{s.quantity}</td>
                          <td style={{ textAlign: 'right' }}>{formatMoney(s.unit_price)}</td>
                          <td style={{ textAlign: 'right', fontWeight: 600 }}>{formatMoney(s.line_total)}</td>
                          <td style={{ fontFamily: 'monospace', color: 'var(--text-muted)', fontSize: '0.75rem' }}>
                            {s.sale_id.slice(0, 8)}…
                          </td>
                        </tr>
                      ))}
                      {history.sales.length === 0 && (
                        <tr><td colSpan={5} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-4)' }}>Not sold yet</td></tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </section>
            </div>
          )}
        </Modal>
      )}

      {barcodeProduct && (
        <BarcodeDesignerModal product={barcodeProduct} onClose={() => setBarcodeProduct(null)} />
      )}
    </div>
  );
};
