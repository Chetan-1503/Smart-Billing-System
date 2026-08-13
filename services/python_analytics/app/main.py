from __future__ import annotations

from typing import List, Optional
import uvicorn
from fastapi import FastAPI, HTTPException
from pydantic import BaseModel, Field

from app.bi_engine import (
    InventoryItemRecord,
    SaleRecord,
    compute_bi_dashboard,
    compute_inventory_turnover,
    detect_dead_stock,
)
from app.forecaster import forecast_item_demand

app = FastAPI(
    title="Smart Retail ERP — Business Intelligence & AI Analytics API",
    version="1.0.0",
    description="Statistical analytics, dead stock detection, and time-series demand forecasting service.",
)


# --- Request Pydantic Schemas ---
class ForecastApiRequest(BaseModel):
    sku: str = Field(..., example="MILK-001")
    historical_daily_sales: List[float] = Field(..., example=[10.0, 12.0, 15.0, 8.0, 14.0, 11.0, 16.0])
    lead_time_days: int = Field(default=7, ge=1, example=7)
    forecast_days: int = Field(default=30, ge=1, example=30)
    current_stock: int = Field(default=12, ge=0, example=12)


class SaleInput(BaseModel):
    sold_on: str
    sku: str
    quantity: int
    revenue: float
    cost_price: float = 0.0


class InventoryInput(BaseModel):
    sku: str
    name: str
    on_hand: int
    cost_price: float
    selling_price: float
    reorder_point: int = 10
    last_sold_date: Optional[str] = None


class DashboardApiRequest(BaseModel):
    sales: List[SaleInput]
    inventory: List[InventoryInput]


class DeadStockApiRequest(BaseModel):
    sales: List[SaleInput]
    inventory: List[InventoryInput]
    threshold_days: int = 30


class TurnoverApiRequest(BaseModel):
    sales: List[SaleInput]
    inventory: List[InventoryInput]
    period_days: int = 30


# --- Endpoints ---
@app.get("/health")
def health_check():
    return {"status": "ok", "service": "python_analytics_bi"}


@app.post("/api/v1/analytics/forecast")
def api_forecast(req: ForecastApiRequest):
    try:
        res = forecast_item_demand(
            sku=req.sku,
            historical_daily_sales=req.historical_daily_sales,
            lead_time_days=req.lead_time_days,
            forecast_days=req.forecast_days,
            current_stock=req.current_stock,
        )
        return res
    except Exception as e:
        raise HTTPException(status_code=500, detail=str(e))


@app.post("/api/v1/analytics/dashboard")
def api_dashboard(req: DashboardApiRequest):
    sales = [
        SaleRecord(
            sold_on=s.sold_on,
            sku=s.sku,
            quantity=s.quantity,
            revenue=s.revenue,
            cost_price=s.cost_price,
        )
        for s in req.sales
    ]
    inventory = [
        InventoryItemRecord(
            sku=i.sku,
            name=i.name,
            on_hand=i.on_hand,
            cost_price=i.cost_price,
            selling_price=i.selling_price,
            reorder_point=i.reorder_point,
            last_sold_date=i.last_sold_date,
        )
        for i in req.inventory
    ]
    return compute_bi_dashboard(sales, inventory)


@app.post("/api/v1/analytics/dead-stock")
def api_dead_stock(req: DeadStockApiRequest):
    sales = [SaleRecord(sold_on=s.sold_on, sku=s.sku, quantity=s.quantity, revenue=s.revenue, cost_price=s.cost_price) for s in req.sales]
    inventory = [InventoryItemRecord(sku=i.sku, name=i.name, on_hand=i.on_hand, cost_price=i.cost_price, selling_price=i.selling_price, reorder_point=i.reorder_point) for i in req.inventory]
    return {"dead_stock_items": detect_dead_stock(inventory, sales, req.threshold_days)}


@app.post("/api/v1/analytics/turnover")
def api_turnover(req: TurnoverApiRequest):
    sales = [SaleRecord(sold_on=s.sold_on, sku=s.sku, quantity=s.quantity, revenue=s.revenue, cost_price=s.cost_price) for s in req.sales]
    inventory = [InventoryItemRecord(sku=i.sku, name=i.name, on_hand=i.on_hand, cost_price=i.cost_price, selling_price=i.selling_price, reorder_point=i.reorder_point) for i in req.inventory]
    return compute_inventory_turnover(sales, inventory, req.period_days)


if __name__ == "__main__":
    uvicorn.run("main:app", host="127.0.0.1", port=8001, reload=True)
