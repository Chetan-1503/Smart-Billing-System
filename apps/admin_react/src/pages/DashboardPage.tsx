import React from 'react';
import { useApi } from '../hooks/useApi';
import type { DailySalesRow, ProfitReportRow } from '../api/types';
import { formatMoney } from '../components/ui';
import {
  AreaChart, Area, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer, BarChart, Bar
} from 'recharts';
import { DollarSign, ShoppingBag, CreditCard, TrendingUp, TrendingDown } from 'lucide-react';

const KpiCard: React.FC<{
  title: string,
  value: string,
  icon: React.ElementType,
  trend?: { value: number; label: string },
}> = ({ title, value, icon: Icon, trend }) => (
  <div className="glass-panel" style={{ padding: 'var(--space-5)', display: 'flex', flexDirection: 'column', gap: 'var(--space-3)' }}>
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
      <h3 style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', fontWeight: 500 }}>{title}</h3>
      <div style={{ padding: 'var(--space-2)', background: 'var(--bg-surface-hover)', borderRadius: 'var(--radius-md)' }}>
        <Icon size={20} color="var(--accent-primary)" />
      </div>
    </div>
    <div style={{ fontSize: '1.75rem', fontWeight: 700, color: 'var(--text-primary)' }}>{value}</div>
    {trend && (
      <div
        style={{
          fontSize: '0.75rem',
          color: trend.value >= 0 ? 'var(--status-success)' : 'var(--status-error)',
          display: 'flex',
          alignItems: 'center',
          gap: '4px',
        }}
      >
        {trend.value >= 0 ? <TrendingUp size={14} /> : <TrendingDown size={14} />}
        {trend.label}
      </div>
    )}
  </div>
);

const isoDate = (d: Date): string => d.toISOString().slice(0, 10);

export const DashboardPage: React.FC = () => {
  const { data: salesData, isLoading: salesLoading } = useApi<DailySalesRow[]>('/reports/sales?limit=7');
  const { data: profitData, isLoading: profitLoading } = useApi<ProfitReportRow[]>('/reports/profit?limit=6');

  // Reverse data for charts to show oldest to newest
  const chartSalesData = salesData ? [...salesData].reverse().map(d => ({
    name: new Date(d.sale_date).toLocaleDateString(undefined, { day: 'numeric', month: 'short' }),
    revenue: d.total_revenue,
    bills: d.total_bills
  })) : [];

  const chartProfitData = profitData ? [...profitData].reverse().map(d => ({
    name: d.period,
    profit: d.gross_profit,
    revenue: d.net_revenue
  })) : [];

  const todayStr = isoDate(new Date());
  const yesterdayStr = isoDate(new Date(Date.now() - 86400000));

  const todayRow = salesData?.find(d => String(d.sale_date).startsWith(todayStr));
  const yesterdayRow = salesData?.find(d => String(d.sale_date).startsWith(yesterdayStr));

  const todaySales = todayRow?.total_revenue ?? 0;
  const todayBills = todayRow?.total_bills ?? 0;
  const avgBill = todayRow?.avg_bill_value ?? 0;

  let revenueTrend: { value: number; label: string } | undefined;
  if (todayRow && yesterdayRow && yesterdayRow.total_revenue > 0) {
    const pct = ((todaySales - yesterdayRow.total_revenue) / yesterdayRow.total_revenue) * 100;
    revenueTrend = { value: pct, label: `${pct >= 0 ? '+' : ''}${pct.toFixed(1)}% vs yesterday` };
  }

  // Latest month with recorded sales
  const latestProfitMonth = profitData?.[0];
  const monthTrend: { value: number; label: string } | undefined =
    latestProfitMonth && profitData && profitData.length > 1
      ? (() => {
          const prev = profitData[1];
          if (!prev || prev.gross_profit === 0) return undefined;
          const pct = ((latestProfitMonth.gross_profit - prev.gross_profit) / prev.gross_profit) * 100;
          return { value: pct, label: `${pct >= 0 ? '+' : ''}${pct.toFixed(1)}% vs ${prev.period}` };
        })()
      : undefined;

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-6)' }}>
      <div>
        <h1 style={{ fontSize: '1.875rem', fontWeight: 700, marginBottom: 'var(--space-2)' }}>Dashboard</h1>
        <p style={{ color: 'var(--text-secondary)' }}>Welcome back to S-Mart ERP administration.</p>
      </div>

      {/* KPIs */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(240px, 1fr))', gap: 'var(--space-5)' }}>
        <KpiCard
          title="Today's Revenue"
          value={formatMoney(todaySales)}
          icon={DollarSign}
          trend={revenueTrend}
        />
        <KpiCard
          title="Today's Bills"
          value={todayBills.toString()}
          icon={ShoppingBag}
        />
        <KpiCard
          title="Average Bill Value"
          value={formatMoney(avgBill)}
          icon={CreditCard}
        />
        <KpiCard
          title={`Gross Profit (${latestProfitMonth ? latestProfitMonth.period : '—'})`}
          value={formatMoney(latestProfitMonth?.gross_profit ?? 0)}
          icon={TrendingUp}
          trend={monthTrend}
        />
      </div>

      {/* Charts */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(400px, 1fr))', gap: 'var(--space-5)' }}>

        <div className="glass-panel" style={{ padding: 'var(--space-5)' }}>
          <h3 style={{ marginBottom: 'var(--space-5)', fontWeight: 600 }}>Revenue Trend (Last 7 Sales Days)</h3>
          <div style={{ height: '300px' }}>
            {salesLoading ? <div style={{height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center'}}>Loading chart...</div> : (
              <ResponsiveContainer width="100%" height="100%">
                <AreaChart data={chartSalesData}>
                  <defs>
                    <linearGradient id="colorRevenue" x1="0" y1="0" x2="0" y2="1">
                      <stop offset="5%" stopColor="var(--accent-primary)" stopOpacity={0.3}/>
                      <stop offset="95%" stopColor="var(--accent-primary)" stopOpacity={0}/>
                    </linearGradient>
                  </defs>
                  <CartesianGrid strokeDasharray="3 3" stroke="var(--border-medium)" vertical={false} />
                  <XAxis dataKey="name" stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} />
                  <YAxis stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} tickFormatter={(val) => `₹${val}`} />
                  <Tooltip
                    formatter={(val) => formatMoney(Number(val))}
                    contentStyle={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-medium)', borderRadius: 'var(--radius-md)' }}
                    itemStyle={{ color: 'var(--accent-primary)' }}
                  />
                  <Area type="monotone" dataKey="revenue" name="Revenue" stroke="var(--accent-primary)" strokeWidth={2} fillOpacity={1} fill="url(#colorRevenue)" />
                </AreaChart>
              </ResponsiveContainer>
            )}
          </div>
        </div>

        <div className="glass-panel" style={{ padding: 'var(--space-5)' }}>
          <h3 style={{ marginBottom: 'var(--space-5)', fontWeight: 600 }}>Monthly Gross Profit (Last 6 Months)</h3>
          <div style={{ height: '300px' }}>
            {profitLoading ? <div style={{height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center'}}>Loading chart...</div> : (
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={chartProfitData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="var(--border-medium)" vertical={false} />
                  <XAxis dataKey="name" stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} />
                  <YAxis stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} tickFormatter={(val) => `₹${val}`} />
                  <Tooltip
                    formatter={(val) => formatMoney(Number(val))}
                    contentStyle={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-medium)', borderRadius: 'var(--radius-md)' }}
                    cursor={{ fill: 'var(--bg-surface-hover)' }}
                  />
                  <Bar dataKey="profit" name="Gross Profit" fill="var(--accent-secondary)" radius={[4, 4, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            )}
          </div>
        </div>

      </div>
    </div>
  );
};
