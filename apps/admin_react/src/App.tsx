import React, { Suspense, lazy } from 'react';
import { BrowserRouter, Routes, Route, Navigate } from 'react-router-dom';
import { AuthProvider, useAuth } from './context/AuthContext';
import { Layout } from './components/Layout';
import { LoginPage } from './pages/LoginPage';

// Page-level code splitting: only the shell + login ship in the initial bundle.
// Charts (recharts) and admin tooling load on demand per route.
const DashboardPage = lazy(() => import('./pages/DashboardPage').then((m) => ({ default: m.DashboardPage })));
const PosPage = lazy(() => import('./pages/PosPage').then((m) => ({ default: m.PosPage })));
const SalesPage = lazy(() => import('./pages/SalesPage').then((m) => ({ default: m.SalesPage })));
const ProductsPage = lazy(() => import('./pages/ProductsPage').then((m) => ({ default: m.ProductsPage })));
const InventoryPage = lazy(() => import('./pages/InventoryPage').then((m) => ({ default: m.InventoryPage })));
const PurchasesPage = lazy(() => import('./pages/PurchasesPage').then((m) => ({ default: m.PurchasesPage })));
const ExpensesPage = lazy(() => import('./pages/ExpensesPage').then((m) => ({ default: m.ExpensesPage })));
const PartnersPage = lazy(() => import('./pages/PartnersPage').then((m) => ({ default: m.PartnersPage })));
const UsersPage = lazy(() => import('./pages/UsersPage').then((m) => ({ default: m.UsersPage })));
const AuditPage = lazy(() => import('./pages/AuditPage').then((m) => ({ default: m.AuditPage })));
const InsightsPage = lazy(() => import('./pages/InsightsPage').then((m) => ({ default: m.InsightsPage })));
const PLPage = lazy(() => import('./pages/PLPage').then((m) => ({ default: m.PLPage })));
const GstReportPage = lazy(() => import('./pages/GstReportPage').then((m) => ({ default: m.GstReportPage })));
const BackupsPage = lazy(() => import('./pages/BackupsPage').then((m) => ({ default: m.BackupsPage })));
const SettingsPage = lazy(() => import('./pages/SettingsPage').then((m) => ({ default: m.SettingsPage })));
const RegistersPage = lazy(() => import('./pages/RegistersPage').then((m) => ({ default: m.RegistersPage })));
const InventoryLedgerPage = lazy(() => import('./pages/InventoryLedgerPage').then((m) => ({ default: m.InventoryLedgerPage })));
const BatchesPage = lazy(() => import('./pages/BatchesPage').then((m) => ({ default: m.BatchesPage })));
const SyncDiagnosticsPage = lazy(() => import('./pages/SyncDiagnosticsPage').then((m) => ({ default: m.SyncDiagnosticsPage })));
const CategoriesPage = lazy(() => import('./pages/CategoriesPage').then((m) => ({ default: m.CategoriesPage })));
const BrandsPage = lazy(() => import('./pages/BrandsPage').then((m) => ({ default: m.BrandsPage })));
const UnitsPage = lazy(() => import('./pages/UnitsPage').then((m) => ({ default: m.UnitsPage })));
const TaxConfigPage = lazy(() => import('./pages/TaxConfigPage').then((m) => ({ default: m.TaxConfigPage })));
const BarcodeManagePage = lazy(() => import('./pages/BarcodeManagePage').then((m) => ({ default: m.BarcodeManagePage })));
const PurchaseReturnPage = lazy(() => import('./pages/PurchaseReturnPage').then((m) => ({ default: m.PurchaseReturnPage })));
const SalesReturnPage = lazy(() => import('./pages/SalesReturnPage').then((m) => ({ default: m.SalesReturnPage })));
const AIAssistantPage = lazy(() => import('./pages/AIAssistantPage').then((m) => ({ default: m.AIAssistantPage })));

const RouteFallback: React.FC = () => (
  <div style={{ height: '60vh', display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--text-muted)' }}>
    Loading…
  </div>
);

const ProtectedRoute: React.FC<{ children: React.ReactNode, requireAdmin?: boolean }> = ({ children, requireAdmin }) => {
  const { user, isLoading } = useAuth();
  
  if (isLoading) {
    return <div style={{ height: '100vh', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>Loading...</div>;
  }
  
  if (!user) {
    return <Navigate to="/login" replace />;
  }
  
  if (requireAdmin && user.role !== 'OWNER' && user.role !== 'ADMIN') {
    return <Navigate to="/" replace />;
  }
  
  return <>{children}</>;
};

/** Cashiers work at the till; the figures are for the office. */
const HomePage: React.FC = () => {
  const { user } = useAuth();
  return user?.role === 'CASHIER' ? <Navigate to="/pos" replace /> : <DashboardPage />;
};

const AppRoutes = () => {
  return (
    <Suspense fallback={<RouteFallback />}>
      <Routes>
        <Route path="/login" element={<LoginPage />} />
        
        <Route path="/" element={<ProtectedRoute><Layout /></ProtectedRoute>}>
          <Route index element={<HomePage />} />
          <Route path="pos" element={<PosPage />} />
          <Route path="sales" element={<SalesPage />} />
          <Route path="products" element={<ProductsPage />} />
          <Route path="inventory" element={<InventoryPage />} />
          <Route path="purchases" element={<PurchasesPage />} />
          <Route path="expenses" element={<ExpensesPage />} />
          <Route path="partners" element={<PartnersPage />} />
          <Route path="audit" element={<AuditPage />} />
          <Route path="insights" element={<InsightsPage />} />
          <Route path="pl" element={<PLPage />} />
          <Route path="gst" element={<GstReportPage />} />
          <Route path="categories" element={<CategoriesPage />} />
          <Route path="brands" element={<BrandsPage />} />
          <Route path="units" element={<UnitsPage />} />
          <Route path="tax-config" element={<TaxConfigPage />} />
          <Route path="barcodes" element={<BarcodeManagePage />} />
          <Route path="purchase-returns" element={<PurchaseReturnPage />} />
          <Route path="sales-returns" element={<SalesReturnPage />} />
          <Route path="ai-assistant" element={<AIAssistantPage />} />
          <Route path="registers" element={<RegistersPage />} />
          <Route path="inventory-ledger" element={<InventoryLedgerPage />} />
          <Route path="batches" element={<BatchesPage />} />
          <Route path="sync-diagnostics" element={<SyncDiagnosticsPage />} />
          
          <Route path="users" element={<ProtectedRoute requireAdmin><UsersPage /></ProtectedRoute>} />
          <Route path="backups" element={<ProtectedRoute requireAdmin><BackupsPage /></ProtectedRoute>} />
          <Route path="settings" element={<SettingsPage />} />
        </Route>
        
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </Suspense>
  );
};

export const App = () => {
  return (
    <BrowserRouter>
      <AuthProvider>
        <AppRoutes />
      </AuthProvider>
    </BrowserRouter>
  );
};

export default App;
