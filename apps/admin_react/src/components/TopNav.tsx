import React, { useEffect, useRef, useState } from 'react';
import { NavLink, useNavigate, useLocation } from 'react-router-dom';
import { useApi } from '../hooks/useApi';
import {
  Settings as SettingsIcon, Users as UsersIcon, Database,
  Search, Bell, LogOut, Moon, Sun, ChevronLeft, ChevronDown, AlertTriangle, Package, BarChart3, Bot, Layers,
} from 'lucide-react';
import { useAuth } from '../context/AuthContext';
import { useTheme } from '../context/ThemeContext';
import type { InventoryReportRow } from '../api/types';

const CORE_LINKS = [
  { to: '/', label: 'Dashboard' },
  { to: '/pos', label: 'POS' },
  { to: '/sales', label: 'Sales' },
];

const PRODUCT_DROPDOWN = [
  { to: '/products', label: 'Products' },
  { to: '/barcodes', label: 'Barcodes' },
  { to: '/categories', label: 'Categories' },
  { to: '/brands', label: 'Brands' },
  { to: '/units', label: 'Units' },
  { to: '/tax-config', label: 'Tax Config' },
];

const OPS_DROPDOWN = [
  { to: '/purchases', label: 'Purchases' },
  { to: '/purchase-returns', label: 'Purchase Returns' },
  { to: '/sales-returns', label: 'Sales Returns' },
  { to: '/expenses', label: 'Expenses' },
  { to: '/inventory', label: 'Inventory' },
  { to: '/partners', label: 'Partners' },
];

const REPORT_DROPDOWN = [
  { to: '/insights', label: 'Insights' },
  { to: '/pl', label: 'P&L' },
];

export const TopNav: React.FC<{ onOpenPalette: () => void }> = ({ onOpenPalette }) => {
  const { user, logout } = useAuth();
  const { mode, toggleMode } = useTheme();
  const navigate = useNavigate();
  const [bellOpen, setBellOpen] = useState(false);
  const [userOpen, setUserOpen] = useState(false);
  const [productsOpen, setProductsOpen] = useState(false);
  const [opsOpen, setOpsOpen] = useState(false);
  const [reportOpen, setReportOpen] = useState(false);
  const [online, setOnline] = useState(true);
  const bellRef = useRef<HTMLDivElement>(null);
  const userRef = useRef<HTMLDivElement>(null);
  const productsRef = useRef<HTMLDivElement>(null);
  const opsRef = useRef<HTMLDivElement>(null);
  const reportRef = useRef<HTMLDivElement>(null);

  // Admin-only module
  const isAdmin = user?.role === 'OWNER' || user?.role === 'ADMIN';

  // Live health probe
  useEffect(() => {
    fetch(`${(import.meta as unknown as { env: Record<string, string> }).env.VITE_API_URL ?? 'http://127.0.0.1:8000'}/health`)
      .then((r) => setOnline(r.ok))
      .catch(() => setOnline(false));
  }, []);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (bellRef.current && !bellRef.current.contains(e.target as Node)) setBellOpen(false);
      if (userRef.current && !userRef.current.contains(e.target as Node)) setUserOpen(false);
      if (productsRef.current && !productsRef.current.contains(e.target as Node)) setProductsOpen(false);
      if (opsRef.current && !opsRef.current.contains(e.target as Node)) setOpsOpen(false);
      if (reportRef.current && !reportRef.current.contains(e.target as Node)) setReportOpen(false);
    };
    document.addEventListener('mousedown', onDocClick);
    return document.removeEventListener('mousedown', onDocClick);
  }, []);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (bellRef.current && !bellRef.current.contains(e.target as Node)) setBellOpen(false);
      if (userRef.current && !userRef.current.contains(e.target as Node)) setUserOpen(false);
    };
    document.addEventListener('mousedown', onDocClick);
    return () => document.removeEventListener('mousedown', onDocClick);
  }, []);

  const goBack = () => {
    if (window.history.length > 2) navigate(-1);
    else navigate('/');
  };

  const linkStyle = ({ isActive }: { isActive: boolean }): React.CSSProperties => ({
    padding: '6px 8px',
    borderRadius: 7,
    fontSize: '0.74rem',
    fontWeight: isActive ? 700 : 500,
    textDecoration: 'none',
    whiteSpace: 'nowrap',
    color: isActive ? 'var(--accent-primary)' : 'var(--text-secondary)',
    background: isActive ? 'var(--accent-glow)' : 'transparent',
  });

  return (
    <header style={{
      position: 'fixed',
      top: 0,
      left: 0,
      right: 0,
      height: '56px',
      backgroundColor: 'var(--bg-surface)',
      borderBottom: '1px solid var(--border-light)',
      display: 'flex',
      alignItems: 'center',
      padding: '0 12px',
      gap: 10,
      zIndex: 30,
    }}>
      {/* Back button */}
      <button
        onClick={goBack}
        title="Back"
        className="icon-btn"
        style={{ flexShrink: 0 }}
      >
        <ChevronLeft size={20} />
      </button>

      {/* Logo */}
      <div style={{ display: 'flex', alignItems: 'center', gap: 9, flexShrink: 0 }}>
        <div style={{
          width: 32, height: 32, borderRadius: 8,
          background: 'var(--accent-gradient)',
          display: 'flex', alignItems: 'center', justifyContent: 'center',
        }}>
          <span style={{ fontSize: '1.05rem', fontWeight: 800, color: 'var(--text-inverse)' }}>S</span>
        </div>
        <span style={{ fontSize: '1.05rem', fontWeight: 800, letterSpacing: '0.02em', color: 'var(--text-primary)' }}>
          S MART
        </span>
      </div>

      {/* Nav */}
      <nav style={{ flex: 1, display: 'flex', justifyContent: 'center', overflow: 'visible', minWidth: 0 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 0 }}>
          {CORE_LINKS.map((l) => (
            <NavLink key={l.to} to={l.to} end={l.to === '/'} style={linkStyle}>
              {l.label}
            </NavLink>
          ))}

          {/* Products dropdown */}
          <div ref={productsRef}>
            <DropdownNavInner open={productsOpen} onToggle={() => setProductsOpen(o => !o)} icon={Package} label="Products" items={PRODUCT_DROPDOWN} onNavigate={() => setProductsOpen(false)} />
          </div>

          {/* Operations dropdown */}
          <div ref={opsRef}>
            <DropdownNavInner open={opsOpen} onToggle={() => setOpsOpen(o => !o)} icon={Layers} label="Ops" items={OPS_DROPDOWN} onNavigate={() => setOpsOpen(false)} />
          </div>

          {/* Reports dropdown */}
          <div ref={reportRef}>
            <DropdownNavInner open={reportOpen} onToggle={() => setReportOpen(o => !o)} icon={BarChart3} label="Reports" items={REPORT_DROPDOWN} onNavigate={() => setReportOpen(false)} />
          </div>

          {/* AI standalone */}
          <NavLink to="/ai-assistant" style={linkStyle}>
            <span style={{ display: 'flex', alignItems: 'center', gap: 4 }}><Bot size={14} /> AI</span>
          </NavLink>
        </div>
      </nav>
      {/* Right cluster */}
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexShrink: 0 }}>
        <button
          onClick={onOpenPalette}
          title="Search (Ctrl+K)"
          className="icon-btn"
          style={{ border: '1px solid var(--border-light)' }}
        >
          <Search size={17} />
        </button>

        <span style={{
          display: online ? 'inline-flex' : 'none',
          alignItems: 'center', gap: 6,
          fontSize: '0.7rem', fontWeight: 700,
          color: 'var(--status-success)',
          background: 'rgba(22,163,74,0.1)',
          padding: '4px 10px', borderRadius: 999,
          whiteSpace: 'nowrap',
        }}>
          🟢 Online
        </span>
        {!online && (
          <span style={{
            fontSize: '0.7rem', fontWeight: 700,
            color: 'var(--status-error)',
            background: 'rgba(220,38,38,0.08)',
            padding: '4px 10px', borderRadius: 999,
          }}>
            🔴 Offline
          </span>
        )}

        {/* Notifications — real low-stock alerts */}
        <div ref={bellRef} style={{ position: 'relative' }}>
          <button className="icon-btn" onClick={() => setBellOpen((o) => !o)} title="Alerts" style={{ position: 'relative' }}>
            <Bell size={18} />
            <BellBadge />
          </button>
          {bellOpen && (
            <div className="animate-fade-in" style={{
              position: 'absolute', top: 'calc(100% + 6px)', right: 0,
              width: 300, maxHeight: 380, overflowY: 'auto',
              backgroundColor: 'var(--bg-surface)',
              border: '1px solid var(--border-light)', borderRadius: 12,
              boxShadow: 'var(--shadow-lg)', padding: 8, zIndex: 40,
            }}>
              <BellContent onNavigate={() => setBellOpen(false)} />
            </div>
          )}
        </div>

        <button className="icon-btn" onClick={toggleMode} title="Toggle theme">
          {mode === 'dark' ? <Sun size={18} /> : <Moon size={18} />}
        </button>

        <button
          onClick={() => navigate('/settings')}
          className="icon-btn"
          title="Settings"
        >
          <SettingsIcon size={18} />
        </button>

        <div ref={userRef} style={{ position: 'relative' }}>
          <button
            onClick={() => setUserOpen((o) => !o)}
            style={{
              display: 'flex', alignItems: 'center', gap: 7,
              border: 'none', background: 'transparent', cursor: 'pointer',
              padding: 4, borderRadius: 8,
            }}
          >
            <span style={{
              width: 29, height: 29, borderRadius: '50%',
              background: 'var(--accent-gradient)', color: 'var(--text-inverse)',
              fontSize: '0.75rem', fontWeight: 700,
              display: 'flex', alignItems: 'center', justifyContent: 'center',
              textTransform: 'uppercase',
            }}>
              {(user?.user_id ?? '?').slice(0, 2).toUpperCase()}
            </span>
            <span style={{ textAlign: 'left', lineHeight: 1.15 }}>
              <span style={{ display: 'block', fontSize: '0.78rem', fontWeight: 600, color: 'var(--text-primary)' }}>
                {user?.user_id}
              </span>
              <span style={{ display: 'block', fontSize: '0.65rem', color: 'var(--text-muted)' }}>
                {user?.role}
              </span>
            </span>
            <ChevronDown size={13} color="var(--text-muted)" />
          </button>

          {userOpen && (
            <div className="animate-fade-in" style={{
              position: 'absolute', top: 'calc(100% + 6px)', right: 0,
              minWidth: 190, backgroundColor: 'var(--bg-surface)',
              border: '1px solid var(--border-light)', borderRadius: 10,
              boxShadow: 'var(--shadow-lg)', padding: 6, zIndex: 40,
            }}>
              {isAdmin && (
                <>
                  <MenuLink icon={UsersIcon} label="Users & Roles" onClick={() => { setUserOpen(false); navigate('/users'); }} />
                  <MenuLink icon={Database} label="Backups" onClick={() => { setUserOpen(false); navigate('/backups'); }} />
                  <div style={{ height: 1, background: 'var(--border-light)', margin: '5px 8px' }} />
                </>
              )}
              <MenuLink icon={SettingsIcon} label="Settings" onClick={() => { setUserOpen(false); navigate('/settings'); }} />
              <button
                onClick={() => { setUserOpen(false); logout(); }}
                style={{
                  display: 'flex', alignItems: 'center', gap: 8,
                  width: '100%', border: 'none', background: 'transparent',
                  padding: '9px 12px', borderRadius: 6, cursor: 'pointer',
                  fontSize: '0.84rem', color: 'var(--status-error)',
                  fontFamily: 'inherit',
                }}
              >
                <LogOut size={15} />
                Logout
              </button>
            </div>
          )}
        </div>
      </div>
    </header>
  );
};

const MenuLink: React.FC<{ icon: React.ElementType; label: string; onClick: () => void }> = ({ icon: Icon, label, onClick }) => (
  <button
    onClick={onClick}
    style={{
      display: 'flex', alignItems: 'center', gap: 8,
      width: '100%', border: 'none', background: 'transparent',
      padding: '9px 12px', borderRadius: 6, cursor: 'pointer',
      fontSize: '0.84rem', color: 'var(--text-primary)',
      fontFamily: 'inherit', textAlign: 'left',
    }}
    onMouseEnter={(e) => { e.currentTarget.style.background = 'var(--bg-base)'; }}
    onMouseLeave={(e) => { e.currentTarget.style.background = 'transparent'; }}
  >
    <Icon size={15} />
    {label}
  </button>
);

const DropdownNavInner: React.FC<{
  open: boolean; onToggle: () => void; icon: React.ElementType;
  label: string; items: { to: string; label: string }[]; onNavigate: () => void;
}> = ({ open, onToggle, icon: Icon, label, items, onNavigate }) => {
  const loc = useLocation();
  const isActive = items.some((it) => loc.pathname === it.to || loc.pathname.startsWith(it.to + '/'));
  return (
    <div style={{ position: 'relative' }}>
      <button
        onClick={onToggle}
        style={{
          display: 'flex', alignItems: 'center', gap: 4,
          padding: '6px 8px', borderRadius: 7, border: 'none', cursor: 'pointer',
          fontSize: '0.74rem', fontWeight: isActive ? 700 : 500,
          fontFamily: 'inherit',
          color: isActive ? 'var(--accent-primary)' : 'var(--text-secondary)',
          background: isActive ? 'var(--accent-glow)' : 'transparent',
        }}
        onMouseEnter={(e) => { if (!isActive) e.currentTarget.style.background = 'var(--bg-secondary)'; }}
        onMouseLeave={(e) => { if (!isActive) e.currentTarget.style.background = 'transparent'; }}
      >
        <Icon size={14} />
        {label}
        <ChevronDown size={11} style={{ transform: open ? 'rotate(180deg)' : 'none', transition: 'transform 0.15s' }} />
      </button>
      {open && (
        <div className="animate-fade-in" style={{
          position: 'absolute', top: 'calc(100% + 4px)', left: 0,
          minWidth: 180, backgroundColor: 'var(--bg-surface)',
          border: '1px solid var(--border-light)', borderRadius: 10,
          boxShadow: 'var(--shadow-lg)', padding: 4, zIndex: 40,
        }}>
          {items.map((it) => (
            <NavLink
              key={it.to}
              to={it.to}
              end={it.to === '/'}
              onClick={onNavigate}
              style={({ isActive: a }) => ({
                display: 'block', padding: '8px 12px', borderRadius: 6,
                fontSize: '0.82rem', textDecoration: 'none',
                fontWeight: a ? 700 : 500,
                color: a ? 'var(--accent-primary)' : 'var(--text-primary)',
                background: a ? 'var(--accent-glow)' : 'transparent',
              })}
              onMouseEnter={(e) => { if (!e.currentTarget.style.background.includes('accent')) e.currentTarget.style.background = 'var(--bg-secondary)'; }}
              onMouseLeave={(e) => { if (!e.currentTarget.style.background.includes('accent')) e.currentTarget.style.background = 'transparent'; }}
            >
              {it.label}
            </NavLink>
          ))}
        </div>
      )}
    </div>
  );
};

const BellBadge: React.FC = () => {  const { data } = useApi<InventoryReportRow[]>('/reports/inventory');
  const count = (data ?? []).filter((r) => r.stock_status !== 'IN_STOCK').length;
  if (count === 0) return null;
  return (
    <span style={{
      position: 'absolute', top: 1, right: 1,
      minWidth: 15, height: 15, borderRadius: 999,
      background: 'var(--status-error)', color: '#fff',
      fontSize: '0.58rem', fontWeight: 700,
      display: 'flex', alignItems: 'center', justifyContent: 'center',
      padding: '0 3px',
    }}>
      {count > 99 ? '99+' : count}
    </span>
  );
};

const BellContent: React.FC<{ onNavigate: () => void }> = ({ onNavigate }) => {
  const { data } = useApi<InventoryReportRow[]>('/reports/inventory');
  const low = (data ?? [])
    .filter((r) => r.stock_status !== 'IN_STOCK')
    .sort((a, b) => a.stock_quantity - b.stock_quantity)
    .slice(0, 10);

  if (low.length === 0) {
    return <div style={{ padding: 16, textAlign: 'center', color: 'var(--text-muted)', fontSize: '0.82rem' }}>
      All good — no stock alerts.
    </div>;
  }

  return (
    <div>
      <div style={{
        display: 'flex', alignItems: 'center', gap: 6,
        fontSize: '0.68rem', fontWeight: 800, letterSpacing: '0.07em',
        color: 'var(--status-warning)', padding: '4px 8px 8px',
      }}>
        <AlertTriangle size={12} />
        LOW STOCK ALERTS ({low.length})
      </div>
      {low.map((r) => (
        <NavLink
          key={r.product_id}
          to="/inventory"
          onClick={onNavigate}
          style={{
            display: 'block', padding: '8px 9px', borderRadius: 8,
            textDecoration: 'none',
          }}
        >
          <div style={{ fontSize: '0.82rem', fontWeight: 600, color: 'var(--text-primary)' }}>
            {r.name}
          </div>
          <div style={{ fontSize: '0.7rem', fontFamily: 'monospace', color: 'var(--text-muted)' }}>
            {r.sku} · {r.stock_quantity <= 0
              ? <span style={{ color: 'var(--status-error)', fontWeight: 700 }}>OUT OF STOCK</span>
              : <span className="tnum" style={{ color: 'var(--status-warning)', fontWeight: 700 }}>{r.stock_quantity} left · min {r.min_stock_level}</span>}
          </div>
        </NavLink>
      ))}
    </div>
  );
};
