import React from 'react';
import { Link } from 'react-router-dom';
import { Check, Moon, Sun } from 'lucide-react';
import { ACCENTS, useTheme } from '../context/ThemeContext';
import { useAuth } from '../context/AuthContext';
import { PageHeader } from '../components/ui';

const Section: React.FC<{ title: string; hint: string; children: React.ReactNode }> = ({ title, hint, children }) => (
  <section className="glass-panel" style={{ padding: 'var(--space-5)' }}>
    <h2 style={{ fontSize: '1rem', fontWeight: 700 }}>{title}</h2>
    <p style={{ margin: '2px 0 14px', color: 'var(--text-secondary)', fontSize: '0.85rem' }}>{hint}</p>
    {children}
  </section>
);

export const SettingsPage: React.FC = () => {
  const { mode, toggleMode, accent, setAccentByName } = useTheme();
  const { user } = useAuth();
  const isAdmin = user?.role === 'OWNER' || user?.role === 'ADMIN';

  return (
    <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-4)', maxWidth: 760, margin: '0 auto' }}>
      <PageHeader title="Settings" subtitle="Saved in this browser" />

      <Section title="Theme" hint="Dark mode is easier on the eyes at a late counter.">
        <button className="btn btn-secondary" onClick={toggleMode}>
          {mode === 'dark' ? <Sun size={16} /> : <Moon size={16} />}
          {mode === 'dark' ? 'Use light mode' : 'Use dark mode'}
        </button>
      </Section>

      <Section title="Accent color" hint="Used for buttons, links and charts.">
        <div style={{ display: 'flex', gap: 10 }}>
          {ACCENTS.map((preset) => (
            <button
              key={preset.name}
              className={`swatch${preset.name === accent.name ? ' active' : ''}`}
              onClick={() => setAccentByName(preset.name)}
              title={preset.label}
              aria-label={preset.label}
              style={{ background: preset.primary }}
            >
              {preset.name === accent.name && <span className="swatch-check"><Check size={15} color="#fff" strokeWidth={3} /></span>}
            </button>
          ))}
        </div>
      </Section>

      {isAdmin && (
        <Section title="Staff" hint="Each role sees and does only what it needs.">
          <Link to="/users" className="btn btn-secondary" style={{ textDecoration: 'none' }}>Manage users and roles</Link>
        </Section>
      )}

      <Section title="Printers and receipts" hint="These belong to a till, not to the office. Set them in the S-Mart desktop app on that till.">
        {null}
      </Section>
    </div>
  );
};
