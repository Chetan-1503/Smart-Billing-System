import React from 'react';
import { ExpressPos } from '../components/ExpressPos';

export const PosPage: React.FC = () => (
  <div>
    <div className="animate-fade-in" style={{ marginBottom: 12 }}>
      <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>Billing Counter</h1>
      <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>
        <kbd>F2</kbd> search <kbd>F3</kbd> add <kbd>F4</kbd> new bill <kbd>F6</kbd> clear <kbd>F8</kbd> hold <kbd>F9</kbd> complete <kbd>F10</kbd> restore held <kbd>Esc</kbd> cancel
      </p>
    </div>
    <ExpressPos />
  </div>
);
