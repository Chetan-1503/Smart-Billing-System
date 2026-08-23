-- 009: Align expenses.amount with the API's f64 handling (same as migration 007).
ALTER TABLE expenses
    ALTER COLUMN amount TYPE DOUBLE PRECISION;

CREATE INDEX IF NOT EXISTS idx_expenses_date ON expenses(expense_date);
CREATE INDEX IF NOT EXISTS idx_expenses_category ON expenses(category);
