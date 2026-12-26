import React from 'react';

const inrFormatter = new Intl.NumberFormat('en-IN', {
  style: 'currency',
  currency: 'INR',
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

export const formatMoney = (value: number | null | undefined): string =>
  inrFormatter.format(value ?? 0);

export const formatDate = (iso: string | null | undefined): string => {
  if (!iso) return '—';
  return new Date(iso).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
};

export const formatDateTime = (iso: string | null | undefined): string => {
  if (!iso) return '—';
  return new Date(iso).toLocaleString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
};

const BADGE_VARIANTS: Record<string, string> = {
  IN_STOCK: 'badge-success',
  LOW_STOCK: 'badge-warning',
  OUT_OF_STOCK: 'badge-error',
  ORDERED: 'badge-info',
  RECEIVED: 'badge-success',
  PARTIAL: 'badge-warning',
  PAID: 'badge-success',
  ON_CREDIT: 'badge-warning',
  PART_PAID: 'badge-warning',
  PART_RETURNED: 'badge-warning',
  COMPLETED: 'badge-success',
  PENDING: 'badge-warning',
  CANCELLED: 'badge-error',
  RETURNED: 'badge-error',
  ACTIVE: 'badge-success',
  INACTIVE: 'badge-muted',
  SUCCESS: 'badge-success',
  FAILED: 'badge-error',
};

export const Badge: React.FC<{ label: string }> = ({ label }) => {
  const variant = BADGE_VARIANTS[label?.toUpperCase()] ?? 'badge-muted';
  return <span className={`badge ${variant}`}>{label?.replace(/_/g, ' ')}</span>;
};

export const PageHeader: React.FC<{ title: string; subtitle?: string; actions?: React.ReactNode }> = ({
  title,
  subtitle,
  actions,
}) => (
  <div className="page-header">
    <div>
      <h1 style={{ fontSize: '1.875rem', fontWeight: 700, marginBottom: 'var(--space-1)' }}>{title}</h1>
      {subtitle && <p style={{ color: 'var(--text-secondary)' }}>{subtitle}</p>}
    </div>
    {actions && <div style={{ display: 'flex', gap: 'var(--space-2)' }}>{actions}</div>}
  </div>
);

export const ErrorBanner: React.FC<{ message: string; onDismiss?: () => void }> = ({ message, onDismiss }) => (
  <div
    style={{
      background: 'rgba(239, 68, 68, 0.1)',
      border: '1px solid rgba(239, 68, 68, 0.2)',
      color: 'var(--status-error)',
      padding: 'var(--space-3) var(--space-4)',
      borderRadius: 'var(--radius-md)',
      display: 'flex',
      justifyContent: 'space-between',
      alignItems: 'center',
      gap: 'var(--space-3)',
    }}
  >
    <span>{message}</span>
    {onDismiss && (
      <button className="btn btn-danger" style={{ padding: '2px 10px' }} onClick={onDismiss}>
        Dismiss
      </button>
    )}
  </div>
);

interface ModalProps {
  title: string;
  onClose: () => void;
  children: React.ReactNode;
  width?: number;
}

export const Modal: React.FC<ModalProps> = ({ title, onClose, children, width }) => (
  <div className="modal-overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
    <div className="modal-panel animate-slide-up" style={width ? { maxWidth: width } : undefined}>
      <div
        style={{
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
          marginBottom: 'var(--space-4)',
        }}
      >
        <h2 style={{ fontSize: '1.125rem', fontWeight: 600 }}>{title}</h2>
        <button
          className="btn btn-secondary"
          style={{ padding: '4px 10px' }}
          onClick={onClose}
          aria-label="Close"
        >
          ✕
        </button>
      </div>
      {children}
    </div>
  </div>
);

export const EmptyState: React.FC<{ message: string }> = ({ message }) => (
  <div style={{ textAlign: 'center', padding: 'var(--space-8)', color: 'var(--text-muted)' }}>{message}</div>
);
