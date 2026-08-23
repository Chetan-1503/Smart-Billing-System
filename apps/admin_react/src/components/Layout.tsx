<<<<<<< HEAD
import React, { useState } from 'react';
import { Outlet } from 'react-router-dom';
import { Sidebar } from './Sidebar';
import { useAuth } from '../context/AuthContext';
import { useTheme } from '../context/ThemeContext';
import { LogOut, Moon, Sun, Palette, Check } from 'lucide-react';
import { ACCENTS } from '../context/ThemeContext';

export const Layout: React.FC = () => {
  const { user, logout } = useAuth();
  const { mode, toggleMode, accent, setAccentByName } = useTheme();
  const [pickerOpen, setPickerOpen] = useState(false);

  return (
    <div style={{ display: 'flex', minHeight: '100vh', backgroundColor: 'var(--bg-base)' }}>
      <Sidebar />
      <div style={{ flex: 1, marginLeft: '250px', display: 'flex', flexDirection: 'column' }}>
        <header style={{
          height: '64px',
          backgroundColor: 'var(--bg-surface)',
          borderBottom: '1px solid var(--border-medium)',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          padding: '0 var(--space-6)',
          position: 'sticky',
          top: 0,
          zIndex: 10,
          transition: 'background-color 0.25s ease'
        }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--space-2)' }}>
            <span style={{
              width: '8px',
              height: '8px',
              borderRadius: '50%',
              backgroundColor: 'var(--status-success)',
              boxShadow: '0 0 10px var(--accent-glow-strong)'
            }} />
            <span style={{ fontSize: '0.85rem', color: 'var(--text-secondary)' }}>
              {new Date().toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'short', year: 'numeric' })}
            </span>
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--space-3)', position: 'relative' }}>
            <button
              className="icon-btn"
              onClick={toggleMode}
              title={mode === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
            >
              {mode === 'dark' ? <Sun size={20} /> : <Moon size={20} />}
            </button>
            <button
              className="icon-btn"
              onClick={() => setPickerOpen((o) => !o)}
              title="Accent color"
            >
              <Palette size={20} />
            </button>
            <div style={{ textAlign: 'right' }}>
              <div style={{ fontSize: '0.875rem', fontWeight: 600, color: 'var(--text-primary)' }}>
                {user?.user_id}
              </div>
              <div style={{
                fontSize: '0.75rem',
                color: 'var(--accent-primary)',
                backgroundColor: 'var(--accent-glow)',
                padding: '2px 8px',
                borderRadius: 'var(--radius-full)',
                display: 'inline-block',
                marginTop: '2px'
              }}>
                {user?.role}
              </div>
            </div>
            <button
              className="icon-btn"
              onClick={logout}
              onMouseEnter={(e) => e.currentTarget.style.color = 'var(--status-error)'}
              onMouseLeave={(e) => e.currentTarget.style.color = ''}
              title="Logout"
            >
              <LogOut size={20} />
            </button>

            {pickerOpen && (
              <>
                <div
                  style={{ position: 'fixed', inset: 0, zIndex: 40 }}
                  onClick={() => setPickerOpen(false)}
                />
                <div className="theme-popover animate-fade-in" style={{ zIndex: 50 }}>
                  <h3>Accent Color</h3>
                  <div className="swatch-row">
                    {ACCENTS.map((preset) => (
                      <button
                        key={preset.name}
                        className={`swatch${preset.name === accent.name ? ' active' : ''}`}
                        style={{
                          background: `linear-gradient(135deg, ${preset.primary}, ${preset.secondary})`,
                        }}
                        onClick={() => {
                          setAccentByName(preset.name);
                          setPickerOpen(false);
                        }}
                        title={preset.label}
                      >
                        {preset.name === accent.name && (
                          <span className="swatch-check">
                            <Check size={16} color="var(--text-inverse)" strokeWidth={3} />
                          </span>
                        )}
                      </button>
                    ))}
                  </div>
                  <div style={{
                    marginTop: 'var(--space-3)',
                    fontSize: '0.7rem',
                    color: 'var(--text-muted)'
                  }}>
                    Saved automatically on this device.
                  </div>
                </div>
              </>
            )}
          </div>
        </header>
        <main style={{ padding: 'var(--space-6)', flex: 1, overflowY: 'auto' }}>
          <Outlet />
        </main>
      </div>
=======
import React, { useEffect, useState } from 'react';
import { Outlet } from 'react-router-dom';
import { TopNav } from './TopNav';
import { CommandPalette } from './CommandPalette';

export const Layout: React.FC = () => {
  const [paletteOpen, setPaletteOpen] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((o) => !o);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <div style={{ minHeight: '100vh', backgroundColor: 'var(--bg-base)' }}>
      <TopNav onOpenPalette={() => setPaletteOpen(true)} />
      <main style={{ padding: '72px 16px 16px' }}>
        <Outlet />
      </main>
      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} />
>>>>>>> version-2
    </div>
  );
};
