import React, { useMemo, useState } from 'react';
import { Plus, Trash2, Wallet, Download } from 'lucide-react';
import { downloadCsv } from '../utils/csv';
import { useApi } from '../hooks/useApi';
import { apiClient } from '../api/client';
import type { CategoryTotal, Expense } from '../api/types';
import { ErrorBanner, Modal, PageHeader, formatMoney } from '../components/ui';

const CATEGORIES = ['RENT', 'SALARY', 'UTILITIES', 'MAINTENANCE', 'TRANSPORT', 'MARKETING', 'OTHER'];
const PAYMENT_METHODS = ['', 'CASH', 'UPI', 'BANK_TRANSFER'];

const monthStart = (): string => {
  const d = new Date();
  return new Date(d.getFullYear(), d.getMonth(), 1).toISOString().slice(0, 10);
};

const today = (): string => new Date().toISOString().slice(0, 10);

interface FormState {
  category: string;
  description: string;
  amount: string;
  expense_date: string;
  payment_method: string;
  receipt_reference: string;
}

const emptyForm = (): FormState => ({
  category: 'RENT',
  description: '',
  amount: '',
  expense_date: today(),
  payment_method: '',
  receipt_reference: '',
});

export const ExpensesPage: React.FC = () => {
  const [from, setFrom] = useState(monthStart());
  const [to, setTo] = useState(today());
  const [category, setCategory] = useState('');
  const [showModal, setShowModal] = useState(false);
  const [form, setForm] = useState<FormState>(emptyForm());
  const [saving, setSaving] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const query = `from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}${category ? `&category=${encodeURIComponent(category)}` : ''}`;
  const { data: expenses, isLoading, error, refetch } = useApi<Expense[]>(`/expenses?${query}`);
  const { data: summary } = useApi<CategoryTotal[]>(`/expenses/summary?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`);

  const monthTotal = useMemo(() => (summary ?? []).reduce((s, c) => s + c.total, 0), [summary]);
  const topCategory = useMemo(() => (summary ?? [])[0], [summary]);
  const filteredTotal = useMemo(() => (expenses ?? []).reduce((s, e) => s + e.amount, 0), [expenses]);

  const openModal = () => {
    setForm(emptyForm());
    setActionError(null);
    setShowModal(true);
  };

  const submit = async () => {
    const amount = Number(form.amount);
    if (!form.description.trim()) {
      setActionError('Description is required');
      return;
    }
    if (!Number.isFinite(amount) || amount <= 0) {
      setActionError('Amount must be a positive number');
      return;
    }
    setSaving(true);
    setActionError(null);
    try {
      await apiClient.post('/expenses', {
        category: form.category,
        description: form.description.trim(),
        amount,
        expense_date: form.expense_date || undefined,
        payment_method: form.payment_method || undefined,
        receipt_reference: form.receipt_reference.trim() || undefined,
      });
      setShowModal(false);
      await refetch();
    } catch (e) {
      setActionError(e instanceof Error ? e.message : 'Failed to record expense');
    } finally {
      setSaving(false);
    }
  };

  const remove = async (id: string) => {
    if (!window.confirm('Delete this expense entry?')) return;
    setActionError(null);
    try {
      await apiClient.delete(`/expenses/${id}`);
      await refetch();
    } catch (e) {
      setActionError(e instanceof Error ? e.message : 'Failed to delete expense');
    }
  };

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-5)' }}>
      <PageHeader
        title="Expenses"
        subtitle="Operating costs — rent, salaries, utilities and more"
        actions={
          <div style={{ display: 'flex', gap: 'var(--space-3)' }}>
            <button
              className="btn btn-secondary"
              onClick={() => downloadCsv(`s-mart-expenses-${from}-to-${to}`, expenses ?? [], [
                { header: 'Date', value: (e) => e.expense_date },
                { header: 'Category', value: (e) => e.category },
                { header: 'Description', value: (e) => e.description },
                { header: 'Payment Method', value: (e) => e.payment_method ?? '' },
                { header: 'Receipt Ref', value: (e) => e.receipt_reference ?? '' },
                { header: 'Amount', value: (e) => e.amount },
              ])}
            >
              <Download size={15} style={{ marginRight: 6 }} />
              Export CSV
            </button>
            <button className="btn btn-primary" onClick={openModal}>
              <Plus size={16} style={{ marginRight: 6 }} />
              Add Expense
            </button>
          </div>
        }
      />

      <div className="stats-grid">
        <div className="stat-card glass-panel">
          <div className="stat-icon" style={{ background: 'var(--accent-gradient)' }}><Wallet size={22} /></div>
          <div>
            <div className="stat-label">Total ({new Date(from).toLocaleString(undefined, { month: 'long' })})</div>
            <div className="stat-value">{formatMoney(monthTotal)}</div>
          </div>
        </div>
        <div className="stat-card glass-panel">
          <div>
            <div className="stat-label">Top category</div>
            <div className="stat-value" style={{ fontSize: '1.1rem' }}>{topCategory?.category ?? '—'}</div>
          </div>
        </div>
        <div className="stat-card glass-panel">
          <div>
            <div className="stat-label">Filtered total</div>
            <div className="stat-value">{formatMoney(filteredTotal)}</div>
          </div>
        </div>
      </div>

      <div style={{ display: 'flex', gap: 'var(--space-3)', alignItems: 'flex-end', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>From</span>
          <input type="date" className="input-field" value={from} onChange={(e) => setFrom(e.target.value)} />
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>To</span>
          <input type="date" className="input-field" value={to} onChange={(e) => setTo(e.target.value)} />
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>Category</span>
          <select className="input-field" value={category} onChange={(e) => setCategory(e.target.value)}>
            <option value="">All categories</option>
            {CATEGORIES.map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
        </div>
      </div>

      {error && <ErrorBanner message={error.message} />}
      {actionError && !showModal && <ErrorBanner message={actionError} />}

      <div className="glass-panel" style={{ padding: 'var(--space-4)' }}>
        {isLoading ? (
          <div style={{ padding: 'var(--space-6)', textAlign: 'center', color: 'var(--text-muted)' }}>Loading expenses…</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Category</th>
                  <th>Description</th>
                  <th>Payment</th>
                  <th>Receipt</th>
                  <th style={{ textAlign: 'right' }}>Amount</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {(expenses ?? []).map((e) => (
                  <tr key={e.id}>
                    <td style={{ whiteSpace: 'nowrap' }}>{e.expense_date}</td>
                    <td><span className="badge badge-info">{e.category}</span></td>
                    <td>{e.description}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{e.payment_method ?? '—'}</td>
                    <td style={{ color: 'var(--text-secondary)' }}>{e.receipt_reference ?? '—'}</td>
                    <td style={{ textAlign: 'right', fontWeight: 600 }}>{formatMoney(e.amount)}</td>
                    <td style={{ width: 40 }}>
                      <button
                        className="icon-btn"
                        title="Delete"
                        onClick={() => remove(e.id)}
                        style={{ color: 'var(--status-error)' }}
                      >
                        <Trash2 size={15} />
                      </button>
                    </td>
                  </tr>
                ))}
                {(expenses ?? []).length === 0 && (
                  <tr><td colSpan={7} style={{ textAlign: 'center', color: 'var(--text-muted)', padding: 'var(--space-5)' }}>No expenses in this period</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {showModal && (
        <Modal title="Record Expense" onClose={() => setShowModal(false)}>
          {actionError && <ErrorBanner message={actionError} />}
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 'var(--space-4)', marginTop: 'var(--space-2)' }}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>Category *</span>
              <select
                className="input-field"
                value={form.category}
                onChange={(e) => setForm({ ...form, category: e.target.value })}
              >
                {CATEGORIES.map((c) => <option key={c} value={c}>{c}</option>)}
              </select>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>Amount *</span>
              <input
                className="input-field"
                type="number"
                min="0"
                step="0.01"
                placeholder="0.00"
                value={form.amount}
                onChange={(e) => setForm({ ...form, amount: e.target.value })}
              />
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4, gridColumn: '1 / -1' }}>
              <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>Description *</span>
              <input
                className="input-field"
                placeholder="e.g. August shop rent"
                value={form.description}
                onChange={(e) => setForm({ ...form, description: e.target.value })}
              />
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>Date</span>
              <input
                type="date"
                className="input-field"
                value={form.expense_date}
                onChange={(e) => setForm({ ...form, expense_date: e.target.value })}
              />
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>Payment method</span>
              <select
                className="input-field"
                value={form.payment_method}
                onChange={(e) => setForm({ ...form, payment_method: e.target.value })}
              >
                {PAYMENT_METHODS.map((m) => <option key={m} value={m}>{m === '' ? 'Not specified' : m}</option>)}
              </select>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4, gridColumn: '1 / -1' }}>
              <span style={{ color: 'var(--text-secondary)', fontSize: '0.8rem' }}>Receipt reference</span>
              <input
                className="input-field"
                placeholder="Optional — invoice/bill number"
                value={form.receipt_reference}
                onChange={(e) => setForm({ ...form, receipt_reference: e.target.value })}
              />
            </div>
          </div>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 'var(--space-3)', marginTop: 'var(--space-5)' }}>
            <button className="btn btn-ghost" onClick={() => setShowModal(false)}>Cancel</button>
            <button className="btn btn-primary" onClick={submit} disabled={saving}>
              {saving ? 'Saving…' : 'Save Expense'}
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
};
