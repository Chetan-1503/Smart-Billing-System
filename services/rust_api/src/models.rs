use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct Product {
    pub id: Uuid,
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub mrp: f64,
    pub cost_price: f64,
    pub gst_rate: f64,
    pub stock_quantity: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub mrp: f64,
    pub cost_price: f64,
    pub gst_rate: Option<f64>,
    pub stock_quantity: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncEvent {
    pub event_id: String,
    pub device_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub occurred_at: String,
}

#[derive(Debug, Deserialize)]
pub struct SyncEnvelope {
    pub events: Vec<SyncEvent>,
}

#[derive(Debug, Serialize)]
pub struct SyncIngestResult {
    pub accepted: usize,
    pub processed: usize,
    pub skipped_duplicates: usize,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct InventoryAdjustRequest {
    pub product_id: Uuid,
    pub adjustment_qty: i32,
    pub reason: String,
    pub adjusted_by: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: String,
    pub exp: usize,
    pub jti: String,
}
