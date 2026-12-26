import { API_BASE_URL, apiClient } from './client';

export interface LiveEvent {
  event: string;
  payload: Record<string, unknown>;
}

/** Which data goes stale after each event. Prefixes match API endpoints. */
const STALE_AFTER: Record<string, string[]> = {
  SALE_CREATED: ['/sales', '/reports', '/registers', '/customers', '/analytics'],
  SALE_CANCELLED: ['/sales', '/reports', '/registers', '/customers', '/analytics'],
  RETURN_CREATED: ['/sales', '/returns', '/reports', '/registers', '/customers'],
  STOCK_UPDATED: ['/products', '/inventory', '/reports/inventory', '/reports/batches', '/reports/expiry', '/reports/ledger'],
  PRODUCT_UPDATED: ['/products', '/inventory', '/reports/inventory'],
  PURCHASE_CREATED: ['/purchases'],
  PURCHASE_RECEIVED: ['/purchases', '/suppliers', '/reports'],
  PURCHASE_RETURN_CREATED: ['/purchase-returns', '/suppliers', '/reports'],
};

export const makesStale = (event: string, endpoint: string): boolean =>
  (STALE_AFTER[event] ?? []).some((prefix) => endpoint.startsWith(prefix));

const RETRY_MS = 4000;

/** One WebSocket per tab, shared by every page. */
class LiveConnection {
  private socket: WebSocket | null = null;
  private retry: ReturnType<typeof setTimeout> | undefined;
  private wanted = false;
  private connected = false;
  private readonly listeners = new Set<(event: LiveEvent) => void>();
  private readonly statusListeners = new Set<() => void>();

  start() {
    this.wanted = true;
    if (!this.socket) this.open();
  }

  stop() {
    this.wanted = false;
    clearTimeout(this.retry);
    this.socket?.close();
    this.socket = null;
    this.setConnected(false);
  }

  subscribe = (listener: (event: LiveEvent) => void) => {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };

  subscribeStatus = (listener: () => void) => {
    this.statusListeners.add(listener);
    return () => { this.statusListeners.delete(listener); };
  };

  isConnected = () => this.connected;

  private open() {
    const token = localStorage.getItem('access_token');
    if (!token) return;
    // Browsers cannot set headers on a WebSocket; the token travels as a
    // sub-protocol so it never lands in a URL or an access log.
    const socket = new WebSocket(`${API_BASE_URL.replace(/^http/, 'ws')}/ws`, ['bearer', token]);
    this.socket = socket;
    socket.onopen = () => this.setConnected(true);
    socket.onmessage = (message) => {
      const event = JSON.parse(String(message.data)) as LiveEvent;
      this.listeners.forEach((listener) => listener(event));
    };
    socket.onclose = () => {
      if (this.socket !== socket) return;
      this.socket = null;
      this.setConnected(false);
      if (this.wanted) this.retry = setTimeout(() => void this.reopen(), RETRY_MS);
    };
  }

  /** The token may have expired: an ordinary request first renews it. */
  private async reopen() {
    try {
      await apiClient.get('/auth/me');
      if (this.wanted && !this.socket) this.open();
    } catch {
      if (this.wanted) this.retry = setTimeout(() => void this.reopen(), RETRY_MS);
    }
  }

  private setConnected(connected: boolean) {
    this.connected = connected;
    this.statusListeners.forEach((listener) => listener());
  }
}

export const live = new LiveConnection();
