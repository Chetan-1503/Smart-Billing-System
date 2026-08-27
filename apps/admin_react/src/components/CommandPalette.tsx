import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Search, Package, Settings, BookOpen, LayoutDashboard, ShoppingCart, Zap,
  Boxes, Truck, Receipt, Users, TrendingUp, LineChart, UserCog, Activity,
  DatabaseBackup, Moon, Sun, LogOut, CornerDownLeft, RotateCcw, Tag, Ruler, Barcode, Bot, ReceiptText,
} from 'lucide-react';
import { useAuth } from '../context/AuthContext';
import { useTheme } from '../context/ThemeContext';
import { apiClient } from '../api/client';
import type { Product } from '../api/types';

interface PaletteItem {
  id: string;
  label: string;
  hint?: string;
  icon: React.ElementType;
  group: string;
  action: () => void;
}

const GROUP_ORDER = [
  'NAVIGATION',
  'ACTIONS & SHORTCUTS',
  'INVENTORY ITEMS',
  'SETTINGS & HARDWARE',
];

const NAV_ITEMS = [
  { to: '/', label: 'Dashboard', icon: LayoutDashboard },
  { to: '/pos', label: 'POS Billing', icon: Zap },
  { to: '/sales', label: 'Sales', icon: ShoppingCart },
  { to: '/sales-returns', label: 'Sales Returns', icon: RotateCcw },
  { to: '/products', label: 'Products', icon: Package },
  { to: '/barcodes', label: 'Barcode Management', icon: Barcode },
  { to: '/categories', label: 'Categories', icon: Tag },
  { to: '/brands', label: 'Brands', icon: ReceiptText },
  { to: '/units', label: 'Units', icon: Ruler },
  { to: '/tax-config', label: 'Tax Configuration', icon: Receipt },
  { to: '/inventory', label: 'Inventory', icon: Boxes },
  { to: '/purchases', label: 'Purchases', icon: Truck },
  { to: '/purchase-returns', label: 'Purchase Returns', icon: RotateCcw },
  { to: '/expenses', label: 'Expenses', icon: Receipt },
  { to: '/partners', label: 'Partners', icon: Users },
  { to: '/insights', label: 'Sales Insights', icon: TrendingUp },
  { to: '/pl', label: 'Profit & Loss', icon: LineChart },
  { to: '/ai-assistant', label: 'AI Assistant', icon: Bot },
  { to: '/settings', label: 'Settings', icon: Settings },
];
const ADMIN_ITEMS = [
  { to: '/users', label: 'Users & Roles', icon: UserCog },
  { to: '/audit', label: 'Audit Logs', icon: Activity },
  { to: '/backups', label: 'Backups', icon: DatabaseBackup },
];

export const CommandPalette: React.FC<{ open: boolean; onClose: () => void }> = ({ open, onClose }) => {
  const navigate = useNavigate();
  const { logout, user } = useAuth();
  const { mode, toggleMode } = useTheme();
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);
  const [products, setProducts] = useState<Product[]>([]);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open) {
      setQuery('');
      setCursor(0);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [open]);

  useEffect(() => {
    if (!open || products.length > 0) return;
    apiClient.get<Product[]>('/products')
      .then((r) => { if (r.success) setProducts(r.data ?? []); })
      .catch(() => { /* palette still works without catalog */ });
  }, [open, products.length]);

  const go = useCallback((to: string) => { onClose(); navigate(to); }, [navigate, onClose]);

  const items = useMemo<PaletteItem[]>(() => {
    const all: PaletteItem[] = [];

    for (const n of NAV_ITEMS) {
      all.push({ id: `nav-${n.to}`, label: n.label, group: 'NAVIGATION', icon: n.icon, action: () => go(n.to) });
    }
    if (user?.role === 'OWNER' || user?.role === 'ADMIN') {
      for (const n of ADMIN_ITEMS) {
        all.push({ id: `nav-${n.to}`, label: n.label, group: 'NAVIGATION', icon: n.icon, action: () => go(n.to) });
      }
    }

    all.push(
      {
        id: 'act-theme',
        label: mode === 'dark' ? 'Switch to light mode' : 'Switch to dark mode',
        hint: 'Theme',
        group: 'ACTIONS & SHORTCUTS',
        icon: mode === 'dark' ? Sun : Moon,
        action: () => { toggleMode(); onClose(); },
      },
      {
        id: 'act-logout',
        label: 'Log out',
        group: 'ACTIONS & SHORTCUTS',
        icon: LogOut,
        action: () => { onClose(); logout(); },
      },
    );

    const q = query.trim().toLowerCase();
    if (q.length >= 2) {
      for (const p of products) {
        const hay = `${p.name} ${p.sku} ${p.barcode ?? ''}`.toLowerCase();
        if (!hay.includes(q)) continue;
        all.push({
          id: `prod-${p.id}`,
          label: p.name,
          hint: `${p.sku} · ₹${p.selling_price.toFixed(2)} · ${p.stock_quantity} in stock`,
          group: 'INVENTORY ITEMS',
          icon: Package,
          action: () => go(`/products?q=${encodeURIComponent(p.sku)}`),
        });
        if (all.filter((i) => i.group === 'INVENTORY ITEMS').length >= 8) break;
      }
    }

    all.push(
      { id: 'set-appearance', label: 'Appearance — theme & accent color', group: 'SETTINGS & HARDWARE', icon: Settings, action: () => go('/settings') },
      { id: 'set-hardware', label: 'Hardware & Peripherals — printer setup guide', group: 'SETTINGS & HARDWARE', icon: BookOpen, action: () => go('/settings') },
    );

    const ql = query.trim().toLowerCase();
    return ql
      ? all.filter((i) =>
          i.group === 'INVENTORY ITEMS' ||
          i.label.toLowerCase().includes(ql) ||
          i.group.toLowerCase().includes(ql))
      : all.filter((i) => i.group !== 'INVENTORY ITEMS');
  }, [query, products, user?.role, mode, go, toggleMode, onClose, logout]);

  const grouped = useMemo(() => {
    const map = new Map<string, PaletteItem[]>();
    for (const g of GROUP_ORDER) map.set(g, []);
    for (const item of items) map.get(item.group)?.push(item);
    return map;
  }, [items]);

  const flat = useMemo(() => [...items], [items]);

  useEffect(() => { setCursor(0); }, [query]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { e.preventDefault(); onClose(); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); setCursor((c) => Math.min(c + 1, flat.length - 1)); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); setCursor((c) => Math.max(c - 1, 0)); }
      else if (e.key === 'Enter') {
        e.preventDefault();
        flat[cursor]?.action();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [open, flat, cursor, onClose]);

  useEffect(() => {
    listRef.current?.querySelector('[data-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [cursor]);

  if (!open) return null;

  let runningIndex = -1;

  return (
    <div
      onClick={onClose}
      style={{
        position: 'fixed', inset: 0, zIndex: 100,
        background: 'rgba(15, 23, 42, 0.5)',
        backdropFilter: 'blur(3px)',
        display: 'flex', justifyContent: 'center', alignItems: 'flex-start',
        paddingTop: 80,
      }}
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="animate-fade-in"
        style={{
          width: '100%', maxWidth: 680,
          backgroundColor: 'var(--bg-surface)',
          borderRadius: 14,
          boxShadow: '0 25px 60px rgba(15,23,42,0.35)',
          overflow: 'hidden',
        }}
      >
        {/* Input */}
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '16px 18px', borderBottom: '1px solid var(--border-light)' }}>
          <Search size={20} color="var(--text-muted)" />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search pages, actions, inventory items…"
            style={{
              flex: 1, border: 'none', outline: 'none', background: 'transparent',
              fontSize: '1.05rem', color: 'var(--text-primary)', fontFamily: 'inherit',
            }}
          />
          <span style={{
            fontFamily: 'monospace', fontSize: '0.66rem', fontWeight: 700,
            border: '1px solid var(--border-light)', borderRadius: 6,
            padding: '3px 7px', color: 'var(--text-muted)',
          }}>
            ESC
          </span>
        </div>

        {/* Results */}
        <div ref={listRef} style={{ maxHeight: 420, overflowY: 'auto', padding: '8px' }}>
          {flat.length === 0 && (
            <div style={{ padding: '28px', textAlign: 'center', color: 'var(--text-muted)', fontSize: '0.88rem' }}>
              No matches for “{query}”.
            </div>
          )}

          {GROUP_ORDER.map((group) => {
            const rows = grouped.get(group) ?? [];
            if (rows.length === 0) return null;
            return (
              <div key={group} style={{ marginBottom: 4 }}>
                <div style={{
                  fontSize: '0.64rem', fontWeight: 700, letterSpacing: '0.09em',
                  color: 'var(--text-muted)', padding: '10px 12px 5px',
                }}>
                  {group}
                </div>
                {rows.map((item) => {
                  runningIndex += 1;
                  const selected = runningIndex === cursor;
                  const idx = runningIndex;
                  return (
                    <button
                      key={item.id}
                      data-selected={selected}
                      onMouseEnter={() => setCursor(idx)}
                      onClick={item.action}
                      style={{
                        display: 'flex', alignItems: 'center', gap: 11,
                        width: '100%', textAlign: 'left',
                        border: 'none', cursor: 'pointer', fontFamily: 'inherit',
                        background: selected ? '#f1f5f9' : 'transparent',
                        borderLeft: selected ? '4px solid var(--accent-primary)' : '4px solid transparent',
                        borderRadius: 8,
                        padding: '9px 10px',
                      }}
                    >
                      <item.icon size={16} color={selected ? 'var(--accent-primary)' : 'var(--text-muted)'} />
                      <span style={{ fontSize: '0.88rem', fontWeight: 500, color: 'var(--text-primary)' }}>
                        {item.label}
                      </span>
                      {item.hint && (
                        <span className="tnum" style={{ marginLeft: 'auto', fontSize: '0.72rem', color: 'var(--text-muted)' }}>
                          {item.hint}
                        </span>
                      )}
                      {selected && <CornerDownLeft size={13} color="var(--text-muted)" />}
                    </button>
                  );
                })}
              </div>
            );
          })}
        </div>

        {/* Footer */}
        <div style={{
          display: 'flex', gap: 14, alignItems: 'center',
          borderTop: '1px solid var(--border-light)',
          padding: '8px 16px', fontSize: '0.68rem', color: 'var(--text-muted)',
        }}>
          <span>↑↓ navigate</span>
          <span>↵ select</span>
          <span>esc close</span>
          <span style={{ marginLeft: 'auto' }}>S MART · Store #1</span>
        </div>
      </div>
    </div>
  );
};
