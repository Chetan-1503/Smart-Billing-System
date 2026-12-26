import React, { useEffect, useRef, useState } from 'react';
import { useLocation } from 'react-router-dom';
import { Bot, X } from 'lucide-react';
import { AIChatPanel } from './AIChatPanel';

export const AIAssistantFloating: React.FC = () => {
  const [open, setOpen] = useState(false);
  const onOwnPage = useLocation().pathname === '/ai-assistant';
  const drawerRef = useRef<HTMLDivElement>(null);
  const fabRef = useRef<HTMLButtonElement>(null);

  // Ctrl+A toggles the assistant (except while typing in text fields,
  // where Ctrl+A keeps its normal "select all" behaviour).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'a') return;
      const target = e.target as HTMLElement | null;
      const tag = target?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target?.isContentEditable) return;
      e.preventDefault();
      setOpen((o) => !o);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setOpen(false); };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onDoc = (e: MouseEvent) => {
      const node = e.target as Node;
      if (drawerRef.current?.contains(node) || fabRef.current?.contains(node)) return;
      setOpen(false);
    };
    document.addEventListener('mousedown', onDoc);
    return () => document.removeEventListener('mousedown', onDoc);
  }, [open]);

  if (onOwnPage) return null;

  return (
    <>
      {open && (
        <div
          ref={drawerRef}
          className="animate-fade-in"
          style={{
            position: 'fixed', right: 20, bottom: 84,
            width: 400, maxWidth: 'calc(100vw - 32px)',
            height: 'min(620px, calc(100vh - 140px))',
            zIndex: 95,
            background: 'var(--bg-surface)',
            borderRadius: 16,
            boxShadow: '0 25px 60px rgba(15,23,42,0.35)',
            overflow: 'hidden',
            display: 'flex', flexDirection: 'column',
          }}
        >
          <div style={{
            display: 'flex', alignItems: 'center', gap: 10,
            padding: '12px 16px', borderBottom: '1px solid var(--border-light)',
            background: 'var(--accent-gradient)', color: '#fff',
          }}>
            <div style={{ width: 30, height: 30, borderRadius: '50%', background: 'rgba(255,255,255,0.2)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
              <Bot size={16} />
            </div>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div style={{ fontWeight: 700, fontSize: '0.92rem', lineHeight: 1.1 }}>S-Mart AI Assistant</div>
              <div style={{ fontSize: '0.68rem', opacity: 0.85, marginTop: 2 }}>Available everywhere · press <b>Ctrl+A</b> to toggle</div>
            </div>
            <button
              className="icon-btn"
              onClick={() => setOpen(false)}
              title="Close (Esc)"
              style={{ color: '#fff', background: 'rgba(255,255,255,0.15)' }}
            >
              <X size={16} />
            </button>
          </div>
          <div style={{ flex: 1, minHeight: 0 }}>
            <AIChatPanel embedded onRequestClose={() => setOpen(false)} />
          </div>
        </div>
      )}

      <button
        ref={fabRef}
        onClick={() => setOpen((o) => !o)}
        title="AI Assistant (Ctrl+A)"
        aria-label="AI Assistant"
        style={{
          position: 'fixed', right: 20, bottom: 20,
          width: 52, height: 52, borderRadius: '50%',
          background: 'var(--accent-gradient)',
          color: '#fff', border: 'none', cursor: 'pointer',
          display: 'flex', alignItems: 'center', justifyContent: 'center',
          boxShadow: '0 8px 24px rgba(15,23,42,0.35)',
          zIndex: 95,
        }}
      >
        <Bot size={22} />
      </button>
    </>
  );
};

export default AIAssistantFloating;