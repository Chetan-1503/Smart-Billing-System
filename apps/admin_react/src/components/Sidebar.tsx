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
      <div style={{ padding: 'var(--space-5)', borderBottom: '1px solid var(--border-medium)' }}>
        <h1 style={{ 
          fontSize: '1.5rem', 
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
            style={({ isActive }) => ({
              display: 'flex',
              alignItems: 'center',
              gap: 'var(--space-3)',
              padding: 'var(--space-3) var(--space-5)',
              textDecoration: 'none',
              color: isActive ? 'var(--accent-primary)' : 'var(--text-secondary)',
              backgroundColor: isActive ? 'var(--bg-surface-hover)' : 'transparent',
              borderRight: isActive ? '3px solid var(--accent-primary)' : '3px solid transparent',
              transition: 'all 0.2s',
              fontWeight: isActive ? 600 : 400,
            })}
          >
            <item.icon size={20} />
            {item.label}
          </NavLink>
        ))}
        {isAdmin && (
          <NavLink
            to="/users"
            style={({ isActive }) => ({
              display: 'flex',
              alignItems: 'center',
              gap: 'var(--space-3)',
              padding: 'var(--space-3) var(--space-5)',
              textDecoration: 'none',
              color: isActive ? 'var(--accent-primary)' : 'var(--text-secondary)',
              backgroundColor: isActive ? 'var(--bg-surface-hover)' : 'transparent',
              borderRight: isActive ? '3px solid var(--accent-primary)' : '3px solid transparent',
              transition: 'all 0.2s',
              fontWeight: isActive ? 600 : 400,
            })}
          >
            <UserCog size={20} />
            Users
          </NavLink>
        )}
      </nav>
    </aside>
  );
};
