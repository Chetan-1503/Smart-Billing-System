import React, { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { NavLink, useLocation, useNavigate } from 'react-router-dom';
import {
  AlertTriangle, BarChart3, Bell, Bot, ChevronDown, ChevronLeft, Database,
  LogOut, Moon, Package, Search, Settings, Sun, Users, Layers,
} from 'lucide-react';
import { useApi } from '../hooks/useApi';
import { useAuth } from '../context/AuthContext';
import { useTheme } from '../context/ThemeContext';
import { live } from '../api/live';
import type { InventoryReportRow } from '../api/types';

const CORE_LINKS = [
  { to: '/', label: 'Dashboard' },
  { to: '/pos', label: 'POS' },
  { to: '/sales', label: 'Sales' },
];

const CASHIER_LINKS = [
  { to: '/pos', label: 'POS' },
  { to: '/sales', label: 'Sales' },
];

const PRODUCT_LINKS = [
  { to: '/products', label: 'Products' },
  { to: '/inventory', label: 'Inventory' },
  { to: '/barcodes', label: 'Barcodes' },
  { to: '/categories', label: 'Categories' },
  { to: '/brands', label: 'Brands' },
  { to: '/units', label: 'Units' },
  { to: '/tax-config', label: 'Tax Config' },
];

const OPERATION_LINKS = [
  { to: '/purchases', label: 'Purchases' },
  { to: '/purchase-returns', label: 'Purchase Returns' },
  { to: '/sales-returns', label: 'Sales Returns' },
  { to: '/expenses', label: 'Expenses' },
  { to: '/partners', label: 'Partners' },
  { to: '/registers', label: 'Registers' },
];

const REPORT_LINKS = [
  { to: '/insights', label: 'Insights' },
  { to: '/pl', label: 'Profit & Loss' },
  { to: '/gst', label: 'GST Report' },
  { to: '/inventory-ledger', label: 'Movement Ledger' },
  { to: '/batches', label: 'Batch Tracker' },
  { to: '/sync-diagnostics', label: 'Sync Diagnostics' },
];

export const TopNav: React.FC<{ onOpenPalette: () => void }> = ({ onOpenPalette }) => {
  const { user, logout } = useAuth();
  const { mode, toggleMode } = useTheme();
  const navigate = useNavigate();
  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [alertsOpen, setAlertsOpen] = useState(false);
  const [userOpen, setUserOpen] = useState(false);
  const online = useSyncExternalStore(live.subscribeStatus, live.isConnected);
  const navRef = useRef<HTMLElement>(null);
  const alertsRef = useRef<HTMLDivElement>(null);
  const userRef = useRef<HTMLDivElement>(null);
  const isAdmin = user?.role === 'OWNER' || user?.role === 'ADMIN';
  const isCashier = user?.role === 'CASHIER';
  const { data: inventoryData } = useApi<InventoryReportRow[]>(isCashier ? null : '/reports/inventory');

  useEffect(() => {
    const close = (event: MouseEvent) => {
      const node = event.target as Node;
      if (navRef.current && !navRef.current.contains(node)) setOpenMenu(null);
      if (alertsRef.current && !alertsRef.current.contains(node)) setAlertsOpen(false);
      if (userRef.current && !userRef.current.contains(node)) setUserOpen(false);
    };
    document.addEventListener('mousedown', close);
    return () => document.removeEventListener('mousedown', close);
  }, []);

  const linkClass = ({ isActive }: { isActive: boolean }) => `top-nav-link${isActive ? ' active' : ''}`;

  return (
    <header className="classic-top-nav">
      <button className="icon-btn" onClick={() => navigate(-1)} title="Back"><ChevronLeft size={19} /></button>
      <NavLink to="/" className="classic-brand">
        <span>S</span><strong>S-Mart</strong>
      </NavLink>

      <nav ref={navRef} className="classic-nav-links">
        {(isCashier ? CASHIER_LINKS : CORE_LINKS).map((item) => <NavLink key={item.to} to={item.to} end={item.to === '/'} className={linkClass}>{item.label}</NavLink>)}
        {!isCashier && <>
          <NavDropdown label="Products" icon={Package} items={PRODUCT_LINKS} open={openMenu === 'products'} onToggle={() => setOpenMenu(openMenu === 'products' ? null : 'products')} onNavigate={() => setOpenMenu(null)} />
          <NavDropdown label="Operations" icon={Layers} items={OPERATION_LINKS} open={openMenu === 'operations'} onToggle={() => setOpenMenu(openMenu === 'operations' ? null : 'operations')} onNavigate={() => setOpenMenu(null)} />
          <NavDropdown label="Reports" icon={BarChart3} items={REPORT_LINKS} open={openMenu === 'reports'} onToggle={() => setOpenMenu(openMenu === 'reports' ? null : 'reports')} onNavigate={() => setOpenMenu(null)} />
          <NavLink to="/ai-assistant" className={linkClass} title="AI Assistant (Ctrl+A)"><Bot size={14} /> AI</NavLink>
        </>}
      </nav>

      <div className="classic-nav-actions">
        <button className="nav-search-btn" onClick={onOpenPalette} title="Search (Ctrl+K)"><Search size={16} /><span>Search</span></button>
        <span className={`connection ${online ? 'online' : 'offline'}`} title={online ? 'Updates arrive as they happen' : 'Reconnecting to the server'}><i /> {online ? 'Live' : 'Offline'}</span>
        {!isCashier && (
          <div ref={alertsRef} className="popover-anchor">
            <button className="icon-btn" onClick={() => setAlertsOpen((open) => !open)} title="Stock alerts"><Bell size={18} /><BellBadge data={inventoryData} /></button>
            {alertsOpen && <div className="classic-popover alerts-popover"><BellContent data={inventoryData} onNavigate={() => setAlertsOpen(false)} /></div>}
          </div>
        )}
        <button className="icon-btn" onClick={toggleMode} title="Toggle theme">{mode === 'dark' ? <Sun size={18} /> : <Moon size={18} />}</button>
        <button className="icon-btn" onClick={() => navigate('/settings')} title="Settings"><Settings size={18} /></button>
        <div ref={userRef} className="popover-anchor">
          <button className="top-user-btn" onClick={() => setUserOpen((open) => !open)}>
            <span>{(user?.user_id ?? 'U').slice(0, 1).toUpperCase()}</span>
            <div><strong>{user?.user_id}</strong><small>{user?.role}</small></div>
            <ChevronDown size={13} />
          </button>
          {userOpen && (
            <div className="classic-popover user-popover">
              {isAdmin && <>
                <MenuButton icon={Users} label="Users & Roles" onClick={() => { setUserOpen(false); navigate('/users'); }} />
                <MenuButton icon={Database} label="Backups" onClick={() => { setUserOpen(false); navigate('/backups'); }} />
              </>}
              <MenuButton icon={Settings} label="Settings" onClick={() => { setUserOpen(false); navigate('/settings'); }} />
              <MenuButton icon={LogOut} label="Sign out" danger onClick={logout} />
            </div>
          )}
        </div>
      </div>
    </header>
  );
};

const NavDropdown: React.FC<{
  label: string; icon: React.ElementType; items: { to: string; label: string }[];
  open: boolean; onToggle: () => void; onNavigate: () => void;
}> = ({ label, icon: Icon, items, open, onToggle, onNavigate }) => {
  const location = useLocation();
  const active = items.some((item) => location.pathname === item.to || location.pathname.startsWith(`${item.to}/`));
  return (
    <div className="top-dropdown">
      <button className={`top-nav-link${active ? ' active' : ''}`} onClick={onToggle}><Icon size={14} /> {label}<ChevronDown size={12} /></button>
      {open && <div className="top-dropdown-menu">
        {items.map((item) => <NavLink key={item.to} to={item.to} onClick={onNavigate} className={({ isActive }) => isActive ? 'active' : ''}>{item.label}</NavLink>)}
      </div>}
    </div>
  );
};

const MenuButton: React.FC<{ icon: React.ElementType; label: string; danger?: boolean; onClick: () => void }> = ({ icon: Icon, label, danger, onClick }) => (
  <button className={danger ? 'danger' : ''} onClick={onClick}><Icon size={15} />{label}</button>
);

const BellBadge: React.FC<{ data?: InventoryReportRow[] | null }> = ({ data }) => {
  const count = (data ?? []).filter((row) => row.stock_status !== 'IN_STOCK').length;
  return count > 0 ? <span className="bell-badge">{count > 99 ? '99+' : count}</span> : null;
};

const BellContent: React.FC<{ data?: InventoryReportRow[] | null; onNavigate: () => void }> = ({ data, onNavigate }) => {
  const low = (data ?? []).filter((row) => row.stock_status !== 'IN_STOCK').sort((a, b) => a.stock_quantity - b.stock_quantity).slice(0, 10);
  if (low.length === 0) return <div className="popover-empty">No stock alerts.</div>;
  return <div><div className="popover-heading"><AlertTriangle size={14} /> Stock alerts</div>{low.map((row) => (
    <NavLink key={row.product_id} to="/inventory" onClick={onNavigate} className="alert-row"><div><strong>{row.name}</strong><span>{row.sku}</span></div><b className={row.stock_quantity <= 0 ? 'danger' : ''}>{row.stock_quantity <= 0 ? 'Out' : row.stock_quantity}</b></NavLink>
  ))}</div>;
};
