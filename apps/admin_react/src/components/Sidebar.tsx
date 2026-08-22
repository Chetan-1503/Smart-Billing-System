import React from 'react';
import { NavLink } from 'react-router-dom';
import {
  LayoutDashboard,
  ShoppingCart,
  Package,
  Boxes,
  Truck,
  Users,
  UserCog,
  Activity,
  TrendingUp
} from 'lucide-react';
import { useAuth } from '../context/AuthContext';

const NAV_ITEMS = [
  { path: '/', label: 'Dashboard', icon: LayoutDashboard },
  { path: '/sales', label: 'Sales', icon: ShoppingCart },
  { path: '/products', label: 'Products', icon: Package },
  { path: '/inventory', label: 'Inventory', icon: Boxes },
  { path: '/purchases', label: 'Purchases', icon: Truck },
  { path: '/partners', label: 'Partners', icon: Users },
  { path: '/insights', label: 'Insights', icon: TrendingUp },
  { path: '/audit', label: 'Audit Logs', icon: Activity },
];

export const Sidebar: React.FC = () => {
  const { user } = useAuth();
  const isAdmin = user?.role === 'OWNER' || user?.role === 'ADMIN';

  return (
    <aside style={{
      width: '250px',
      backgroundColor: 'var(--bg-surface)',
      borderRight: '1px solid var(--border-medium)',
      display: 'flex',
      flexDirection: 'column',
      height: '100vh',
      position: 'fixed',
      left: 0,
      top: 0
    }}>
      <div style={{
        padding: 'var(--space-5)',
        borderBottom: '1px solid var(--border-medium)',
        display: 'flex',
        alignItems: 'center',
        gap: 'var(--space-3)'
      }}>
        <div style={{
          width: '38px',
          height: '38px',
          borderRadius: 'var(--radius-md)',
          background: 'var(--accent-gradient)',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          flexShrink: 0,
          boxShadow: '0 0 20px var(--accent-glow-strong)'
        }}>
          <span style={{ fontSize: '1.25rem', fontWeight: 700, color: 'var(--text-inverse)' }}>S</span>
        </div>
        <h1 style={{
          fontSize: '1.35rem',
          fontWeight: 700,
          background: 'var(--accent-gradient)',
          WebkitBackgroundClip: 'text',
          WebkitTextFillColor: 'transparent',
        }}>
          S-Mart ERP
        </h1>
      </div>
      <nav style={{ flex: 1, padding: 'var(--space-4) 0', overflowY: 'auto' }}>
        {NAV_ITEMS.map((item) => (
          <NavLink
            key={item.path}
            to={item.path}
            end={item.path === '/'}
            className={({ isActive }) => `nav-link${isActive ? ' active' : ''}`}
          >
            <item.icon size={20} />
            {item.label}
          </NavLink>
        ))}
        {isAdmin && (
          <NavLink
            to="/users"
            className={({ isActive }) => `nav-link${isActive ? ' active' : ''}`}
          >
            <UserCog size={20} />
            Users
          </NavLink>
        )}
      </nav>
      <div style={{
        padding: 'var(--space-4) var(--space-5)',
        borderTop: '1px solid var(--border-medium)'
      }}>
        <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
          Terminal <span style={{ color: 'var(--text-secondary)', fontFamily: 'monospace' }}>SML-01</span>
        </div>
        <div style={{ fontSize: '0.7rem', color: 'var(--text-muted)', marginTop: '2px' }}>
          v1.0 · offline-first
        </div>
      </div>
    </aside>
  );
};
