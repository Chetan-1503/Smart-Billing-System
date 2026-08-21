import React from 'react';
import { useApi } from '../hooks/useApi';
import type { DailySalesRow, ProfitReportRow } from '../api/types';
import { 
  LineChart, Line, AreaChart, Area, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer, BarChart, Bar 
} from 'recharts';
import { DollarSign, ShoppingBag, CreditCard, TrendingUp } from 'lucide-react';

const KpiCard: React.FC<{ title: string, value: string, icon: React.ElementType, trend?: string }> = ({ title, value, icon: Icon, trend }) => (
  <div className="glass-panel" style={{ padding: 'var(--space-5)', display: 'flex', flexDirection: 'column', gap: 'var(--space-3)' }}>
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
      <h3 style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', fontWeight: 500 }}>{title}</h3>
      <div style={{ padding: 'var(--space-2)', background: 'var(--bg-surface-hover)', borderRadius: 'var(--radius-md)' }}>
        <Icon size={20} color="var(--accent-primary)" />
      </div>
    </div>
    <div style={{ fontSize: '1.75rem', fontWeight: 700, color: 'var(--text-primary)' }}>{value}</div>
    {trend && (
      <div style={{ fontSize: '0.75rem', color: 'var(--status-success)', display: 'flex', alignItems: 'center', gap: '4px' }}>
        <TrendingUp size={14} />
        {trend}
      </div>
    )}
  </div>
);

export const DashboardPage: React.FC = () => {
  const { data: salesData, isLoading: salesLoading } = useApi<DailySalesRow[]>('/reports/sales?limit=7');
  const { data: profitData, isLoading: profitLoading } = useApi<ProfitReportRow[]>('/reports/profit?limit=6');

  // Reverse data for charts to show oldest to newest
  const chartSalesData = salesData ? [...salesData].reverse().map(d => ({
    name: new Date(d.sale_date).toLocaleDateString(undefined, { weekday: 'short' }),
    revenue: d.total_revenue,
    bills: d.total_bills
  })) : [];

  const chartProfitData = profitData ? [...profitData].reverse().map(d => ({
    name: d.period,
    profit: d.gross_profit,
    revenue: d.net_revenue
  })) : [];

  // Calculate totals from the most recent day
  const todaySales = salesData?.[0]?.total_revenue || 0;
  const todayBills = salesData?.[0]?.total_bills || 0;
  const avgBill = salesData?.[0]?.avg_bill_value || 0;
  const todayProfit = profitData?.[0]?.gross_profit || 0;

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
          value={`$${todaySales.toFixed(2)}`} 
          icon={DollarSign} 
          trend="+12.5% from yesterday"
        />
        <KpiCard 
          title="Total Bills" 
          value={todayBills.toString()} 
          icon={ShoppingBag} 
        />
        <KpiCard 
          title="Average Bill Value" 
          value={`$${avgBill.toFixed(2)}`} 
          icon={CreditCard} 
        />
        <KpiCard 
          title="Monthly Profit" 
          value={`$${todayProfit.toFixed(2)}`} 
          icon={TrendingUp} 
        />
      </div>

      {/* Charts */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(400px, 1fr))', gap: 'var(--space-5)' }}>
        
        <div className="glass-panel" style={{ padding: 'var(--space-5)' }}>
          <h3 style={{ marginBottom: 'var(--space-5)', fontWeight: 600 }}>Revenue Trend (Last 7 Days)</h3>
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
                  <YAxis stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} tickFormatter={(val) => `$${val}`} />
                  <Tooltip 
                    contentStyle={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-medium)', borderRadius: 'var(--radius-md)' }}
                    itemStyle={{ color: 'var(--accent-primary)' }}
                  />
                  <Area type="monotone" dataKey="revenue" stroke="var(--accent-primary)" strokeWidth={2} fillOpacity={1} fill="url(#colorRevenue)" />
                </AreaChart>
              </ResponsiveContainer>
            )}
          </div>
        </div>

        <div className="glass-panel" style={{ padding: 'var(--space-5)' }}>
          <h3 style={{ marginBottom: 'var(--space-5)', fontWeight: 600 }}>Profit Overview (Last 6 Months)</h3>
          <div style={{ height: '300px' }}>
            {profitLoading ? <div style={{height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center'}}>Loading chart...</div> : (
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={chartProfitData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="var(--border-medium)" vertical={false} />
                  <XAxis dataKey="name" stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} />
                  <YAxis stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} tickFormatter={(val) => `$${val}`} />
                  <Tooltip 
                    contentStyle={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-medium)', borderRadius: 'var(--radius-md)' }}
                    cursor={{ fill: 'var(--bg-surface-hover)' }}
                  />
                  <Bar dataKey="profit" fill="var(--accent-secondary)" radius={[4, 4, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            )}
          </div>
        </div>

      </div>
    </div>
  );
};
