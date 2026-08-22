import React, { useEffect, useState } from 'react';
import {
  AreaChart, Area, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer,
} from 'recharts';
import { PageHeader, ErrorBanner, formatMoney } from '../components/ui';

const ANALYTICS_BASE =
  (import.meta as unknown as { env?: Record<string, string> }).env?.VITE_ANALYTICS_URL ||
  'http://127.0.0.1:8100';

const ANALYTICS_KEY =
  (import.meta as unknown as { env?: Record<string, string> }).env?.VITE_ANALYTICS_KEY;

interface TrendPoint {
  date: string;
  bills: number;
  revenue: number;
  growth_pct: number | null;
}

interface ReorderSuggestion {
  product_id: string;
  sku: string;
  name: string;
  stock: number;
  min_stock_level: number;
  expected_demand: number;
  days_of_supply: number | null;
  recommended_qty: number;
  estimated_cost: number;
  confidence: string;
  urgency: string;
}

interface SlowMover {
  product_id: string;
  sku: string;
  name: string;
  stock: number;
  sold_30d: number;
  days_of_supply: number | null;
  capital_tied_up: number;
  note: string;
}

const URGENCY_BADGE: Record<string, string> = {
  CRITICAL: 'badge-error',
  HIGH: 'badge-warning',
  ROUTINE: 'badge-info',
};

const useAnalytics = <T,>(path: string) => {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string>('');

  useEffect(() => {
    let cancelled = false;
    fetch(`${ANALYTICS_BASE}${path}`, {
      headers: ANALYTICS_KEY ? { 'X-API-Key': ANALYTICS_KEY } : {},
    })
      .then(async (res) => {
        if (!res.ok) throw new Error(`Analytics service returned ${res.status}`);
        return res.json();
      })
      .then((json) => { if (!cancelled) setData(json); })
      .catch((err) => { if (!cancelled) setError(err.message || 'Analytics service unreachable'); });
    return () => { cancelled = true; };
  }, [path]);

  return { data, error };
};

const SectionTitle: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <h3 style={{ fontSize: '0.95rem', fontWeight: 600, marginBottom: 'var(--space-3)' }}>{children}</h3>
);

export const InsightsPage: React.FC = () => {
  const trends = useAnalytics<{ window_days: number; trends: TrendPoint[] }>('/analytics/trends?days=14');
  const reorder = useAnalytics<{
    lead_time_days: number;
    suggestions: ReorderSuggestion[];
    total_estimated_cost: number;
  }>('/analytics/reorder-suggestions?lead_time_days=7');
  const slow = useAnalytics<{ slow_movers: SlowMover[] }>('/analytics/slow-movers?window_days=30');

  const chartData = (trends.data?.trends ?? []).map((t) => ({
    name: new Date(t.date).toLocaleDateString(undefined, { day: 'numeric', month: 'short' }),
    revenue: t.revenue,
    bills: t.bills,
  }));

  const banner = trends.error || reorder.error || slow.error;

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-6)' }}>
      <PageHeader title="Insights" subtitle="Demand forecasting and inventory intelligence" />

      {banner && <ErrorBanner message={banner} />}

      <div className="glass-panel" style={{ padding: 'var(--space-5)' }}>
        <SectionTitle>Daily Revenue (Last 14 Days)</SectionTitle>
        <div style={{ height: '280px' }}>
          {!trends.data ? (
            <div style={{ height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--text-muted)' }}>
              Loading…
            </div>
          ) : (
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={chartData}>
                <defs>
                  <linearGradient id="colorInsights" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="var(--accent-primary)" stopOpacity={0.3} />
                    <stop offset="95%" stopColor="var(--accent-primary)" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke="var(--border-medium)" vertical={false} />
                <XAxis dataKey="name" stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} />
                <YAxis stroke="var(--text-muted)" fontSize={12} tickLine={false} axisLine={false} tickFormatter={(v) => `₹${v}`} />
                <Tooltip
                  formatter={(val) => formatMoney(Number(val))}
                  contentStyle={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-medium)', borderRadius: 'var(--radius-md)' }}
                  itemStyle={{ color: 'var(--accent-primary)' }}
                />
                <Area type="monotone" dataKey="revenue" name="Revenue" stroke="var(--accent-primary)" strokeWidth={2} fillOpacity={1} fill="url(#colorInsights)" />
              </AreaChart>
            </ResponsiveContainer>
          )}
        </div>
      </div>

      <div className="glass-panel" style={{ padding: 'var(--space-5)' }}>
        <div className="page-header" style={{ marginBottom: 'var(--space-4)' }}>
          <SectionTitle>Reorder Suggestions</SectionTitle>
          {reorder.data && (
            <span style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>
              Total estimated order value: <strong style={{ color: 'var(--text-primary)' }}>{formatMoney(reorder.data.total_estimated_cost)}</strong>
            </span>
          )}
        </div>
        {reorder.data && reorder.data.suggestions.length === 0 ? (
          <p style={{ color: 'var(--status-success)', fontSize: '0.9rem' }}>
            ✓ All stocked products are forecast to cover the next {reorder.data.lead_time_days} days. No purchase needed.
          </p>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Priority</th>
                  <th>SKU</th>
                  <th>Product</th>
                  <th>Stock</th>
                  <th>Expected Demand</th>
                  <th>Days Cover</th>
                  <th>Order Qty</th>
                  <th>Est. Cost</th>
                  <th>Confidence</th>
                </tr>
              </thead>
              <tbody>
                {(reorder.data?.suggestions ?? []).map((s) => (
                  <tr key={s.product_id}>
                    <td><span className={`badge ${URGENCY_BADGE[s.urgency] ?? 'badge-muted'}`}>{s.urgency}</span></td>
                    <td style={{ fontFamily: 'monospace' }}>{s.sku}</td>
                    <td>{s.name}</td>
                    <td>{s.stock}</td>
                    <td>{s.expected_demand}</td>
                    <td>{s.days_of_supply ?? '∞'}</td>
                    <td style={{ fontWeight: 700 }}>{s.recommended_qty}</td>
                    <td>{formatMoney(s.estimated_cost)}</td>
                    <td><span className="badge badge-muted">{s.confidence}</span></td>
                  </tr>
                ))}
                {reorder.data && reorder.data.suggestions.length > 0 && reorder.data.suggestions.length === 0 && null}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <div className="glass-panel" style={{ padding: 'var(--space-5)' }}>
        <SectionTitle>Slow Movers — Capital Tied Up</SectionTitle>
        {(slow.data?.slow_movers ?? []).length === 0 && slow.data ? (
          <p style={{ color: 'var(--text-muted)', fontSize: '0.9rem' }}>No slow-moving stock detected.</p>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>SKU</th>
                  <th>Product</th>
                  <th>Stock</th>
                  <th>Sold (30d)</th>
                  <th>Days Cover</th>
                  <th>Capital Tied Up</th>
                  <th>Note</th>
                </tr>
              </thead>
              <tbody>
                {(slow.data?.slow_movers ?? []).map((m) => (
                  <tr key={m.product_id}>
                    <td style={{ fontFamily: 'monospace' }}>{m.sku}</td>
                    <td>{m.name}</td>
                    <td>{m.stock}</td>
                    <td>{m.sold_30d}</td>
                    <td>{m.days_of_supply ?? '∞'}</td>
                    <td style={{ fontWeight: 600, color: 'var(--status-warning)' }}>{formatMoney(m.capital_tied_up)}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{m.note}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};
