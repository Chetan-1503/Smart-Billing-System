import React, { useMemo, useState } from 'react';
import { Modal } from './ui';
import { encodeCode128B } from '../utils/code128';
import type { Product } from '../api/types';

const SIZES = {
  small: { label: 'Small 38×25 mm', module: 1.4, height: 34, nameSize: 8, priceSize: 9 },
  medium: { label: 'Medium 50×30 mm', module: 1.8, height: 44, nameSize: 9.5, priceSize: 11 },
  large: { label: 'Large 62×38 mm', module: 2.2, height: 54, nameSize: 11, priceSize: 13 },
} as const;

type SizeKey = keyof typeof SIZES;

export interface LabelOptions {
  header: string;
  showHeader: boolean;
  showName: boolean;
  showPrice: boolean;
  priceSource: 'mrp' | 'selling';
}

/** Renders one scannable label (header + Code128-B SVG + name + price). */
export const BarcodeSvg: React.FC<{
  value: string;
  options: LabelOptions;
  name?: string;
  mrp?: number;
  sellingPrice?: number;
  size: SizeKey;
}> = ({ value, options, name, mrp = 0, sellingPrice = 0, size }) => {
  const cfg = SIZES[size];
  const bars = useMemo(() => encodeCode128B(value), [value]);
  const quiet = 10 * cfg.module;
  const width = bars.totalModules * cfg.module + quiet * 2;
  let x = quiet;
  const rects: React.ReactNode[] = [];
  let isBar = true;
  for (const w of bars.widths) {
    if (isBar) {
      rects.push(
        <rect key={x} x={x} y={0} width={w * cfg.module} height={cfg.height} fill="#000" />,
      );
    }
    x += w * cfg.module;
    isBar = !isBar;
  }

  const price = options.priceSource === 'selling' ? sellingPrice : mrp;

  return (
    <div style={{ textAlign: 'center', background: '#fff', padding: '6px 8px', borderRadius: 4 }}>
      {options.showHeader && (
        <div style={{
          fontSize: cfg.priceSize, fontWeight: 800, color: '#000',
          letterSpacing: '0.06em', fontFamily: 'Inter, sans-serif',
        }}>
          {options.header || 'S MART'}
        </div>
      )}
      {options.showName && (
        <div style={{
          fontSize: cfg.nameSize, fontWeight: 700, color: '#000',
          whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis',
          fontFamily: 'Inter, sans-serif',
        }}>
          {name ?? value}
        </div>
      )}
      <svg
        width={width}
        height={cfg.height}
        viewBox={`0 0 ${width} ${cfg.height}`}
        style={{ maxWidth: '100%' }}
        role="img"
        aria-label={`barcode ${value}`}
      >
        {rects}
      </svg>
      <div style={{ fontSize: cfg.nameSize - 1.5, color: '#000', fontFamily: 'monospace' }}>{value}</div>
      {options.showPrice && price > 0 && (
        <div style={{ fontSize: cfg.priceSize, fontWeight: 800, color: '#000', fontFamily: 'Inter, sans-serif' }}>
          ₹{price.toFixed(2)}
        </div>
      )}
    </div>
  );
};

export const BarcodeDesignerModal: React.FC<{
  product: Product;
  onClose: () => void;
}> = ({ product, onClose }) => {
  const [size, setSize] = useState<SizeKey>('medium');
  const [copies, setCopies] = useState(12);
  const [opts, setOpts] = useState<LabelOptions>({
    header: 'S MART',
    showHeader: true,
    showName: true,
    showPrice: true,
    priceSource: 'mrp',
  });
  const code = product.barcode || product.sku;

  const patch = (p: Partial<LabelOptions>) => setOpts((o) => ({ ...o, ...p }));

  const print = () => {
    const w = window.open('', '_blank', 'width=420,height=560');
    if (!w) return;
    const labelHtml = Array.from({ length: Math.max(1, Math.min(200, copies)) })
      .map(() => document.getElementById('barcode-master')?.innerHTML ?? '')
      .join('<div style="height:6mm"></div>');
    w.document.write(`<!doctype html><html><head><title>Barcodes — ${product.name}</title>
      <style>
        @page { margin: 4mm; }
        body { font-family: Inter, sans-serif; }
      </style></head><body>${labelHtml}</body></html>`);
    w.document.close();
    w.focus();
    setTimeout(() => { w.print(); }, 250);
  };

  const toggleRow: React.CSSProperties = {
    display: 'flex', alignItems: 'center', justifyContent: 'space-between',
    fontSize: '0.84rem', gap: 10,
  };

  return (
    <Modal title={`🏷 Barcode Designer — ${product.name}`} onClose={onClose} width={600}>
      <div style={{ display: 'flex', gap: 18, alignItems: 'flex-start', flexWrap: 'wrap' }}>
        {/* Live preview */}
        <div style={{
          border: '1px solid var(--border-light)', borderRadius: 8,
          overflow: 'hidden', flexShrink: 0, alignSelf: 'center',
        }}>
          <div id="barcode-master">
            <BarcodeSvg
              value={code}
              name={product.name}
              mrp={product.mrp}
              sellingPrice={product.selling_price}
              size={size}
              options={opts}
            />
          </div>
        </div>

        {/* Design controls */}
        <div style={{ flex: 1, minWidth: 230, display: 'flex', flexDirection: 'column', gap: 11 }}>
          <div className="input-group" style={{ marginBottom: 0 }}>
            <label className="input-label">Label size</label>
            <select className="input-field" value={size} onChange={(e) => setSize(e.target.value as SizeKey)}>
              {(Object.keys(SIZES) as SizeKey[]).map((k) => (
                <option key={k} value={k}>{SIZES[k].label}</option>
              ))}
            </select>
          </div>

          <div className="input-group" style={{ marginBottom: 0 }}>
            <label className="input-label">Store / header text</label>
            <input
              className="input-field"
              value={opts.header}
              onChange={(e) => patch({ header: e.target.value })}
              placeholder="S MART"
            />
          </div>

          <label style={toggleRow}>
            <span>Show store header</span>
            <input type="checkbox" checked={opts.showHeader} onChange={(e) => patch({ showHeader: e.target.checked })} />
          </label>
          <label style={toggleRow}>
            <span>Show product name</span>
            <input type="checkbox" checked={opts.showName} onChange={(e) => patch({ showName: e.target.checked })} />
          </label>
          <label style={toggleRow}>
            <span>Show price</span>
            <input type="checkbox" checked={opts.showPrice} onChange={(e) => patch({ showPrice: e.target.checked })} />
          </label>
          {opts.showPrice && (
            <div className="input-group" style={{ marginBottom: 0 }}>
              <label className="input-label">Price on label</label>
              <select
                className="input-field"
                value={opts.priceSource}
                onChange={(e) => patch({ priceSource: e.target.value as LabelOptions['priceSource'] })}
              >
                <option value="mrp">MRP (₹{product.mrp.toFixed(2)})</option>
                <option value="selling">Selling price (₹{product.selling_price.toFixed(2)})</option>
              </select>
            </div>
          )}

          <div className="input-group" style={{ marginBottom: 0 }}>
            <label className="input-label">Copies to print</label>
            <input
              className="input-field"
              type="number"
              min={1}
              max={200}
              value={copies}
              onChange={(e) => setCopies(Number(e.target.value))}
            />
          </div>

          <button className="btn btn-primary" onClick={print}>
            🖨 Print {copies} label{copies === 1 ? '' : 's'}
          </button>
          <div style={{ fontSize: '0.72rem', color: 'var(--text-muted)' }}>
            Code: <span style={{ fontFamily: 'monospace' }}>{code}</span> · Code-128 B
          </div>
        </div>
      </div>
    </Modal>
  );
};
