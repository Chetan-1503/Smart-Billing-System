import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { Payment, Sale, SaleResponse } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader, formatDateTime, formatMoney } from '../components/ui';
import { Download } from 'lucide-react';
import { downloadCsv } from '../utils/csv';

const SaleStatus: React.FC<{ sale: Sale }> = ({ sale }) => {
  if (sale.payment_status === 'REFUNDED') return <Badge label="CANCELLED" />;
  if (sale.return_status === 'FULL') return <Badge label="RETURNED" />;
  if (sale.return_status === 'PARTIAL') return <Badge label="PART_RETURNED" />;
  if (sale.payment_status === 'CREDIT') return <Badge label="ON_CREDIT" />;
  if (sale.payment_status === 'PARTIAL') return <Badge label="PART_PAID" />;
  return <Badge label="PAID" />;
};

export const SalesPage: React.FC = () => {
  const { data: sales, isLoading, error } = useApi<Sale[]>('/sales');
  const [banner, setBanner] = useState('');
  const [detail, setDetail] = useState<SaleResponse | null>(null);
  const [payments, setPayments] = useState<Payment[]>([]);
  const [loadingDetail, setLoadingDetail] = useState(false);

  const openDetail = async (sale: Sale) => {
    setLoadingDetail(true);
    setBanner('');
    try {
      const res = await apiClient.get<SaleResponse>(`/sales/${sale.id}`);
      setDetail(res.data);
      try {
        const payRes = await apiClient.get<Payment[]>(`/payments/sale/${sale.id}`);
        setPayments(payRes.data ?? []);
      } catch {
        setPayments([]);
      }
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to load sale');
    } finally {
      setLoadingDetail(false);
    }
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Sales"
        subtitle={`Latest ${sales?.length ?? 0} bills. Click one to see its items and payments.`}
        actions={
          <button
            className="btn btn-secondary"
            onClick={() => downloadCsv('s-mart-sales', sales ?? [], [
              { header: 'Bill No', value: (s) => s.bill_no },
              { header: 'Date', value: (s) => s.created_at },
              { header: 'Customer', value: (s) => s.customer_name ?? '' },
              { header: 'Subtotal', value: (s) => s.subtotal },
              { header: 'Discount', value: (s) => s.discount_amount },
              { header: 'Tax', value: (s) => s.tax_amount },
              { header: 'Grand Total', value: (s) => s.grand_total },
              { header: 'Payment Status', value: (s) => s.payment_status },
              { header: 'Return Status', value: (s) => s.return_status },
            ])}
          >
            <Download size={15} style={{ marginRight: 6 }} />
            Export CSV
          </button>
        }
      />

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading || loadingDetail ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading sales…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Bill No</th>
                  <th>Customer</th>
                  <th>Subtotal</th>
                  <th>GST included</th>
                  <th>Discount</th>
                  <th>Grand Total</th>
                  <th>Status</th>
                  <th>Date</th>
                </tr>
              </thead>
              <tbody>
                {(sales ?? []).map((s) => (
                  <tr key={s.id} className="clickable" onClick={() => openDetail(s)}>
                    <td style={{ fontFamily: 'monospace', fontWeight: 600 }}>{s.bill_no}</td>
                    <td>{s.customer_name ?? 'Walk-in'}</td>
                    <td>{formatMoney(s.subtotal)}</td>
                    <td>{formatMoney(s.tax_amount)}</td>
                    <td>{formatMoney(s.discount_amount)}</td>
                    <td style={{ fontWeight: 600 }}>{formatMoney(s.grand_total)}</td>
                    <td><SaleStatus sale={s} /></td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(s.created_at)}</td>
                  </tr>
                ))}
                {!isLoading && (sales ?? []).length === 0 && (
                  <tr>
                    <td colSpan={8} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>
                      No sales recorded yet
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {detail && (
        <Modal title={`Bill ${detail.sale.bill_no}`} onClose={() => setDetail(null)} width={680}>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 'var(--space-2)', marginBottom: 'var(--space-4)' }}>
            <div><span style={{ color: 'var(--text-secondary)' }}>Customer:</span> {detail.sale.customer_name ?? 'Walk-in'}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Date:</span> {formatDateTime(detail.sale.created_at)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Subtotal:</span> {formatMoney(detail.sale.subtotal)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>GST included:</span> {formatMoney(detail.sale.tax_amount)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Discount:</span> {formatMoney(detail.sale.discount_amount)}</div>
            <div><span style={{ color: 'var(--text-secondary)' }}>Grand Total:</span> <strong>{formatMoney(detail.sale.grand_total)}</strong></div>
          </div>

          <h3 style={{ fontSize: '0.9rem', fontWeight: 600, marginBottom: 'var(--space-2)' }}>Items</h3>
          <table className="data-table" style={{ marginBottom: 'var(--space-4)' }}>
            <thead>
              <tr>
                <th>SKU</th>
                <th>Product</th>
                <th>Qty</th>
                <th>Unit Price</th>
                <th>GST %</th>
                <th>Line Total</th>
              </tr>
            </thead>
            <tbody>
              {detail.items.map((it) => (
                <tr key={it.id}>
                  <td style={{ fontFamily: 'monospace' }}>{it.sku}</td>
                  <td>{it.product_name}</td>
                  <td>{it.quantity}</td>
                  <td>{formatMoney(it.unit_price)}</td>
                  <td>{it.gst_rate}%</td>
                  <td>{formatMoney(it.line_total)}</td>
                </tr>
              ))}
            </tbody>
          </table>

          <h3 style={{ fontSize: '0.9rem', fontWeight: 600, marginBottom: 'var(--space-2)' }}>Payments</h3>
          {payments.length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>No payment records found.</p>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Method</th>
                  <th>Amount</th>
                  <th>Status</th>
                  <th>Paid At</th>
                </tr>
              </thead>
              <tbody>
                {payments.map((pay) => (
                  <tr key={pay.id}>
                    <td><Badge label={pay.payment_method} /></td>
                    <td style={{ fontWeight: 600 }}>{formatMoney(pay.amount)}</td>
                    <td><Badge label={pay.status} /></td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(pay.created_at)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Modal>
      )}
    </div>
  );
};
