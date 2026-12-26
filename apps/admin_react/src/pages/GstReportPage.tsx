import React, { useState } from 'react';
import { Download } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import type { GstReportRow } from '../api/types';
import { ErrorBanner, PageHeader, formatMoney } from '../components/ui';
import { downloadCsv } from '../utils/csv';

const isoDate = (date: Date) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;

const monthRange = (offset: number) => {
  const now = new Date();
  return {
    from: isoDate(new Date(now.getFullYear(), now.getMonth() + offset, 1)),
    to: isoDate(new Date(now.getFullYear(), now.getMonth() + offset + 1, 0)),
  };
};

const sum = (rows: GstReportRow[], key: 'taxable_value' | 'cgst' | 'sgst' | 'total_tax' | 'invoice_value') =>
  rows.reduce((total, row) => total + row[key], 0);

export const GstReportPage: React.FC = () => {
  const [range, setRange] = useState(() => monthRange(0));
  const { data, isLoading, error } = useApi<GstReportRow[]>(`/reports/gst?from=${range.from}&to=${range.to}`);
  const rows = data ?? [];
  const rates = [...new Set(rows.map((row) => row.gst_rate))];

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="GST Report"
        subtitle="Tax collected by rate and HSN code, after returns. Use it to prepare GSTR-1."
        actions={
          <button
            className="btn btn-secondary"
            disabled={rows.length === 0}
            onClick={() => downloadCsv(`gst-${range.from}-to-${range.to}`, rows, [
              { header: 'GST Rate %', value: (r) => r.gst_rate },
              { header: 'HSN Code', value: (r) => r.hsn_code },
              { header: 'Quantity', value: (r) => r.quantity },
              { header: 'Taxable Value', value: (r) => r.taxable_value },
              { header: 'CGST', value: (r) => r.cgst },
              { header: 'SGST', value: (r) => r.sgst },
              { header: 'Total Tax', value: (r) => r.total_tax },
              { header: 'Invoice Value', value: (r) => r.invoice_value },
            ])}
          >
            <Download size={15} /> Export CSV
          </button>
        }
      />

      <div style={{ display: 'flex', gap: 'var(--space-3)', alignItems: 'center', flexWrap: 'wrap' }}>
        <button className="btn btn-secondary" onClick={() => setRange(monthRange(0))}>This month</button>
        <button className="btn btn-secondary" onClick={() => setRange(monthRange(-1))}>Last month</button>
        <input aria-label="From" type="date" className="input-field" value={range.from} max={range.to}
          onChange={(e) => e.target.value && setRange({ ...range, from: e.target.value })} />
        <span style={{ color: 'var(--text-muted)' }}>to</span>
        <input aria-label="To" type="date" className="input-field" value={range.to} min={range.from}
          onChange={(e) => e.target.value && setRange({ ...range, to: e.target.value })} />
      </div>

      {error && <ErrorBanner message={error.message} />}

      <div className="stat-grid">
        {([['Taxable value', 'taxable_value'], ['CGST', 'cgst'], ['SGST', 'sgst'], ['Total GST', 'total_tax']] as const).map(([label, key]) => (
          <div key={key} className="stat-card"><span>{label}</span><strong className="tnum">{formatMoney(sum(rows, key))}</strong></div>
        ))}
      </div>

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        <div className="table-wrap">
          <table className="data-table">
            <thead>
              <tr>{['GST rate', 'HSN', 'Quantity', 'Taxable value', 'CGST', 'SGST', 'Total GST', 'Invoice value'].map((h, i) => (
                <th key={h} className={i > 1 ? 'num' : ''}>{h}</th>
              ))}</tr>
            </thead>
            <tbody>
              {rates.map((rate) => {
                const group = rows.filter((row) => row.gst_rate === rate);
                return (
                  <React.Fragment key={rate}>
                    {group.map((row) => (
                      <tr key={row.hsn_code}>
                        <td>{row.gst_rate}%</td>
                        <td style={{ fontFamily: 'monospace' }}>{row.hsn_code}</td>
                        <td className="num">{row.quantity.toLocaleString('en-IN', { maximumFractionDigits: 3 })}</td>
                        <td className="num">{formatMoney(row.taxable_value)}</td>
                        <td className="num">{formatMoney(row.cgst)}</td>
                        <td className="num">{formatMoney(row.sgst)}</td>
                        <td className="num">{formatMoney(row.total_tax)}</td>
                        <td className="num">{formatMoney(row.invoice_value)}</td>
                      </tr>
                    ))}
                    <tr className="subtotal">
                      <td colSpan={3}>Total at {rate}%</td>
                      {(['taxable_value', 'cgst', 'sgst', 'total_tax', 'invoice_value'] as const).map((key) => (
                        <td key={key} className="num">{formatMoney(sum(group, key))}</td>
                      ))}
                    </tr>
                  </React.Fragment>
                );
              })}
              {!isLoading && rows.length === 0 && (
                <tr><td colSpan={8} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>No sales in this period.</td></tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
