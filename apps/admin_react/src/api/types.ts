/* ─── API Response Wrapper ─── */

export interface ApiResponse<T> {
  success: boolean;
  data: T;
  count?: number;
  message?: string;
  error?: { type: string; message: string };
}

/* ─── Auth ─── */

export interface TokenResponse {
  access_token: string;
  refresh_token: string;
  token_type: string;
  expires_at: string;
  role: string;
  username: string;
}

export interface LoginRequest {
  username: string;
  password: string;
}

/* ─── Users ─── */

export interface User {
  id: string;
  username: string;
  full_name: string | null;
  email: string | null;
  phone: string | null;
  role: string;
  store_id: string | null;
  is_active: boolean;
  created_at: string;
}

/* ─── Products ─── */

export interface Product {
  id: string;
  sku: string;
  barcode: string | null;
  name: string;
  mrp: number;
  cost_price: number;
  selling_price: number;
  gst_rate: number;
  stock_quantity: number;
  is_weighted: boolean;
  quantity_precision: number;
  min_stock_level: number;
  hsn_code: string | null;
  category_id: string | null;
  is_active: boolean;
  created_at: string;
}

export interface CreateProductRequest {
  sku: string;
  name: string;
  mrp: number;
  cost_price: number;
  barcode?: string;
  selling_price?: number;
  gst_rate?: number;
  stock_quantity?: number;
  is_weighted?: boolean;
  quantity_precision?: number;
  min_stock_level?: number;
  hsn_code?: string;
  category_id?: string;
}

export interface UpdateProductRequest {
  name?: string;
  mrp?: number;
  cost_price?: number;
  selling_price?: number;
  barcode?: string;
  gst_rate?: number;
  is_active?: boolean;
  is_weighted?: boolean;
  quantity_precision?: number;
  min_stock_level?: number;
  hsn_code?: string;
  category_id?: string;
}

/* ─── Sales / Billing ─── */

export interface Sale {
  id: string;
  bill_no: string;
  counter_id: string;
  cashier_id: string;
  customer_name: string | null;
  customer_phone: string | null;
  customer_id: string | null;
  subtotal: number;
  tax_amount: number;
  discount_amount: number;
  grand_total: number;
  payment_method?: string | null;
  payment_status: string;
  return_status: string;
  created_at: string;
}

export interface SaleItem {
  id: string;
  sale_id: string;
  product_id?: string | null;
  sku: string;
  product_name: string;
  quantity: number;
  unit_price: number;
  discount_amount: number;
  gst_rate: number;
  line_total: number;
}

export interface SaleResponse {
  sale: Sale;
  items: SaleItem[];
}

/* ─── Payments ─── */

export interface Payment {
  id: string;
  sale_id: string;
  amount: number;
  payment_method: string;
  status: string;
  created_at: string;
}

/* ─── Inventory ─── */

export interface InventoryStock {
  product_id: string;
  sku: string;
  name: string;
  stock_quantity: number;
  min_stock_level: number;
  stock_status: string;
}

/* ─── Purchases ─── */

export interface Purchase {
  id: string;
  purchase_no: string;
  supplier_id: string;
  store_id: string;
  status: string;
  subtotal: number;
  tax_amount: number;
  discount_amount: number;
  grand_total: number;
  created_at: string;
}

export interface PurchaseItem {
  id: string;
  purchase_id: string;
  product_id: string;
  quantity_ordered: number;
  quantity_received: number;
  unit_cost: number;
  line_total: number;
}

export interface PurchaseResponse {
  purchase: Purchase;
  items: PurchaseItem[];
}

/* ─── Suppliers ─── */

export interface Supplier {
  id: string;
  code: string;
  name: string;
  contact_person: string | null;
  phone: string | null;
  email: string | null;
  address: string | null;
  gstin: string | null;
  outstanding_amount: number;
  is_active: boolean;
  created_at: string;
}

export interface SupplierPayment {
  id: string;
  supplier_id: string;
  purchase_id: string | null;
  payment_no: string;
  amount: number;
  payment_method: string;
  reference: string | null;
  paid_at: string;
}

/* ─── Customers ─── */

export interface Customer {
  id: string;
  code: string | null;
  name: string;
  phone: string | null;
  email: string | null;
  address: string | null;
  gstin: string | null;
  loyalty_points: number;
  total_purchases: number;
  balance: number;
  credit_limit: number | null;
  is_active: boolean;
  created_at: string;
}

export interface CustomerTransaction {
  id: string;
  customer_id: string;
  transaction_type: string;
  amount: number;
  balance_after: number;
  reference_type: string | null;
  reference_id: string | null;
  notes: string | null;
  created_at: string;
}

/* ─── Returns ─── */

export interface ReturnRecord {
  id: string;
  return_no: string;
  original_sale_id: string;
  customer_id: string | null;
  return_type: string;
  grand_total: number;
  refund_method: string | null;
  reason: string | null;
  created_at: string;
}

/* ─── Expenses ─── */

export interface Expense {
  id: string;
  store_id: string | null;
  category: string;
  description: string;
  amount: number;
  expense_date: string;
  payment_method: string | null;
  receipt_reference: string | null;
  recorded_by: string | null;
  created_at: string;
}

export interface CategoryTotal {
  category: string;
  entry_count: number;
  total: number;
}

/* ─── Stock Counts ─── */

export type StockCountStatus = 'OPEN' | 'COMPLETED' | 'CANCELLED';

export interface StockCountSession {
  id: string;
  store_id: string | null;
  status: StockCountStatus;
  category_filter: string | null;
  notes: string | null;
  started_by: string | null;
  completed_by: string | null;
  started_at: string;
  completed_at: string | null;
}

export interface CountSessionSummary extends StockCountSession {
  items_total: number;
  items_counted: number;
  variance_units: number;
  variance_value: number;
}

export interface StockCountItem {
  id: string;
  count_id: string;
  product_id: string;
  sku: string;
  name: string;
  category: string | null;
  expected_quantity: number;
  counted_quantity: number | null;
}

/* ─── Product history ─── */

export interface HistoryLedgerRow {
  id: string;
  transaction_type: string;
  reference_type: string | null;
  reference_id: string | null;
  quantity_change: number;
  quantity_before: number;
  quantity_after: number;
  created_at: string;
}

export interface HistorySaleRow {
  sale_id: string;
  quantity: number;
  unit_price: number;
  line_total: number;
  created_at: string;
}

export interface ProductHistory {
  ledger: HistoryLedgerRow[];
  sales: HistorySaleRow[];
}

/* ─── Analytics ─── */

export interface VelocityRow {
  product_id: string;
  sku: string;
  name: string;
  category: string | null;
  stock_quantity: number;
  units_30d: number;
  avg_daily_units: number;
  velocity: 'FAST' | 'MEDIUM' | 'SLOW' | 'DEAD';
}

export interface ReorderRow {
  product_id: string;
  sku: string;
  name: string;
  category: string | null;
  stock_quantity: number;
  avg_daily_units: number;
  days_of_cover: number | null;
  suggested_order_qty: number;
  velocity: 'FAST' | 'MEDIUM' | 'SLOW' | 'DEAD';
}

/* ─── Reports ─── */

export interface DailySalesRow {
  sale_date: string;
  total_bills: number;
  total_revenue: number;
  total_discounts: number;
  total_tax: number;
  avg_bill_value: number;
}

export interface InventoryReportRow {
  product_id: string;
  sku: string;
  name: string;
  category: string | null;
  stock_quantity: number;
  min_stock_level: number;
  stock_status: string;
}

export interface ExpiryReportRow {
  product_id: string;
  name: string;
  sku: string;
  batch_no: string;
  expiry_date: string;
  quantity_on_hand: number;
  mrp: number;
  days_left: number;
}

export interface ProfitReportRow {
  period: string;
  gross_revenue: number;
  total_discounts: number;
  total_tax: number;
  net_revenue: number;
  cost_of_goods: number;
  gross_profit: number;
  operating_expenses: number;
  net_profit: number;
}

export interface GstReportRow {
  gst_rate: number;
  hsn_code: string;
  quantity: number;
  taxable_value: number;
  cgst: number;
  sgst: number;
  total_tax: number;
  invoice_value: number;
}

/* ─── Audit ─── */

export interface AuditLog {
  id: string;
  user_id: string | null;
  username: string | null;
  action: string;
  entity_type: string;
  entity_id: string | null;
  old_value: unknown;
  new_value: unknown;
  created_at: string;
}

/* ─── Sync ─── */

export interface SyncStatus {
  pending: number;
  processed: number;
  failed: number;
}

/* ─── Master Data ─── */

export interface Category {
  id: string;
  name: string;
  parent_id: string | null;
  description: string | null;
  is_active: boolean;
  created_at: string;
}

export interface Brand {
  id: string;
  name: string;
  description: string | null;
  is_active: boolean;
  created_at: string;
}

export interface Unit {
  id: string;
  name: string;
  abbreviation: string;
  created_at: string;
}

export interface Tax {
  id: string;
  name: string;
  hsn_code: string | null;
  cgst_rate: number;
  sgst_rate: number;
  igst_rate: number;
  cess_rate: number;
  is_active: boolean;
  created_at: string;
}

/* ─── Product Barcodes ─── */

export interface ProductBarcode {
  id: string;
  product_id: string;
  barcode: string;
  barcode_type: string;
  is_primary: boolean;
  created_at: string;
}

/* ─── Purchase Returns ─── */

export interface PurchaseReturn {
  id: string;
  return_no: string;
  purchase_id: string;
  supplier_id: string;
  return_type: string;
  grand_total: number;
  reason: string | null;
  processed_by: string | null;
  created_at: string;
}

export interface PurchaseReturnItem {
  id: string;
  purchase_return_id: string;
  purchase_item_id: string | null;
  product_id: string;
  quantity: number;
  unit_cost: number;
  line_total: number;
  reason: string | null;
}

export interface PurchaseReturnResponse {
  purchase_return: PurchaseReturn;
  items: PurchaseReturnItem[];
}

/* ─── Sales Return ─── */

export interface SalesReturn {
  id: string;
  return_no: string;
  original_sale_id: string;
  customer_id: string | null;
  return_type: string;
  grand_total: number;
  refund_method: string | null;
  reason: string | null;
  created_at: string;
}

export interface SalesReturnItem {
  id: string;
  return_id: string;
  product_id: string;
  quantity: number;
  unit_price: number;
  line_total: number;
  reason: string | null;
}

export interface SalesReturnResponse {
  return_record: SalesReturn;
  items: SalesReturnItem[];
}

/* ─── AI Assistant ─── */

export interface AIChatMessage {
  role: 'user' | 'assistant';
  content: string;
  actions?: AIAction[];
}

export interface AIAction {
  type: string;
  label: string;
  params: Record<string, unknown>;
  dangerous?: boolean;
}

/* ─── Registers / Cash Reconciliation ─── */

export type RegisterStatus = 'OPEN' | 'CLOSED' | 'RECONCILED';

export interface RegisterSession {
  id: string;
  session_no: string;
  store_id: string | null;
  terminal_id: string | null;
  cashier_id: string | null;
  opened_at: string;
  opening_cash: number;
  closed_at: string | null;
  closing_cash: number | null;
  expected_cash: number | null;
  variance: number | null;
  status: RegisterStatus;
  opened_by: string | null;
  closed_by: string | null;
  reconciled_by: string | null;
  reconciled_at: string | null;
  notes: string | null;
}

export interface ExpectedBreakdown {
  opening_cash: number;
  cash_sales: number;
  cash_refunds: number;
  cash_expenses: number;
  cash_supplier_payments: number;
  cash_collections: number;
  net_cash_movements: number;
  expected_cash: number;
  counted_cash: number;
  variance: number;
}

export interface RegisterDetail {
  session: RegisterSession;
  breakdown: ExpectedBreakdown;
  movements: CashMovement[];
}

export interface CashMovement {
  id: string;
  session_id: string;
  movement_type: 'CASH_IN' | 'CASH_OUT' | 'WITHDRAWAL' | 'EXPENSE' | 'SUPPLIER_PAYMENT' | 'REFUND' | 'OTHER_IN' | 'OTHER_OUT';
  amount: number;
  reference_type: string | null;
  reference_id: string | null;
  note: string | null;
  created_by: string | null;
  created_at: string;
}

/* ─── Inventory movement ledger & batches ─── */

export interface LedgerReportRow {
  id: string;
  created_at: string;
  transaction_type: string;
  reference_type: string;
  reference_id: string;
  product_id: string | null;
  sku: string;
  product_name: string;
  batch_no: string | null;
  quantity_change: number;
  quantity_before: number;
  quantity_after: number;
  performed_by: string | null;
}

export interface BatchReportRow {
  batch_id: string;
  product_id: string;
  sku: string;
  product_name: string;
  batch_no: string;
  quantity_on_hand: number;
  cost_price: number | null;
  mrp: number | null;
  expiry_date: string | null;
  days_to_expiry: number | null;
  batch_status: 'VALID' | 'EXPIRING_SOON' | 'EXPIRED' | 'EMPTY';
}

/* ─── Supplier ledger ─── */

export interface SupplierTransaction {
  id: string;
  supplier_id: string;
  transaction_type: 'PURCHASE' | 'PAYMENT' | 'PURCHASE_RETURN';
  amount: number;
  balance_after: number;
  reference_type: string | null;
  reference_id: string | null;
  created_by: string | null;
  created_at: string;
}

/* ─── Sync diagnostics ─── */

export interface SyncLogEntry {
  id: string;
  event_type: string;
  device_id: string;
  aggregate_type: string;
  aggregate_id: string;
  occurred_at: string;
  status: 'pending' | 'processed' | 'failed';
  error_detail: string | null;
  retry_count: number;
  processed_at: string | null;
}
