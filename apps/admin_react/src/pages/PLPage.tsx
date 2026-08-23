import React, { useMemo, useState } from 'react';
import { Download } from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { CategoryTotal, ProfitReportRow } from '../api/types';
import { ErrorBanner, PageHeader } from '../components/ui';
import { downloadCsv } from '../utils/csv';

const money = (v: number): string => v.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });

const monthBounds = (period: string): { from: string; to: string } => {
  const [y, m] = period.split('-').map(Number);
  const first = new Date(Date.UTC(y, m - 1, 1));
  const last = new Date(Date.UTC(y, m, 0));
  return { from: first.toISOString().slice(0, 10), to: last.toISOString().slice(0, 10) };
};

export const PLPage: React.FC = () => {
  const { data: rows, isLoading, error } = useApi<ProfitReportRow[]>('/reports/profit?limit=12');
  const [openPeriod, setOpenPeriod] = useState<string | null>(null);
  const [breakdown, setBreakdown] = useState<CategoryTotal[]>([]);
  const [bdError, setBdError] = useState('');

  const totals = useMemo(() => {
    const r = rows ?? [];
    return {
      revenue: r.reduce((s, x) => s + x.net_revenue, 0),
      cogs: r.reduce((s, x) => s + x.cost_of_goods, 0),
      gross: r.reduce((s, x) => s + x.gross_profit, 0),
      expenses: r.reduce((s, x) => s + x.operating_expenses, 0),
      net: r.reduce((s, x) => s + x.net_profit, 0),
    };
  }, [rows]);

  const togglePeriod = async (period: string) => {
    if (openPeriod === period) {
      setOpenPeriod(null);
      setBreakdown([]);
      return;
    }
    setOpenPeriod(period);
    setBdError('');
    try {
      const { from, to } = monthBounds(period);
      const res = await apiClient.get<CategoryTotal[]>(`/expenses/summary?from=${from}&to=${to}`);
      setBreakdown(res.data ?? []);
    } catch (e) {
      setBdError(e instanceof Error ? e.message : 'Failed to load expense breakdown');
    }
  };

  const exportCsv = () => downloadCsv('s-mart-pnl-12mo', rows ?? [], [
    { header: 'Period', value: (r) => r.period },
    { header: 'Net Revenue', value: (r) => r.net_revenue },
    { header: 'COGS', value: (r) => r.cost_of_goods },
    { header: 'Gross Profit', value: (r) => r.gross_profit },
    { header: 'Operating Expenses', value: (r) => r.operating_expenses },
    { header: 'Net Profit', value: (r) => r.net_profit },
    { header: 'Net Margin %', value: (r) => (r.net_revenue ? ((r.net_profit / r.net_revenue) * 100).toFixed(1) : '0.0') },
  ]);

  const line = (label: string, value: number, opts?: { strong?: boolean; negative?: boolean; indent?: boolean; rawValue?: string }) => (
    <div
      key={label}
      style={{
        display: 'flex',
        justifyContent: 'space-between',
        padding: 'var(--space-2) var(--space-3)',
        paddingLeft: opts?.indent ? 'var(--space-6)' : undefined,
        fontWeight: opts?.strong ? 700 : 400,
        color: opts?.negative ? 'var(--status-error)' : undefined,
        borderBottom: '1px solid var(--border-medium)',
      }}
    >
      <span>{label}</span>
      <span>{opts?.rawValue ?? money(value)}</span>
    </div>
  );

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Profit & Loss"
        subtitle="Revenue → COGS → gross → operating expenses → true net"
        actions={
          <button className="btn btn-secondary" onClick={exportCsv} disabled={!rows?.length}>
            <Download size={15} style={{ marginRight: 6 }} />
            Export CSV
          </button>
        }
      />

      {error && <ErrorBanner message={error.message} />}
      {bdError && <ErrorBanner message={bdError} />}

      {/* Statement summary for the visible window */}
      {!isLoading && rows && rows.length > 0 && (
        <div className="glass-panel" style={{ padding: 'var(--space-5)', maxWidth: 560 }}>
          <h3 style={{ marginTop: 0, marginBottom: 'var(--space-4)', fontWeight: 600 }}>
            Trailing period ({rows.length} month{rows.length > 1 ? 's' : ''})
          </h3>
          {line('Net revenue', totals.revenue)}
          {line('− Cost of goods sold', totals.cogs)}
          {line('= Gross profit', totals.gross, { strong: true })}
          {line('− Operating expenses', totals.expenses)}
          {line('= Net profit', totals.net, { strong: true, negative: totals.net < 0 })}
          {line(
            'Net margin',
            totals.revenue ? Number(((totals.net / totals.revenue) * 100).toFixed(1)) : 0,
            {
              indent: true,
              rawValue: `${totals.revenue ? ((totals.net / totals.revenue) * 100).toFixed(1) : '0.0'}%`,
            },
          )}
        </div>
      )}

      {/* Month-by-month table */}
      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading P/L…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Month</th>
                  <th style={{ textAlign: 'right' }}>Net revenue</th>
                  <th style={{ textAlign: 'right' }}>COGS</th>
                  <th style={{ textAlign: 'right' }}>Gross profit</th>
                  <th style={{ textAlign: 'right' }}>Expenses</th>
                  <th style={{ textAlign: 'right' }}>Net profit</th>
                  <th style={{ textAlign: 'right' }}>Margin</th>
                </tr>
              </thead>
              <tbody>
                {(rows ?? []).map((r) => {
                  const margin = r.net_revenue ? (r.net_profit / r.net_revenue) * 100 : 0;
                  const isOpen = openPeriod === r.period;
                  return (
                    <React.Fragment key={r.period}>
                      <tr
                        onClick={() => togglePeriod(r.period)}
                        style={{ cursor: 'pointer', background: isOpen ? 'var(--bg-surface-hover)' : undefined }}
                        title="Click for expense breakdown"
                      >
                        <td style={{ fontWeight: 600 }}>{isOpen ? '▾ ' : '▸ '}{r.period}</td>
                        <td style={{ textAlign: 'right' }}>{money(r.net_revenue)}</td>
                        <td style={{ textAlign: 'right', color: 'var(--text-secondary)' }}>{money(r.cost_of_goods)}</td>
                        <td style={{ textAlign: 'right' }}>{money(r.gross_profit)}</td>
                        <td style={{ textAlign: 'right', color: 'var(--status-warning)' }}>{money(r.operating_expenses)}</td>
                        <td style={{
                          textAlign: 'right',
                          fontWeight: 700,
                          color: r.net_profit < 0 ? 'var(--status-error)' : 'var(--status-success)',
                        }}>
                          {money(r.net_profit)}
                        </td>
                        <td style={{ textAlign: 'right', color: margin < 0 ? 'var(--status-error)' : 'var(--text-secondary)' }}>
                          {margin.toFixed(1)}%
                        </td>
                      </tr>
                      {isOpen && (
                        <tr>
                          <td colSpan={7} style={{ background: 'var(--bg-surface-hover)', padding: 'var(--space-3) var(--space-6)' }}>
                            {breakdown.length === 0 ? (
                              <em style={{ color: 'var(--text-muted)' }}>No expenses recorded this month</em>
                            ) : (
                              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 'var(--space-4)' }}>
                                {breakdown.map((b) => (
                                  <div key={b.category} className="glass-panel" style={{ padding: 'var(--space-3) var(--space-4)', minWidth: 160 }}>
                                    <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>{b.category}</div>
                                    <div style={{ fontWeight: 700 }}>{money(b.total)}</div>
                                    <div style={{ fontSize: '0.75rem', color: 'var(--text-secondary)' }}>{b.entry_count} entries</div>
                                  </div>
                                ))}
                              </div>
                            )}
                          </td>
                        </tr>
                      )}
                    </React.Fragment>
                  );
                })}
                {!isLoading && (rows ?? []).length === 0 && (
                  <tr><td colSpan={7} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-5)' }}>No sales recorded yet</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <p style={{ color: 'var(--text-muted)', fontSize: '0.8rem', margin: 0 }}>
        Tip: click a month row to expand its expense-category breakdown.
      </p>
    </div>
  );
};
