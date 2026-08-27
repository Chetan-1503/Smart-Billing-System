import React, { useState } from 'react';
import { Search, Plus, Trash2, Star, Barcode } from 'lucide-react';
import { apiClient } from '../api/client';
import type { Product, ProductBarcode } from '../api/types';

export const BarcodeManagePage: React.FC = () => {
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<Product[]>([]);
  const [selected, setSelected] = useState<Product | null>(null);
  const [barcodes, setBarcodes] = useState<ProductBarcode[]>([]);
  const [newBarcode, setNewBarcode] = useState('');
  const [newType, setNewType] = useState('EAN13');
  const [loading, setLoading] = useState(false);

  const searchProducts = async () => {
    if (!query.trim()) return;
    setLoading(true);
    try {
      const res = await apiClient.get<Product[]>(`/products`);
      const all = (res as unknown as { data: Product[] }).data ?? [];
      const q = query.toLowerCase();
      setResults(all.filter(p => `${p.name} ${p.sku} ${p.barcode ?? ''}`.toLowerCase().includes(q)).slice(0, 10));
    } finally { setLoading(false); }
  };

  const selectProduct = async (p: Product) => {
    setSelected(p);
    setQuery('');
    setResults([]);
    const res = await apiClient.get<ProductBarcode[]>(`/products/${p.id}/barcodes`);
    setBarcodes((res as unknown as { data: ProductBarcode[] }).data ?? []);
  };

  const addBarcode = async () => {
    if (!selected || !newBarcode.trim()) return;
    try {
      await apiClient.post(`/products/${selected.id}/barcodes`, { barcode: newBarcode.trim(), barcode_type: newType });
      setNewBarcode('');
      const res = await apiClient.get<ProductBarcode[]>(`/products/${selected.id}/barcodes`);
      setBarcodes((res as unknown as { data: ProductBarcode[] }).data ?? []);
    } catch (err) {
      alert(err instanceof Error ? err.message : 'Failed to add barcode');
    }
  };

  const removeBarcode = async (bc: ProductBarcode) => {
    if (!selected || !confirm(`Remove barcode ${bc.barcode}?`)) return;
    await apiClient.delete(`/products/${selected.id}/barcodes/${bc.id}`);
    const res = await apiClient.get<ProductBarcode[]>(`/products/${selected.id}/barcodes`);
    setBarcodes((res as unknown as { data: ProductBarcode[] }).data ?? []);
  };

  const setPrimary = async (bc: ProductBarcode) => {
    if (!selected) return;
    await apiClient.post(`/products/${selected.id}/barcodes/${bc.id}/primary`);
    const res = await apiClient.get<ProductBarcode[]>(`/products/${selected.id}/barcodes`);
    setBarcodes((res as unknown as { data: ProductBarcode[] }).data ?? []);
  };

  return (
    <div className="animate-fade-in">
      <div style={{ marginBottom: 16 }}>
        <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Barcode Management</h1>
        <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>Add multiple barcodes per product — scan any to find the same item</p>
      </div>

      {/* Search */}
      <div className="glass-panel" style={{ padding: 14 }}>
        <div style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-muted)', marginBottom: 6 }}>SELECT PRODUCT</div>
        <div style={{ display: 'flex', gap: 8 }}>
          <div style={{ position: 'relative', flex: 1 }}>
            <Search size={16} style={{ position: 'absolute', left: 12, top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} />
            <input
              className="input-field"
              style={{ width: '100%', paddingLeft: 36 }}
              placeholder="Search product by name or SKU..."
              value={query}
              onChange={e => setQuery(e.target.value)}
              onKeyDown={e => e.key === 'Enter' && searchProducts()}
            />
          </div>
          <button className="btn btn-primary" onClick={searchProducts} disabled={loading}>Search</button>
        </div>
        {results.length > 0 && (
          <div style={{ marginTop: 8, border: '1px solid var(--border-light)', borderRadius: 10, overflow: 'hidden' }}>
            {results.map(p => (
              <button key={p.id} onClick={() => selectProduct(p)} style={{ display: 'flex', justifyContent: 'space-between', width: '100%', padding: '10px 14px', border: 'none', background: 'transparent', cursor: 'pointer', textAlign: 'left' }}>
                <div>
                  <div style={{ fontWeight: 600, fontSize: '0.9rem' }}>{p.name}</div>
                  <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', color: 'var(--text-muted)' }}>SKU: {p.sku} | Main barcode: {p.barcode ?? 'None'}</div>
                </div>
                <span className="tnum" style={{ fontWeight: 700 }}>₹{p.selling_price.toFixed(2)}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Selected product barcodes */}
      {selected && (
        <div className="glass-panel" style={{ padding: 16, marginTop: 16 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 12 }}>
            <div>
              <h3 style={{ margin: 0, fontSize: '1.1rem' }}>{selected.name}</h3>
              <div style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>SKU: {selected.sku} | Main barcode: {selected.barcode ?? 'None'}</div>
            </div>
          </div>

          {/* Add barcode form */}
          <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
            <input className="input-field" style={{ flex: 1 }} placeholder="Enter or scan barcode..." value={newBarcode} onChange={e => setNewBarcode(e.target.value)} onKeyDown={e => e.key === 'Enter' && addBarcode()} />
            <select className="input-field" style={{ width: 110 }} value={newType} onChange={e => setNewType(e.target.value)}>
              <option value="EAN13">EAN-13</option>
              <option value="EAN8">EAN-8</option>
              <option value="UPC">UPC</option>
              <option value="CODE128">CODE128</option>
              <option value="CODE39">CODE39</option>
              <option value="QR">QR Code</option>
            </select>
            <button className="btn btn-primary" disabled={!newBarcode.trim()} onClick={addBarcode}><Plus size={16} /> Add</button>
          </div>

          {/* Barcode list */}
          <table className="data-table">
            <thead><tr><th>Barcode</th><th>Type</th><th>Status</th><th>Added</th><th></th></tr></thead>
            <tbody>
              {selected.barcode && (
                <tr>
                  <td style={{ fontFamily: 'monospace', fontWeight: 600 }}>{selected.barcode}</td>
                  <td><span className="badge badge-info">MAIN</span></td>
                  <td><span className="badge badge-success">Primary</span></td>
                  <td style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>—</td>
                  <td><span style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Product barcode</span></td>
                </tr>
              )}
              {barcodes.map(bc => (
                <tr key={bc.id}>
                  <td style={{ fontFamily: 'monospace', fontWeight: 600 }}>{bc.barcode}</td>
                  <td><span className="badge badge-info">{bc.barcode_type}</span></td>
                  <td>
                    {bc.is_primary ? (
                      <span className="badge badge-success"><Star size={10} /> Primary</span>
                    ) : (
                      <span className="badge badge-neutral">Secondary</span>
                    )}
                  </td>
                  <td style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>{new Date(bc.created_at).toLocaleDateString()}</td>
                  <td>
                    <div style={{ display: 'flex', gap: 4 }}>
                      {!bc.is_primary && (
                        <button className="btn btn-secondary" style={{ padding: '4px 8px' }} title="Set as primary" onClick={() => setPrimary(bc)}>
                          <Star size={13} />
                        </button>
                      )}
                      <button className="btn btn-secondary" style={{ padding: '4px 8px', color: 'var(--status-error)' }} title="Remove" onClick={() => removeBarcode(bc)}>
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
              {barcodes.length === 0 && !selected.barcode && (
                <tr><td colSpan={5} style={{ textAlign: 'center', padding: 30, color: 'var(--text-muted)' }}>No barcodes assigned</td></tr>
              )}
            </tbody>
          </table>
        </div>
      )}

      {!selected && (
        <div className="glass-panel" style={{ padding: 40, marginTop: 16, textAlign: 'center' }}>
          <Barcode size={48} style={{ opacity: 0.2 }} />
          <div style={{ color: 'var(--text-muted)', marginTop: 8 }}>Search and select a product to manage its barcodes</div>
        </div>
      )}
    </div>
  );
};
