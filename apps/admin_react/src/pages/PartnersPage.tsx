import React, { useState } from 'react';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import { useAuth } from '../context/AuthContext';
import type { CustomerTransaction, SupplierPayment } from '../api/types';
import { Badge, ErrorBanner, Modal, PageHeader, formatDateTime, formatMoney } from '../components/ui';
import { PenLine, Plus, Wallet } from 'lucide-react';

type Tab = 'suppliers' | 'customers';

interface SupplierRow {
  id: string;
  name: string;
  code: string;
  contact_person: string | null;
  phone: string | null;
  email: string | null;
  gstin: string | null;
  outstanding_amount: number;
  is_active: boolean;
}

interface CustomerRow {
  id: string;
  name: string;
  code: string | null;
  phone: string | null;
  loyalty_points: number;
  total_purchases: number;
  balance: number;
  credit_limit: number | null;
  is_active: boolean;
}

export const PartnersPage: React.FC = () => {
  const [tab, setTab] = useState<Tab>('suppliers');

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader title="Partners" subtitle="Suppliers and customers" />

      <div style={{ display: 'flex', gap: 'var(--space-2)' }}>
        {(['suppliers', 'customers'] as Tab[]).map((t) => (
          <button
            key={t}
            className={tab === t ? 'btn btn-primary' : 'btn btn-secondary'}
            onClick={() => setTab(t)}
          >
            {t === 'suppliers' ? 'Suppliers' : 'Customers'}
          </button>
        ))}
      </div>

      {tab === 'suppliers' ? <SuppliersTab /> : <CustomersTab />}
    </div>
  );
};

const SuppliersTab: React.FC = () => {
  const { data: suppliers, isLoading, error, refetch } = useApi<SupplierRow[]>('/suppliers');
  const { user } = useAuth();
  const [banner, setBanner] = useState('');
  const [payTarget, setPayTarget] = useState<SupplierRow | null>(null);
  const [historyTarget, setHistoryTarget] = useState<SupplierRow | null>(null);
  const [history, setHistory] = useState<SupplierPayment[] | null>(null);
  const [showCreate, setShowCreate] = useState(false);

  const [payAmount, setPayAmount] = useState('');
  const [payMethod, setPayMethod] = useState('CASH');
  const [payReference, setPayReference] = useState('');
  const [saving, setSaving] = useState(false);

  const [form, setForm] = useState({ name: '', contact_person: '', phone: '', email: '', gstin: '' });

  const openPay = (s: SupplierRow) => {
    setPayAmount(s.outstanding_amount > 0 ? String(s.outstanding_amount) : '');
    setPayMethod('CASH');
    setPayReference('');
    setPayTarget(s);
  };

  const submitPayment = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!payTarget) return;
    const amount = Number(payAmount);
    if (!Number.isFinite(amount) || amount <= 0) {
      setBanner('Payment amount must be greater than zero');
      return;
    }
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post(`/suppliers/${payTarget.id}/payments`, {
        amount,
        payment_method: payMethod,
        reference: payReference.trim() || undefined,
        recorded_by: user?.user_id || undefined,
      });
      setPayTarget(null);
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to record payment');
    } finally {
      setSaving(false);
    }
  };

  const openHistory = async (s: SupplierRow) => {
    setHistoryTarget(s);
    setHistory(null);
    try {
      const res = await apiClient.get<SupplierPayment[]>(`/suppliers/${s.id}/payments`);
      setHistory(res.data ?? []);
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to load payment history');
    }
  };

  const submitCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post('/suppliers', {
        name: form.name.trim(),
        contact_person: form.contact_person.trim() || undefined,
        phone: form.phone.trim() || undefined,
        email: form.email.trim() || undefined,
        gstin: form.gstin.trim() || undefined,
      });
      setShowCreate(false);
      setForm({ name: '', contact_person: '', phone: '', email: '', gstin: '' });
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to create supplier');
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
        <button className="btn btn-primary" onClick={() => setShowCreate(true)}>
          <Plus size={16} /> New Supplier
        </button>
      </div>

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading suppliers…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Code</th>
                  <th>Name</th>
                  <th>Contact</th>
                  <th>Phone</th>
                  <th>GSTIN</th>
                  <th>Outstanding</th>
                  <th>Status</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(suppliers ?? []).map((s) => (
                  <tr key={s.id}>
                    <td style={{ fontFamily: 'monospace' }}>{s.code}</td>
                    <td style={{ fontWeight: 600 }}>{s.name}</td>
                    <td>{s.contact_person ?? '—'}</td>
                    <td>{s.phone ?? '—'}</td>
                    <td>{s.gstin ?? '—'}</td>
                    <td style={{ color: s.outstanding_amount > 0 ? 'var(--status-warning)' : 'var(--status-success)', fontWeight: 600 }}>
                      {formatMoney(s.outstanding_amount)}
                    </td>
                    <td><Badge label={s.is_active ? 'ACTIVE' : 'INACTIVE'} /></td>
                    <td>
                      <div style={{ display: 'flex', gap: 'var(--space-1)' }}>
                        <button className="btn btn-primary" style={{ padding: '4px 10px' }} onClick={() => openPay(s)} title="Record payment">
                          <Wallet size={14} />
                        </button>
                        <button className="btn btn-secondary" style={{ padding: '4px 10px' }} onClick={() => openHistory(s)}>
                          History
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
                {!isLoading && (suppliers ?? []).length === 0 && (
                  <tr><td colSpan={8} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>No suppliers yet</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {payTarget && (
        <Modal title={`Record Payment — ${payTarget.name}`} onClose={() => setPayTarget(null)}>
          <p style={{ color: 'var(--text-secondary)', marginBottom: 'var(--space-4)' }}>
            Outstanding balance: <strong style={{ color: 'var(--text-primary)' }}>{formatMoney(payTarget.outstanding_amount)}</strong>
          </p>
          <form onSubmit={submitPayment}>
            <div className="input-group">
              <label className="input-label">Amount (₹) *</label>
              <input className="input-field" type="number" min="0.01" step="0.01" value={payAmount}
                onChange={(e) => setPayAmount(e.target.value)} required />
            </div>
            <div className="input-group">
              <label className="input-label">Payment Method</label>
              <select className="input-field" value={payMethod} onChange={(e) => setPayMethod(e.target.value)}>
                {['CASH', 'UPI', 'CARD', 'BANK_TRANSFER', 'CHEQUE'].map((m) => <option key={m} value={m}>{m.replace('_', ' ')}</option>)}
              </select>
            </div>
            <div className="input-group">
              <label className="input-label">Reference</label>
              <input className="input-field" value={payReference} onChange={(e) => setPayReference(e.target.value)}
                placeholder="Cheque no., UTR, note…" />
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Recording…' : 'Record Payment'}
            </button>
          </form>
        </Modal>
      )}

      {historyTarget && (
        <Modal title={`Payments — ${historyTarget.name}`} onClose={() => setHistoryTarget(null)} width={640}>
          {history === null ? (
            <p style={{ color: 'var(--text-muted)' }}>Loading…</p>
          ) : history.length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>No payments recorded for this supplier yet.</p>
          ) : (
            <table className="data-table">
              <thead>
                <tr><th>Payment No</th><th>Amount</th><th>Method</th><th>Reference</th><th>Paid At</th></tr>
              </thead>
              <tbody>
                {history.map((p) => (
                  <tr key={p.id}>
                    <td style={{ fontFamily: 'monospace' }}>{p.payment_no}</td>
                    <td style={{ fontWeight: 600 }}>{formatMoney(p.amount)}</td>
                    <td><Badge label={p.payment_method} /></td>
                    <td>{p.reference ?? '—'}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(p.paid_at)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Modal>
      )}

      {showCreate && (
        <Modal title="New Supplier" onClose={() => setShowCreate(false)}>
          <form onSubmit={submitCreate}>
            <div className="input-group">
              <label className="input-label">Name *</label>
              <input className="input-field" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', columnGap: 'var(--space-4)' }}>
              <div className="input-group">
                <label className="input-label">Contact Person</label>
                <input className="input-field" value={form.contact_person} onChange={(e) => setForm({ ...form, contact_person: e.target.value })} />
              </div>
              <div className="input-group">
                <label className="input-label">Phone</label>
                <input className="input-field" value={form.phone} onChange={(e) => setForm({ ...form, phone: e.target.value })} />
              </div>
              <div className="input-group">
                <label className="input-label">Email</label>
                <input className="input-field" type="email" value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} />
              </div>
              <div className="input-group">
                <label className="input-label">GSTIN</label>
                <input className="input-field" value={form.gstin} onChange={(e) => setForm({ ...form, gstin: e.target.value })} />
              </div>
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Creating…' : 'Create Supplier'}
            </button>
          </form>
        </Modal>
      )}
    </>
  );
};

const CustomersTab: React.FC = () => {
  const { data: customers, isLoading, error, refetch } = useApi<CustomerRow[]>('/customers');
  const [banner, setBanner] = useState('');
  const [txnTarget, setTxnTarget] = useState<CustomerRow | null>(null);
  const [transactions, setTransactions] = useState<CustomerTransaction[] | null>(null);
  const [showCreate, setShowCreate] = useState(false);
  const [saving, setSaving] = useState(false);
  const [form, setForm] = useState({ name: '', phone: '', email: '' });

  const [payTarget, setPayTarget] = useState<CustomerRow | null>(null);
  const [payAmount, setPayAmount] = useState('');
  const [payMethod, setPayMethod] = useState('CASH');
  const [adjustTarget, setAdjustTarget] = useState<CustomerRow | null>(null);
  const [adjustAmount, setAdjustAmount] = useState('');
  const [adjustNote, setAdjustNote] = useState('');

  const openPay = (c: CustomerRow) => {
    setPayAmount(c.balance > 0 ? String(c.balance) : '');
    setPayTarget(c);
  };

  const submitPayment = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!payTarget) return;
    const amount = Number(payAmount);
    if (!Number.isFinite(amount) || amount <= 0) {
      setBanner('Payment amount must be greater than zero');
      return;
    }
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post(`/customers/${payTarget.id}/payments`, {
        amount,
        payment_method: payMethod,
        notes: 'Received at the office',
      });
      setPayTarget(null);
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to record payment');
    } finally {
      setSaving(false);
    }
  };

  const submitAdjustment = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!adjustTarget) return;
    const amount = Number(adjustAmount);
    if (!Number.isFinite(amount) || amount === 0) {
      setBanner('Adjustment amount must be non-zero (positive adds a charge, negative gives credit)');
      return;
    }
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post(`/customers/${adjustTarget.id}/adjustments`, {
        amount,
        notes: adjustNote.trim() || 'Manual adjustment via admin',
      });
      setAdjustTarget(null);
      setAdjustAmount('');
      setAdjustNote('');
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to record adjustment');
    } finally {
      setSaving(false);
    }
  };

  const openTransactions = async (c: CustomerRow) => {
    setTxnTarget(c);
    setTransactions(null);
    try {
      const res = await apiClient.get<CustomerTransaction[]>(`/customers/${c.id}/transactions`);
      setTransactions(res.data ?? []);
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to load transactions');
    }
  };

  const submitCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setBanner('');
    try {
      await apiClient.post('/customers', {
        name: form.name.trim(),
        phone: form.phone.trim() || undefined,
        email: form.email.trim() || undefined,
      });
      setShowCreate(false);
      setForm({ name: '', phone: '', email: '' });
      await refetch();
    } catch (err) {
      setBanner(err instanceof Error ? err.message : 'Failed to create customer');
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
        <button className="btn btn-primary" onClick={() => setShowCreate(true)}>
          <Plus size={16} /> New Customer
        </button>
      </div>

      {banner && <ErrorBanner message={banner} onDismiss={() => setBanner('')} />}
      {error && <ErrorBanner message={error.message} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading customers…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Code</th>
                  <th>Name</th>
                  <th>Phone</th>
                  <th>Balance Due</th>
                  <th>Credit Limit</th>
                  <th>Loyalty Points</th>
                  <th>Total Purchases</th>
                  <th>Status</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {(customers ?? []).map((c) => (
                  <tr key={c.id}>
                    <td style={{ fontFamily: 'monospace' }}>{c.code ?? '—'}</td>
                    <td style={{ fontWeight: 600 }}>{c.name}</td>
                    <td>{c.phone ?? '—'}</td>
                    <td style={{ color: c.balance > 0 ? 'var(--status-warning)' : 'var(--status-success)', fontWeight: 600 }}>
                      {formatMoney(c.balance)}
                    </td>
                    <td>{c.credit_limit == null ? '—' : formatMoney(c.credit_limit)}</td>
                    <td>{c.loyalty_points}</td>
                    <td>{formatMoney(c.total_purchases)}</td>
                    <td><Badge label={c.is_active ? 'ACTIVE' : 'INACTIVE'} /></td>
                    <td>
                      <div style={{ display: 'flex', gap: 'var(--space-1)' }}>
                        <button className="btn btn-primary" style={{ padding: '4px 10px' }} onClick={() => openPay(c)} title="Collect payment">
                          <Wallet size={14} />
                        </button>
                        <button className="btn btn-secondary" style={{ padding: '4px 10px' }}
                          onClick={() => { setAdjustTarget(c); setAdjustAmount(''); setAdjustNote(''); }} title="Adjust balance">
                          <PenLine size={14} />
                        </button>
                        <button className="btn btn-secondary" style={{ padding: '4px 10px' }} onClick={() => openTransactions(c)}>Ledger</button>
                      </div>
                    </td>
                  </tr>
                ))}
                {!isLoading && (customers ?? []).length === 0 && (
                  <tr><td colSpan={9} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-6)' }}>No customers yet</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {payTarget && (
        <Modal title={`Collect Payment — ${payTarget.name}`} onClose={() => setPayTarget(null)}>
          <p style={{ color: 'var(--text-secondary)', marginBottom: 'var(--space-4)' }}>
            Balance due: <strong style={{ color: 'var(--text-primary)' }}>{formatMoney(payTarget.balance)}</strong>
          </p>
          <form onSubmit={submitPayment}>
            <div className="input-group">
              <label className="input-label">Amount Received (₹) *</label>
              <input className="input-field" type="number" min="0.01" step="0.01" value={payAmount}
                onChange={(e) => setPayAmount(e.target.value)} required />
            </div>
            <div className="input-group">
              <label className="input-label">Payment Method</label>
              <select className="input-field" value={payMethod} onChange={(e) => setPayMethod(e.target.value)}>
                {['CASH', 'UPI', 'CARD', 'BANK_TRANSFER', 'CHEQUE'].map((m) => <option key={m} value={m}>{m.replace('_', ' ')}</option>)}
              </select>
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Recording…' : 'Record Payment'}
            </button>
          </form>
        </Modal>
      )}

      {adjustTarget && (
        <Modal title={`Adjust Balance — ${adjustTarget.name}`} onClose={() => setAdjustTarget(null)}>
          <p style={{ color: 'var(--text-secondary)', marginBottom: 'var(--space-4)' }}>
            Balance due: <strong style={{ color: 'var(--text-primary)' }}>{formatMoney(adjustTarget.balance)}</strong>
            {' '}· Positive amount <strong>increases</strong> what they owe, negative <strong>reduces</strong> it.
          </p>
          <form onSubmit={submitAdjustment}>
            <div className="input-group">
              <label className="input-label">Amount (₹, can be negative) *</label>
              <input className="input-field" type="number" step="0.01" value={adjustAmount}
                onChange={(e) => setAdjustAmount(e.target.value)} required />
            </div>
            <div className="input-group">
              <label className="input-label">Note</label>
              <input className="input-field" value={adjustNote} onChange={(e) => setAdjustNote(e.target.value)} />
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Saving…' : 'Apply Adjustment'}
            </button>
          </form>
        </Modal>
      )}

      {txnTarget && (
        <Modal title={`Ledger — ${txnTarget.name}`} onClose={() => setTxnTarget(null)} width={680}>
          {transactions === null ? (
            <p style={{ color: 'var(--text-muted)' }}>Loading…</p>
          ) : transactions.length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>No transactions recorded for this customer yet.</p>
          ) : (
            <table className="data-table">
              <thead>
                <tr><th>Type</th><th>Amount</th><th>Balance After</th><th>Notes</th><th>Date</th></tr>
              </thead>
              <tbody>
                {transactions.map((t) => (
                  <tr key={t.id}>
                    <td><Badge label={t.transaction_type} /></td>
                    <td style={{ fontWeight: 600 }}>{formatMoney(t.amount)}</td>
                    <td>{formatMoney(t.balance_after)}</td>
                    <td>{t.notes ?? '—'}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{formatDateTime(t.created_at)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Modal>
      )}

      {showCreate && (
        <Modal title="New Customer" onClose={() => setShowCreate(false)}>
          <form onSubmit={submitCreate}>
            <div className="input-group">
              <label className="input-label">Name *</label>
              <input className="input-field" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', columnGap: 'var(--space-4)' }}>
              <div className="input-group">
                <label className="input-label">Phone</label>
                <input className="input-field" value={form.phone} onChange={(e) => setForm({ ...form, phone: e.target.value })} />
              </div>
              <div className="input-group">
                <label className="input-label">Email</label>
                <input className="input-field" type="email" value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} />
              </div>
            </div>
            <button className="btn btn-primary" type="submit" disabled={saving} style={{ width: '100%' }}>
              {saving ? 'Creating…' : 'Create Customer'}
            </button>
          </form>
        </Modal>
      )}
    </>
  );
};
