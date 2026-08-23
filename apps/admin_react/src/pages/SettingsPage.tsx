import React, { useState } from 'react';
import { Link } from 'react-router-dom';
import {
  Printer, ReceiptText, ShieldCheck, CreditCard, Palette, Check,
} from 'lucide-react';
import { ACCENTS, useTheme } from '../context/ThemeContext';

const TABS = [
  { key: 'hardware', label: 'Hardware & Peripherals', icon: Printer },
  { key: 'receipt', label: 'Receipt & Branding', icon: ReceiptText },
  { key: 'staff', label: 'Staff & Permissions', icon: ShieldCheck },
  { key: 'payments', label: 'Payment Gateways', icon: CreditCard },
  { key: 'appearance', label: 'Appearance', icon: Palette },
] as const;

type TabKey = (typeof TABS)[number]['key'];

export const SettingsPage: React.FC = () => {
  const [tab, setTab] = useState<TabKey>('appearance');
  const { mode, toggleMode, accent, setAccentByName } = useTheme();

  return (
    <div className="animate-fade-in" style={{ maxWidth: 980, margin: '0 auto' }}>
      <h1 style={{ fontSize: '1.5rem', fontWeight: 800, marginBottom: 2 }}>⚙️ Settings</h1>
      <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginBottom: 16 }}>
        S MART · Main Counter · Store #1
      </p>

      <div style={{ display: 'grid', gridTemplateColumns: '230px 1fr', gap: 16, alignItems: 'start' }}>
        {/* Tab rail */}
        <div style={{
          backgroundColor: 'var(--bg-surface)', border: '1px solid var(--border-light)',
          borderRadius: 12, padding: 6, boxShadow: 'var(--shadow-sm)',
        }}>
          {TABS.map((t) => (
            <button
              key={t.key}
              onClick={() => setTab(t.key)}
              style={{
                display: 'flex', alignItems: 'center', gap: 9, width: '100%',
                border: 'none', cursor: 'pointer', fontFamily: 'inherit',
                textAlign: 'left', padding: '10px 12px', borderRadius: 8,
                fontSize: '0.84rem', fontWeight: tab === t.key ? 700 : 500,
                background: tab === t.key ? 'var(--accent-glow)' : 'transparent',
                color: tab === t.key ? 'var(--accent-primary)' : 'var(--text-primary)',
              }}
            >
              <t.icon size={15} />
              {t.label}
            </button>
          ))}
        </div>

        {/* Panel */}
        <div style={{
          backgroundColor: 'var(--bg-surface)', border: '1px solid var(--border-light)',
          borderRadius: 12, padding: 20, boxShadow: 'var(--shadow-sm)', minHeight: 380,
        }}>
          {tab === 'hardware' && (
            <Section title="Thermal Printer">
              <InfoRow k="Connection type" v="USB · Bluetooth · LAN pills are managed on the POS terminal" />
              <InfoRow k="Paper width" v="58mm / 80mm — set on the billing terminal" />
              <InfoRow k="Auto-print after sale" v="Configured per terminal in the desktop app" />
              <Note>
                Printer hardware is bound to the physical POS terminal. Open the
                S-Mart POS desktop app to run test prints and save printer configuration.
              </Note>
            </Section>
          )}

          {tab === 'receipt' && (
            <Section title="Receipt & Branding">
              <InfoRow k="Store name on receipts" v="S MART" />
              <InfoRow k="Branch" v="Main Counter · Store #1" />
              <InfoRow k="Footer message" v="Dhanyavaad! Visit again 🙏" />
            </Section>
          )}

          {tab === 'staff' && (
            <Section title="Staff & Permissions">
              <p style={{ fontSize: '0.85rem', color: 'var(--text-secondary)', marginBottom: 10 }}>
                Cashier PINs, biller roles and the full permission matrix live under Administration.
              </p>
              <Link to="/users"><button className="btn btn-primary">Manage users & roles</button></Link>
            </Section>
          )}

          {tab === 'payments' && (
            <Section title="Payment Gateways">
              <InfoRow k="Cash" v="Enabled at every counter" />
              <InfoRow k="UPI QR" v="Merchant VPI is configured on the POS terminal" />
              <InfoRow k="Digital Khata" v="Credit sales record against customer phone (khata)" />
            </Section>
          )}

          {tab === 'appearance' && (
            <Section title="Appearance">
              <div style={{ marginBottom: 16 }}>
                <Label>Theme mode</Label>
                <button className="btn btn-secondary" onClick={toggleMode}>
                  {mode === 'dark' ? '☀ Switch to light mode' : '🌙 Switch to dark mode'}
                </button>
              </div>
              <Label>Accent color</Label>
              <div style={{ display: 'flex', gap: 10 }}>
                {ACCENTS.map((preset) => (
                  <button
                    key={preset.name}
                    onClick={() => setAccentByName(preset.name)}
                    title={preset.label}
                    style={{
                      width: 34, height: 34, borderRadius: '50%', cursor: 'pointer',
                      border: preset.name === accent.name ? '3px solid var(--text-primary)' : '3px solid transparent',
                      background: `linear-gradient(135deg, ${preset.primary}, ${preset.secondary})`,
                    }}
                  >
                    {preset.name === accent.name && (
                      <Check size={15} color="#fff" strokeWidth={3} />
                    )}
                  </button>
                ))}
              </div>
            </Section>
          )}
        </div>
      </div>
    </div>
  );
};

const Section: React.FC<{ title: string; children: React.ReactNode }> = ({ title, children }) => (
  <div>
    <h3 style={{ margin: '0 0 14px', fontWeight: 700, fontSize: '1rem' }}>{title}</h3>
    {children}
  </div>
);

const InfoRow: React.FC<{ k: string; v: string }> = ({ k, v }) => (
  <div style={{
    display: 'flex', justifyContent: 'space-between', gap: 14,
    padding: '10px 0', borderBottom: '1px solid var(--border-light)', fontSize: '0.85rem',
  }}>
    <span style={{ color: 'var(--text-secondary)' }}>{k}</span>
    <span style={{ color: 'var(--text-primary)', fontWeight: 600, textAlign: 'right' }}>{v}</span>
  </div>
);

const Label: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div style={{ fontSize: '0.72rem', fontWeight: 700, letterSpacing: '0.06em', color: 'var(--text-muted)', marginBottom: 7 }}>
    {children}
  </div>
);

const Note: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div style={{
    marginTop: 14, padding: '11px 13px', borderRadius: 9,
    background: 'var(--bg-base)', border: '1px dashed var(--border-medium)',
    fontSize: '0.8rem', color: 'var(--text-secondary)',
  }}>
    {children}
  </div>
);
