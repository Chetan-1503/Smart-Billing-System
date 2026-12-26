import React, { useState, useRef, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { Send, Bot, User, Loader2, ArrowRight } from 'lucide-react';
import { apiClient } from '../api/client';
import type { AIChatMessage, AIAction } from '../api/types';

const QUICK_ACTIONS = [
  'Show low stock products',
  "Today's sales",
  'Stock of sugar',
  'Show purchase history',
  'List all suppliers',
  'Show expiring products',
];

export const AIChatPanel: React.FC<{ embedded?: boolean; onRequestClose?: () => void }> = ({ embedded, onRequestClose }) => {
  const [messages, setMessages] = useState<AIChatMessage[]>([
    { role: 'assistant', content: 'Hello! I\'m your S-Mart AI assistant. I can help you with:\n\n• **Product queries** — stock levels, prices, barcodes\n• **Sales & purchases** — history, details, returns\n• **Inventory** — low stock, expiring items\n• **Suppliers & customers** — details, transaction history\n• **Reports** — daily sales, profit summary\n• **Actions** — create products, update prices, manage returns\n\nAsk me anything about your shop data!' },
  ]);
  const [input, setInput] = useState('');
  const [loading, setLoading] = useState(false);
  const bottomRef = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  const sendMessage = async (text?: string) => {
    const msg = (text ?? input).trim();
    if (!msg || loading) return;

    const userMsg: AIChatMessage = { role: 'user', content: msg };
    setMessages(prev => [...prev, userMsg]);
    setInput('');
    setLoading(true);

    try {
      const res = await apiClient.post('/ai/chat', { message: msg });
      const data = (res as unknown as { data: { response: string; actions?: unknown[] } }).data;
      const assistantMsg: AIChatMessage = {
        role: 'assistant',
        content: data?.response ?? 'I could not process that request.',
        actions: data?.actions as AIChatMessage['actions'],
      };
      setMessages(prev => [...prev, assistantMsg]);
    } catch (err) {
      setMessages(prev => [...prev, { role: 'assistant', content: `Sorry, I encountered an error: ${err instanceof Error ? err.message : 'Unknown error'}. Make sure the AI service is configured.` }]);
    } finally {
      setLoading(false);
    }
  };

  const runAction = (action: AIAction) => {
    if (!action || action.type !== 'navigate') return;
    const path = action.params?.path;
    if (typeof path === 'string' && path.startsWith('/')) {
      onRequestClose?.();
      navigate(path);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', height: '100%', minHeight: 0 }}>
      {!embedded && (
        <div style={{ marginBottom: 12 }}>
          <h1 style={{ fontSize: '1.5rem', fontWeight: 800, margin: 0 }}>AI Assistant</h1>
          <p style={{ color: 'var(--text-secondary)', fontSize: '0.85rem', marginTop: 2 }}>Ask questions about your shop data or perform actions</p>
        </div>
      )}

      {/* Chat area */}
      <div className="glass-panel" style={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column', padding: 0, overflow: 'hidden' }}>
        <div style={{ flex: 1, overflowY: 'auto', padding: 16 }}>
          {messages.map((msg, i) => (
            <div key={i} style={{ display: 'flex', gap: 10, marginBottom: 16, flexDirection: 'column', alignItems: msg.role === 'user' ? 'flex-end' : 'flex-start' }}>
              <div style={{ display: 'flex', gap: 10, justifyContent: msg.role === 'user' ? 'flex-end' : 'flex-start', maxWidth: '100%' }}>
                {msg.role === 'assistant' && (
                  <div style={{ width: 32, height: 32, borderRadius: '50%', background: 'var(--accent-gradient)', color: '#fff', display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0 }}>
                    <Bot size={16} />
                  </div>
                )}
                <div style={{
                  maxWidth: '75%', padding: '10px 14px', borderRadius: 12,
                  background: msg.role === 'user' ? 'var(--accent-primary)' : 'var(--bg-surface-hover)',
                  color: msg.role === 'user' ? '#fff' : 'var(--text-primary)',
                  fontSize: '0.9rem', lineHeight: 1.5, whiteSpace: 'pre-wrap',
                }}>
                  {msg.content.split('\n').map((line, j) => {
                    const parts = line.split(/\*\*(.*?)\*\*/g);
                    return (
                      <React.Fragment key={j}>
                        {parts.map((part, k) => k % 2 === 1 ? <strong key={k}>{part}</strong> : part)}
                        {j < msg.content.split('\n').length - 1 && <br />}
                      </React.Fragment>
                    );
                  })}
                </div>
                {msg.role === 'user' && (
                  <div style={{ width: 32, height: 32, borderRadius: '50%', background: 'var(--bg-surface-hover)', display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0 }}>
                    <User size={16} />
                  </div>
                )}
              </div>
              {msg.role === 'assistant' && msg.actions && msg.actions.length > 0 && (
                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginLeft: 42 }}>
                  {msg.actions.map((action, k) => (
                    <button
                      key={k}
                      className={action.dangerous ? 'btn btn-danger' : 'btn btn-secondary'}
                      style={{ fontSize: '0.78rem', padding: '5px 11px', display: 'inline-flex', alignItems: 'center', gap: 5 }}
                      disabled={action.type !== 'navigate'}
                      onClick={() => runAction(action)}
                      title={action.type === 'navigate' ? 'Open this feature' : action.type}
                    >
                      {action.label}
                      {action.type === 'navigate' && <ArrowRight size={12} />}
                    </button>
                  ))}
                </div>
              )}
            </div>
          ))}
          {loading && (
            <div style={{ display: 'flex', gap: 10, marginBottom: 16 }}>
              <div style={{ width: 32, height: 32, borderRadius: '50%', background: 'var(--accent-gradient)', color: '#fff', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
                <Bot size={16} />
              </div>
              <div style={{ padding: '12px 16px', borderRadius: 12, background: 'var(--bg-surface-hover)' }}>
                <Loader2 size={16} style={{ animation: 'spin 1s linear infinite' }} />
              </div>
            </div>
          )}
          <div ref={bottomRef} />
        </div>

        {/* Quick actions */}
        {messages.length <= 1 && (
          <div style={{ padding: '0 16px 12px', display: 'flex', gap: 6, flexWrap: 'wrap' }}>
            {QUICK_ACTIONS.map(action => (
              <button key={action} className="btn btn-secondary" style={{ fontSize: '0.8rem', padding: '6px 12px' }} onClick={() => sendMessage(action)}>
                {action}
              </button>
            ))}
          </div>
        )}

        {/* Input */}
        <div style={{ padding: 12, borderTop: '1px solid var(--border-light)', display: 'flex', gap: 8 }}>
          <input
            className="input-field"
            style={{ flex: 1, height: 44 }}
            placeholder="Ask about products, sales, stock, suppliers..."
            value={input}
            onChange={e => setInput(e.target.value)}
            onKeyDown={e => e.key === 'Enter' && !e.shiftKey && sendMessage()}
            disabled={loading}
          />
          <button className="btn btn-primary" style={{ padding: '0 18px' }} disabled={loading || !input.trim()} onClick={() => sendMessage()}>
            <Send size={16} />
          </button>
        </div>
      </div>
    </div>
  );
};

export default AIChatPanel;
