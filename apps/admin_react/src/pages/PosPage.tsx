import React from 'react';
import { useSearchParams } from 'react-router-dom';
import { ExpressPos } from '../components/ExpressPos';

export const PosPage: React.FC = () => {
  const [params] = useSearchParams();

  return (
    <div className="animate-fade-in" style={{ maxWidth: 720, margin: '0 auto' }}>
      <div style={{ marginBottom: 12 }}>
        <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>⚡ POS Billing</h1>
        <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>
          Scan a barcode or search by name — bills save straight to the store ledger.
          {params.get('q') && (
            <span style={{ color: 'var(--text-muted)' }}> (Tip: search “{params.get('q')}” in the box below.)</span>
          )}
        </p>
      </div>
      <div className="glass-panel" style={{ padding: 18 }}>
        <ExpressPos />
      </div>
    </div>
  );
};
