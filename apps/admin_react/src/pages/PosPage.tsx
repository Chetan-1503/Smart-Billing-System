import React from 'react';
import { ExpressPos } from '../components/ExpressPos';

export const PosPage: React.FC = () => (
  <div>
    <div className="animate-fade-in" style={{ marginBottom: 12 }}>
      <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>⚡ S-Mart POS Billing</h1>
      <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>
        Same billing screen as the counter — F2 search · F3 add · F4 new bill · F6 clear · F8 hold · F9 sale pakka · F10 restore held · Esc cancel
      </p>
    </div>
    <ExpressPos />
  </div>
);
