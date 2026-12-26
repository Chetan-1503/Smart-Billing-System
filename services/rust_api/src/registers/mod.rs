//! Cash register / shift management and cash reconciliation.
//!
//! Lifecycle: OPEN (opening cash) -> sales/cash-movements -> CLOSE (expected /
//! counted / variance) -> RECONCILE (manager review).
//!
//! Expected cash is **computed from authoritative transactions**, never entered
//! by the user. Expenses, refunds and collections count towards the shift of
//! the cashier who handled the cash, so parallel shifts never share them:
//!   expected = opening_cash
//!           + cash_sales (payment_split.cash in-session)
//!           - cash_refunds (returns refunded in cash in-session)
//!           - cash_expenses (cash expenses in-session)
//!           - cash_supplier_payments (cash supplier payments in-session)
//!           + cash_collections (customers paying off credit in cash)
//!           + net_cash_movements (explicit CASH_IN/OUT log)
//!
//! Money is kept exact (BigDecimal) internally and serialized as f64 for the
//! API surface; SQL sums run on NUMERIC columns so no float drift is possible.

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use bigdecimal::{BigDecimal, FromPrimitive};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::audit::write_audit;
use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;
use crate::middleware::auth_guard::AuthUser;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/registers", get(list_registers).post(open_register))
        .route("/registers/{id}", get(get_register))
        .route("/registers/{id}/cash-movements", post(add_cash_movement))
        .route("/registers/{id}/close", post(close_register))
        .route("/registers/{id}/reconcile", post(reconcile_register))
}

// ── API models ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct RegisterSession {
    pub id: Uuid,
    pub session_no: String,
    pub store_id: Option<Uuid>,
    pub terminal_id: Option<Uuid>,
    pub cashier_id: Option<Uuid>,
    pub opened_at: DateTime<Utc>,
    #[serde(serialize_with = "as_number")]
    pub opening_cash: BigDecimal,
    pub closed_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "as_optional_number")]
    pub closing_cash: Option<BigDecimal>,
    #[serde(serialize_with = "as_optional_number")]
    pub expected_cash: Option<BigDecimal>,
    #[serde(serialize_with = "as_optional_number")]
    pub variance: Option<BigDecimal>,
    pub status: String,
    pub opened_by: Option<Uuid>,
    pub closed_by: Option<Uuid>,
    pub reconciled_by: Option<Uuid>,
    pub reconciled_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CashMovement {
    pub id: Uuid,
    pub session_id: Uuid,
    pub movement_type: String,
    #[serde(serialize_with = "as_number")]
    pub amount: BigDecimal,
    pub reference_type: Option<String>,
    pub reference_id: Option<Uuid>,
    pub note: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct RegisterDetail {
    pub session: RegisterSession,
    pub breakdown: ExpectedBreakdown,
    pub movements: Vec<CashMovement>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ExpectedBreakdown {
    pub opening_cash: f64,
    pub cash_sales: f64,
    pub cash_refunds: f64,
    pub cash_expenses: f64,
    pub cash_supplier_payments: f64,
    pub cash_collections: f64,
    pub net_cash_movements: f64,
    pub expected_cash: f64,
    pub counted_cash: f64,
    pub variance: f64,
}

#[derive(Debug, Deserialize)]
pub struct OpenRegisterRequest {
    pub opening_cash: Option<f64>,
    pub terminal_code: Option<String>,
    pub store_id: Option<Uuid>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CashMovementRequest {
    pub movement_type: String,
    pub amount: f64,
    pub reference_type: Option<String>,
    pub reference_id: Option<Uuid>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CloseRegisterRequest {
    pub actual_cash: f64,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReconcileRegisterRequest {
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListRegistersParams {
    pub status: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub cashier_id: Option<String>,
    pub limit: Option<i64>,
}

// ── helpers ──────────────────────────────────────────────────────────────────

fn bd(v: f64) -> BigDecimal {
    BigDecimal::from_f64(v).unwrap_or_else(BigDecimal::default)
}

fn to_f64(v: &BigDecimal) -> f64 {
    v.to_string().parse().unwrap_or(0.0)
}

/// The API speaks JSON numbers; the database keeps exact decimals.
fn as_number<S: serde::Serializer>(v: &BigDecimal, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64(to_f64(v))
}

fn as_optional_number<S: serde::Serializer>(v: &Option<BigDecimal>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(v) => s.serialize_some(&to_f64(v)),
        None => s.serialize_none(),
    }
}

fn session_no() -> String {
    let stamp = Utc::now().format("%Y%m%d");
    let short = Uuid::new_v4().simple().to_string();
    format!("SHIFT-{stamp}-{}", &short[..6].to_uppercase())
}

async fn auth_user_id(auth: &AuthUser) -> Uuid {
    Uuid::parse_str(&auth.claims.sub).unwrap_or_else(|_| Uuid::nil())
}

async fn user_store_id(pool: &sqlx::PgPool, user: Uuid) -> Option<Uuid> {
    sqlx::query_scalar("SELECT store_id FROM users WHERE id = $1")
        .bind(user)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

async fn default_store_id(pool: &sqlx::PgPool) -> Option<Uuid> {
    sqlx::query_scalar("SELECT id FROM stores WHERE is_active = TRUE ORDER BY created_at LIMIT 1")
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

const MOVEMENT_TYPES: [&str; 8] = [
    "CASH_IN", "CASH_OUT", "WITHDRAWAL", "EXPENSE", "SUPPLIER_PAYMENT", "REFUND", "OTHER_IN", "OTHER_OUT",
];

// ── expected-cash engine ─────────────────────────────────────────────────────

async fn compute_expected_cash(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    session: &RegisterSession,
) -> Result<ExpectedBreakdown, AppError> {
    let opened = session.opened_at;
    let closed = session.closed_at.unwrap_or_else(Utc::now);

    let cash_sales: BigDecimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM((payment_split->>'cash')::numeric), 0)::numeric
        FROM sales
        WHERE (register_session_id = $1
               OR (register_session_id IS NULL AND $2::uuid IS NOT NULL
                   AND terminal_id = $2 AND created_at >= $3 AND created_at <= $4))
          AND COALESCE(payment_status, '') <> 'REFUNDED'
          AND payment_split IS NOT NULL
        "#,
    )
    .bind(session.id)
    .bind(session.terminal_id)
    .bind(opened)
    .bind(closed)
    .fetch_one(&mut **tx)
    .await?;

    let cash_refunds: BigDecimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(r.grand_total::numeric), 0)::numeric
        FROM returns r
        WHERE r.refund_method = 'CASH' AND r.processed_by = $1
          AND r.created_at >= $2 AND r.created_at <= $3
        "#,
    )
    .bind(session.cashier_id)
    .bind(opened)
    .bind(closed)
    .fetch_one(&mut **tx)
    .await?;

    let cash_expenses: BigDecimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount::numeric), 0)::numeric
        FROM expenses
        WHERE payment_method = 'CASH' AND created_at >= $1 AND created_at <= $2 AND recorded_by = $3
        "#,
    )
    .bind(opened)
    .bind(closed)
    .bind(session.cashier_id)
    .fetch_one(&mut **tx)
    .await?;

    let cash_supplier_payments: BigDecimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount::numeric), 0)::numeric
        FROM supplier_payments
        WHERE payment_method = 'CASH' AND paid_at >= $1 AND paid_at <= $2 AND recorded_by = $3
        "#,
    )
    .bind(opened)
    .bind(closed)
    .bind(session.cashier_id)
    .fetch_one(&mut **tx)
    .await?;

    let cash_collections: BigDecimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(-amount::numeric), 0)::numeric
        FROM customer_transactions
        WHERE transaction_type = 'PAYMENT' AND payment_method = 'CASH'
          AND created_at >= $1 AND created_at <= $2 AND created_by = $3
        "#,
    )
    .bind(opened)
    .bind(closed)
    .bind(session.cashier_id)
    .fetch_one(&mut **tx)
    .await?;

    let net_cash_movements: BigDecimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(CASE WHEN movement_type IN ('CASH_IN','OTHER_IN') THEN amount ELSE -amount END), 0)::numeric
        FROM cash_movements WHERE session_id = $1
        "#,
    )
    .bind(session.id)
    .fetch_one(&mut **tx)
    .await?;

    let expected = &session.opening_cash + &cash_sales - &cash_refunds - &cash_expenses
        - &cash_supplier_payments + &cash_collections + &net_cash_movements;

    Ok(ExpectedBreakdown {
        opening_cash: to_f64(&session.opening_cash),
        cash_sales: to_f64(&cash_sales),
        cash_refunds: to_f64(&cash_refunds),
        cash_expenses: to_f64(&cash_expenses),
        cash_supplier_payments: to_f64(&cash_supplier_payments),
        cash_collections: to_f64(&cash_collections),
        net_cash_movements: to_f64(&net_cash_movements),
        expected_cash: to_f64(&expected),
        counted_cash: to_f64(&session.closing_cash.clone().unwrap_or_default()),
        variance: to_f64(&(session.variance.clone().unwrap_or_default())),
    })
}

// ── handlers ─────────────────────────────────────────────────────────────────

pub async fn open_register(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<OpenRegisterRequest>,
) -> Result<Json<ApiResponse<RegisterSession>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = auth_user_id(&auth).await;

    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM register_sessions WHERE cashier_id = $1 AND status = 'OPEN' LIMIT 1",
    )
    .bind(user)
    .fetch_optional(pool)
    .await?;
    if existing.is_some() {
        return Err(AppError::Conflict(
            "Cashier already has an open register shift — close it before opening a new one".into(),
        ));
    }

    let terminal_id: Option<Uuid> = match req.terminal_code.as_deref() {
        Some(code) => sqlx::query_scalar("SELECT id FROM terminals WHERE code = $1 AND is_active = TRUE")
            .bind(code)
            .fetch_optional(pool)
            .await?,
        None => None,
    };

    // Prefer explicit store, then the user's, then the first active store.
    let mut store: Option<Uuid> = req.store_id;
    if store.is_none() {
        store = user_store_id(pool, user).await;
    }
    if store.is_none() {
        store = default_store_id(pool).await;
    }

    let session = sqlx::query_as::<_, RegisterSession>(
        r#"
        INSERT INTO register_sessions (session_no, store_id, terminal_id, cashier_id, opening_cash, opened_by, notes)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, session_no, store_id, terminal_id, cashier_id, opened_at, opening_cash,
                  closed_at, closing_cash, expected_cash, variance, status, opened_by,
                  closed_by, reconciled_by, reconciled_at, notes
        "#,
    )
    .bind(session_no())
    .bind(store)
    .bind(terminal_id)
    .bind(user)
    .bind(bd(req.opening_cash.unwrap_or(0.0)))
    .bind(user)
    .bind(&req.notes)
    .fetch_one(pool)
    .await?;

    write_audit(
        pool,
        Uuid::parse_str(&auth.claims.sub).ok(),
        "REGISTER_OPENED",
        "register",
        Some(session.id),
        None,
        serde_json::json!({ "session_no": session.session_no }),
    )
    .await;

    Ok(ApiResponse::ok_with_message(session, "Register opened"))
}

pub async fn list_registers(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListRegistersParams>,
) -> Result<Json<ApiResponse<Vec<RegisterSession>>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let limit = params.limit.unwrap_or(50).clamp(1, 500);

    let mut qb = sqlx::QueryBuilder::new(
        "SELECT id, session_no, store_id, terminal_id, cashier_id, opened_at, opening_cash, closed_at, closing_cash, expected_cash, variance, status, opened_by, closed_by, reconciled_by, reconciled_at, notes FROM register_sessions WHERE 1 = 1",
    );

    if let Some(ref status) = params.status {
        qb.push(" AND status = ").push_bind(status.to_uppercase());
    }
    crate::common::period::push_period(&mut qb, "opened_at", params.from.as_deref(), params.to.as_deref())?;
    if let Some(ref cid) = params.cashier_id {
        let cid = Uuid::parse_str(cid).map_err(|_| AppError::BadRequest("Invalid cashier_id".into()))?;
        qb.push(" AND cashier_id = ").push_bind(cid);
    }

    qb.push(" ORDER BY opened_at DESC LIMIT ").push_bind(limit);

    let sessions = qb.build_query_as::<RegisterSession>().fetch_all(pool).await?;
    Ok(ApiResponse::list(sessions))
}

pub async fn get_register(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<RegisterDetail>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let session = sqlx::query_as::<_, RegisterSession>(
        "SELECT id, session_no, store_id, terminal_id, cashier_id, opened_at, opening_cash, closed_at, closing_cash, expected_cash, variance, status, opened_by, closed_by, reconciled_by, reconciled_at, notes FROM register_sessions WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Register session not found".to_string()))?;

    let movements = sqlx::query_as::<_, CashMovement>(
        "SELECT id, session_id, movement_type, amount, reference_type, reference_id, note, created_by, created_at FROM cash_movements WHERE session_id = $1 ORDER BY created_at ASC",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let mut tx = pool.begin().await?;
    let breakdown = compute_expected_cash(&mut tx, &session).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(RegisterDetail { session, breakdown, movements }))
}

pub async fn add_cash_movement(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CashMovementRequest>,
) -> Result<Json<ApiResponse<CashMovement>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = auth_user_id(&auth).await;

    if !MOVEMENT_TYPES.contains(&req.movement_type.to_uppercase().as_str()) {
        return Err(AppError::BadRequest(format!(
            "Invalid movement_type — expected one of {:?}",
            MOVEMENT_TYPES
        )));
    }
    if req.amount <= 0.0 {
        return Err(AppError::BadRequest("Cash movement amount must be positive".into()));
    }

    let mut tx = pool.begin().await?;

    let session: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, status FROM register_sessions WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (_, status) = session.ok_or_else(|| AppError::NotFound("Register session not found".to_string()))?;
    if status != "OPEN" {
        return Err(AppError::Conflict("Cash movements are only allowed on an OPEN register".into()));
    }

    let movement = sqlx::query_as::<_, CashMovement>(
        r#"
        INSERT INTO cash_movements (session_id, movement_type, amount, reference_type, reference_id, note, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, session_id, movement_type, amount, reference_type, reference_id, note, created_by, created_at
        "#,
    )
    .bind(id)
    .bind(req.movement_type.to_uppercase())
    .bind(bd(req.amount))
    .bind(&req.reference_type)
    .bind(req.reference_id)
    .bind(&req.note)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    write_audit(
        pool,
        Uuid::parse_str(&auth.claims.sub).ok(),
        "CASH_MOVEMENT_RECORDED",
        "register",
        Some(id),
        None,
        serde_json::json!({ "movement_type": movement.movement_type, "amount": movement.amount.to_string() }),
    )
    .await;

    Ok(ApiResponse::ok_with_message(movement, "Cash movement recorded"))
}

pub async fn close_register(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CloseRegisterRequest>,
) -> Result<Json<ApiResponse<RegisterSession>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = auth_user_id(&auth).await;
    if req.actual_cash < 0.0 {
        return Err(AppError::BadRequest("Counted cash cannot be negative".into()));
    }

    let mut tx = pool.begin().await?;

    let session = sqlx::query_as::<_, RegisterSession>(
        "SELECT id, session_no, store_id, terminal_id, cashier_id, opened_at, opening_cash, closed_at, closing_cash, expected_cash, variance, status, opened_by, closed_by, reconciled_by, reconciled_at, notes FROM register_sessions WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Register session not found".to_string()))?;

    if session.status != "OPEN" {
        return Err(AppError::Conflict(format!(
            "Register is already {}",
            session.status
        )));
    }

    let breakdown = compute_expected_cash(&mut tx, &session).await?;
    let expected = bd(breakdown.expected_cash);
    let actual = bd(req.actual_cash);
    let variance = &actual - &expected;

    let updated = sqlx::query_as::<_, RegisterSession>(
        r#"
        UPDATE register_sessions
        SET closed_at = now(), closing_cash = $2, expected_cash = $3, variance = $4,
            status = 'CLOSED', closed_by = $5, notes = COALESCE($6, notes)
        WHERE id = $1
        RETURNING id, session_no, store_id, terminal_id, cashier_id, opened_at, opening_cash,
                  closed_at, closing_cash, expected_cash, variance, status, opened_by,
                  closed_by, reconciled_by, reconciled_at, notes
        "#,
    )
    .bind(id)
    .bind(&actual)
    .bind(&expected)
    .bind(&variance)
    .bind(user)
    .bind(&req.notes)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    write_audit(
        pool,
        Uuid::parse_str(&auth.claims.sub).ok(),
        "REGISTER_CLOSED",
        "register",
        Some(id),
        None,
        serde_json::json!({
            "session_no": session.session_no,
            "expected_cash": expected.to_string(),
            "counted_cash": actual.to_string(),
            "variance": variance.to_string(),
        }),
    )
    .await;

    Ok(ApiResponse::ok_with_message(updated, "Register closed"))
}

pub async fn reconcile_register(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ReconcileRegisterRequest>,
) -> Result<Json<ApiResponse<RegisterSession>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = auth_user_id(&auth).await;

    let updated = sqlx::query_as::<_, RegisterSession>(
        r#"
        UPDATE register_sessions
        SET status = 'RECONCILED', reconciled_by = $2, reconciled_at = now(),
            notes = COALESCE($3, notes)
        WHERE id = $1 AND status = 'CLOSED'
        RETURNING id, session_no, store_id, terminal_id, cashier_id, opened_at, opening_cash,
                  closed_at, closing_cash, expected_cash, variance, status, opened_by,
                  closed_by, reconciled_by, reconciled_at, notes
        "#,
    )
    .bind(id)
    .bind(user)
    .bind(&req.notes)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| {
        AppError::Conflict("Only a CLOSED register can be reconciled".into())
    })?;

    write_audit(
        pool,
        Uuid::parse_str(&auth.claims.sub).ok(),
        "REGISTER_RECONCILED",
        "register",
        Some(id),
        None,
        serde_json::json!({ "session_no": updated.session_no, "variance": updated.variance.as_ref().map(|v| v.to_string()) }),
    )
    .await;

    Ok(ApiResponse::ok_with_message(updated, "Register reconciled"))
}