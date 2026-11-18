import React, { useMemo, useState } from 'react';
import { Link } from 'react-router-dom';
import {
  ResponsiveContainer, AreaChart, Area, BarChart, Bar,
  XAxis, YAxis, CartesianGrid, Tooltip,
} from 'recharts';
import { useApi } from '../hooks/useApi';
import type { DailySalesRow, InventoryReportRow, ProfitReportRow, Sale } from '../api/types';
import { formatMoney } from '../components/ui';
import {
  DollarSign, ShoppingBag, AlertTriangle, TrendingUp, TrendingDown, Eye,
} from 'lucide-react';

const KpiCard: React.FC<{
  title: string;
  value: string;
  sub?: string;
  icon: React.ElementType;
  trend?: { value: number; label: string };
  tone?: 'default' | 'warning';
}> = ({ title, value, sub, icon: Icon, trend, tone = 'default' }) => (
  <div style={{
    backgroundColor: 'var(--bg-surface)',
    border: '1px solid var(--border-light)',
    borderRadius: 12,
    padding: '14px 16px',
    display: 'flex', flexDirection: 'column', gap: 6,
    boxShadow: 'var(--shadow-sm)',
  }}>
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
      <h3 style={{ color: 'var(--text-secondary)', fontSize: '0.78rem', fontWeight: 600, letterSpacing: '0.03em' }}>
        {title}
      </h3>
      <Icon size={17} color={tone === 'warning' ? 'var(--status-warning)' : 'var(--accent-primary)'} />
    </div>
    <div className="tnum" style={{ fontSize: '1.55rem', fontWeight: 800, color: 'var(--text-primary)', lineHeight: 1.1 }}>
      {value}
    </div>
    <div style={{ display: 'flex', alignItems: 'center', gap: 8, minHeight: 18 }}>
      {trend && (
        <span style={{
          display: 'inline-flex', alignItems: 'center', gap: 3,
          fontSize: '0.7rem', fontWeight: 700,
          color: trend.value >= 0 ? 'var(--status-success)' : 'var(--status-error)',
          background: trend.value >= 0 ? 'rgba(22,163,74,0.1)' : 'rgba(220,38,38,0.08)',
          padding: '2px 7px', borderRadius: 999,
        }}>
          {trend.value >= 0 ? <TrendingUp size={11} /> : <TrendingDown size={11} />}
          {trend.label}
        </span>
      )}
      {sub && <span className="tnum" style={{ fontSize: '0.72rem', color: 'var(--text-muted)' }}>{sub}</span>}
    </div>
  </div>
);

const SOURCE_BADGES: Record<string, { label: string; bg: string; fg: string }> = {
  CASH: { label: 'Counter · Cash', bg: 'rgba(22,163,74,0.1)', fg: 'var(--accent-primary)' },
  UPI: { label: 'UPI', bg: 'rgba(37,99,235,0.1)', fg: 'var(--blue-primary)' },
  CARD: { label: 'Card', bg: 'rgba(37,99,235,0.1)', fg: 'var(--blue-primary)' },
  CREDIT: { label: 'Khata', bg: 'rgba(217,119,6,0.12)', fg: 'var(--khata)' },
};

const sourceOf = (s: Sale): keyof typeof SOURCE_BADGES => {
  const m = (s.payment_method ?? '').toUpperCase();
  return m === 'UPI' || m === 'CARD' || m === 'CREDIT' ? m : 'CASH';
};

const tooltipStyle: React.CSSProperties = {
  backgroundColor: 'var(--bg-surface)',
  border: '1px solid var(--border-medium)',
  borderRadius: 10,
  fontSize: '0.8rem',
};

const compactMoney = (v: number): string =>
  Math.abs(v) >= 100000 ? `₹${(v / 100000).toFixed(1)}L`
  : Math.abs(v) >= 1000 ? `₹${(v / 1000).toFixed(1)}k`
  : `₹${v}`;

export const DashboardPage: React.FC = () => {
  const { data: salesData, isLoading: salesLoading } = useApi<DailySalesRow[]>('/reports/sales?limit=14');
  const { data: profitData, isLoading: profitLoading } = useApi<ProfitReportRow[]>('/reports/profit?limit=6');
  const { data: inventoryRows } = useApi<InventoryReportRow[]>('/reports/inventory');
  const { data: recentSales } = useApi<Sale[]>('/sales?limit=15');

  const [tab, setTab] = useState<'ALL' | 'CASH' | 'UPI'>('ALL');

  // KPI computations — capture "today" once per mount (keeps render pure)
  const { todayStr, ydayStr } = useMemo(() => {
    const now = new Date();
    return {
      todayStr: now.toISOString().slice(0, 10),
      ydayStr: new Date(now.getTime() - 86400000).toISOString().slice(0, 10),
    };
  }, []);
  const todayRow = salesData?.find((d) => String(d.sale_date).startsWith(todayStr));
  const ydayRow = salesData?.find((d) => String(d.sale_date).startsWith(ydayStr));
  const todaySales = todayRow?.total_revenue ?? 0;

  let salesTrend: { value: number; label: string } | undefined;
  if (todayRow && ydayRow && ydayRow.total_revenue > 0) {
    const pct = ((todaySales - ydayRow.total_revenue) / ydayRow.total_revenue) * 100;
    salesTrend = { value: pct, label: `${pct >= 0 ? '+' : ''}${pct.toFixed(1)}% vs yesterday` };
  }

  const lowStock = (inventoryRows ?? [])
    .filter((r) => r.stock_status !== 'IN_STOCK')
    .sort((a, b) => a.stock_quantity - b.stock_quantity);

  const monthNet = profitData?.[profitData.length - 1]?.net_profit ?? profitData?.[0]?.net_profit ?? 0;

  // Live orders queue
  const queue = useMemo(() => {
    const rows = recentSales ?? [];
    return tab === 'ALL' ? rows : rows.filter((s) => sourceOf(s) === tab);
  }, [recentSales, tab]);

  // Chart data
  const chartSalesData = useMemo(
    () =>
      (salesData ?? [])
        .slice()
        .reverse()
        .map((d) => ({
          name: new Date(d.sale_date).toLocaleDateString(undefined, { day: 'numeric', month: 'short' }),
          revenue: d.total_revenue,
        })),
    [salesData],
  );

  const chartProfitData = useMemo(
    () =>
      (profitData ?? [])
        .slice()
        .reverse()
        .map((d) => {
          // Backend sends "YYYY-MM" — render as "Aug '26"
          const [y, m] = d.period.split('-').map(Number);
          const dt = new Date(y, (m ?? 1) - 1, 1);
          return {
            name: dt.toLocaleDateString(undefined, { month: 'short' }) + ` '${String(y).slice(2)}`,
            full: dt.toLocaleDateString(undefined, { month: 'long', year: 'numeric' }),
            profit: d.net_profit,
          };
        }),
    [profitData],
  );

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
      {/* KPI ribbon */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(230px, 1fr))', gap: 14 }}>
        <KpiCard
          title="TODAY'S SALES"
          value={formatMoney(todaySales)}
          icon={DollarSign}
          trend={salesTrend}
          sub={todayRow ? `${todayRow.total_bills} orders` : 'No bills yet today'}
        />
        <KpiCard
          title="AVG BILL VALUE"
          value={formatMoney(todayRow?.avg_bill_value ?? 0)}
          icon={ShoppingBag}
          sub="today"
        />
        <KpiCard
          title="LOW STOCK ALERT"
          value={`${lowStock.length} items`}
          icon={AlertTriangle}
          tone="warning"
          sub={`${lowStock.filter((r) => r.stock_quantity <= 0).length} out of stock`}
        />
        <KpiCard
          title="NET PROFIT (LATEST MONTH)"
          value={formatMoney(monthNet)}
          icon={TrendingUp}
        />
      </div>

      {/* Live Orders Queue — full width */}
      <div style={{
        backgroundColor: 'var(--bg-surface)',
        border: '1px solid var(--border-light)',
        borderRadius: 12,
        boxShadow: 'var(--shadow-sm)',
        overflow: 'hidden',
      }}>
        <div style={{
          display: 'flex', alignItems: 'center', justifyContent: 'space-between',
          padding: '12px 16px', borderBottom: '1px solid var(--border-light)',
        }}>
          <h3 style={{ fontWeight: 700, fontSize: '0.95rem', margin: 0 }}>Live Orders Queue</h3>
          <Link to="/sales" style={{ fontSize: '0.78rem', color: 'var(--accent-primary)', textDecoration: 'none', fontWeight: 600 }}>
            View all →
          </Link>
        </div>

        <div style={{ display: 'flex', gap: 4, padding: '10px 12px 0' }}>
          {(['ALL', 'CASH', 'UPI'] as const).map((t) => (
            <button
              key={t}
              onClick={() => setTab(t)}
              style={{
                border: 'none', cursor: 'pointer', fontFamily: 'inherit',
                fontSize: '0.76rem', fontWeight: t === tab ? 700 : 500,
                padding: '5px 12px', borderRadius: 999,
                background: t === tab ? 'var(--accent-glow)' : 'transparent',
                color: t === tab ? 'var(--accent-primary)' : 'var(--text-secondary)',
              }}
            >
              {t === 'ALL' ? 'All Bills' : SOURCE_BADGES[t].label.replace('Counter · ', '')}
            </button>
          ))}
        </div>

        <div style={{ overflowX: 'auto' }}>
          <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: '0.83rem' }}>
            <thead>
              <tr style={{ color: 'var(--text-muted)', textAlign: 'left' }}>
                {['Order ID', 'Customer', 'Time', 'Amount', 'Source', ''].map((h, i) => (
                  <th key={i} style={{ padding: '8px 10px', fontWeight: 600, fontSize: '0.68rem', textTransform: 'uppercase', letterSpacing: '0.05em' }}>
                    {h}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {queue.length === 0 && (
                <tr>
                  <td colSpan={6} style={{ padding: 22, textAlign: 'center', color: 'var(--text-muted)' }}>
                    No bills in this view yet.
                  </td>
                </tr>
              )}
              {queue.map((s) => {
                const src = SOURCE_BADGES[sourceOf(s)];
                return (
                  <tr key={s.id} style={{ borderTop: '1px solid var(--border-light)' }}>
                    <td style={{ padding: '9px 10px' }}>
                      <span style={{ fontFamily: 'monospace', fontSize: '0.78rem', fontWeight: 600, color: 'var(--text-primary)' }}>
                        #{s.bill_no.replace(/^SML-/, 'SM-')}
                      </span>
                    </td>
                    <td style={{ padding: '9px 10px', color: 'var(--text-secondary)' }}>
                      {s.customer_name ?? 'Walk-in'}
                    </td>
                    <td className="tnum" style={{ padding: '9px 10px', color: 'var(--text-muted)', whiteSpace: 'nowrap' }}>
                      {new Date(s.created_at).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' })}
                    </td>
                    <td className="tnum" style={{ padding: '9px 10px', fontWeight: 700, color: 'var(--text-primary)' }}>
                      {formatMoney(s.grand_total)}
                    </td>
                    <td style={{ padding: '9px 10px' }}>
                      <span style={{
                        fontSize: '0.68rem', fontWeight: 700,
                        background: src.bg, color: src.fg,
                        padding: '3px 9px', borderRadius: 999, whiteSpace: 'nowrap',
                      }}>
                        {src.label}
                      </span>
                    </td>
                    <td style={{ padding: '9px 10px', textAlign: 'right' }}>
                      <Link to="/sales" style={{ textDecoration: 'none' }}>
                        <button
                          className="btn btn-secondary"
                          style={{ padding: '4px 10px', fontSize: '0.72rem', display: 'inline-flex', alignItems: 'center', gap: 4 }}
                        >
                          <Eye size={12} />
                          View
                        </button>
                      </Link>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      {/* Charts */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(400px, 1fr))', gap: 16 }}>
        <Panel title="Revenue Trend (Last Sales Days)">
          {salesLoading ? (
            <Loading />
          ) : (
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={chartSalesData}>
                <defs>
                  <linearGradient id="colorRevenue" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="var(--accent-primary)" stopOpacity={0.3} />
                    <stop offset="95%" stopColor="var(--accent-primary)" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke="var(--border-medium)" vertical={false} />
                <XAxis dataKey="name" stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} />
                <YAxis stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} tickFormatter={compactMoney} />
                <Tooltip formatter={(v) => formatMoney(Number(v))} contentStyle={tooltipStyle} itemStyle={{ color: 'var(--accent-primary)' }} />
                <Area type="monotone" dataKey="revenue" name="Revenue" stroke="var(--accent-primary)" strokeWidth={2} fillOpacity={1} fill="url(#colorRevenue)" />
              </AreaChart>
            </ResponsiveContainer>
          )}
        </Panel>

        <Panel title="Monthly Net Profit">
          {profitLoading ? (
            <Loading />
          ) : (
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={chartProfitData}>
                <CartesianGrid strokeDasharray="3 3" stroke="var(--border-medium)" vertical={false} />
                <XAxis dataKey="name" stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} />
                <YAxis stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} tickFormatter={compactMoney} />
                <Tooltip
                  formatter={(v) => formatMoney(Number(v))}
                  labelFormatter={(label, payload) =>
                    (payload?.[0]?.payload as { full?: string } | undefined)?.full ?? String(label)
                  }
                  contentStyle={tooltipStyle}
                  cursor={{ fill: 'var(--bg-base)' }}
                />
                <Bar dataKey="profit" name="Net Profit" fill="var(--accent-secondary)" radius={[4, 4, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          )}
        </Panel>
      </div>
    </div>
  );
};

const Panel: React.FC<{ title: string; children: React.ReactNode }> = ({ title, children }) => (
  <div style={{
    backgroundColor: 'var(--bg-surface)',
    border: '1px solid var(--border-light)',
    borderRadius: 12,
    boxShadow: 'var(--shadow-sm)',
    padding: 16,
  }}>
    <h3 style={{ fontWeight: 700, fontSize: '0.95rem', marginTop: 0, marginBottom: 12 }}>{title}</h3>
    <div style={{ height: 280 }}>{children}</div>
  </div>
);

const Loading: React.FC = () => (
  <div style={{ height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--text-muted)', fontSize: '0.85rem' }}>
    Loading chart…
  </div>
);
