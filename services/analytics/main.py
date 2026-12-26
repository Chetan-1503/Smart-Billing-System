from __future__ import annotations

import os
from datetime import date, datetime, timedelta
from zoneinfo import ZoneInfo

import psycopg
import uvicorn
from fastapi import Depends, FastAPI, Header, HTTPException, Query
from fastapi.middleware.cors import CORSMiddleware
from fastapi.routing import APIRouter

from forecasting import days_of_supply, forecast_product, reorder_recommendation

DATABASE_URL = os.environ.get(
    "DATABASE_URL",
    "postgres://smart_billing:smart_billing@127.0.0.1:5432/smart_billing",
)
STORE_TIME_ZONE = os.environ.get("STORE_TIME_ZONE", "Asia/Kolkata")
ANALYTICS_API_KEY = os.environ.get("ANALYTICS_API_KEY")

app = FastAPI(title="S-Mart Analytics", version="0.1.0")

app.add_middleware(
    CORSMiddleware,
    allow_origins=os.environ.get(
        "CORS_ORIGINS",
        "http://localhost:4173,http://127.0.0.1:4173,http://localhost:5173,http://127.0.0.1:5173",
    ).split(","),
    allow_methods=["*"],
    allow_headers=["*"],
)


def require_api_key(x_api_key: str | None = Header(default=None)) -> None:
    if ANALYTICS_API_KEY and x_api_key != ANALYTICS_API_KEY:
        raise HTTPException(status_code=401, detail="Invalid or missing X-API-Key")


analytics_router = APIRouter(prefix="/analytics", dependencies=[Depends(require_api_key)])


def query_all(sql: str, params: tuple = ()) -> list[dict]:
    with psycopg.connect(DATABASE_URL, connect_timeout=5, options=f"-c TimeZone={STORE_TIME_ZONE}") as conn:
        cur = conn.execute(sql, params)
        cols = [d.name for d in cur.description]
        return [dict(zip(cols, row)) for row in cur.fetchall()]


def store_today() -> date:
    """Today in the shop, wherever the server runs."""
    return datetime.now(ZoneInfo(STORE_TIME_ZONE)).date()


def date_series(start: date, end: date) -> list[date]:
    return [start + timedelta(days=i) for i in range((end - start).days + 1)]


def load_daily_demand(history_days: int) -> tuple[list[dict], dict[str, list[float]], list[date]]:
    products = query_all(
        """
        SELECT id::text AS product_id, sku, name, stock_quantity, min_stock_level, cost_price
        FROM products
        WHERE is_active = TRUE
        ORDER BY sku
        """
    )
    today = store_today()
    start = today - timedelta(days=history_days - 1)

    rows = query_all(
        """
        SELECT si.sku, DATE(s.created_at) AS day, SUM(si.quantity) AS qty
        FROM sale_items si
        JOIN sales s ON s.id = si.sale_id
        WHERE s.payment_status <> 'REFUNDED'
          AND DATE(s.created_at) >= %s
        GROUP BY 1, 2
        """,
        (start,),
    )

    by_sku: dict[str, dict[date, float]] = {}
    for r in rows:
        by_sku.setdefault(r["sku"], {})[r["day"]] = float(r["qty"])

    days = date_series(start, today)
    series: dict[str, list[float]] = {}
    for p in products:
        sku_map = by_sku.get(p["sku"], {})
        series[p["sku"]] = [sku_map.get(d, 0.0) for d in days]

    return products, series, days


@app.get("/health")
def health():
    try:
        query_all("SELECT 1")
        db = "up"
    except Exception:
        db = "down"
    return {"service": "analytics", "status": "ok", "db": db}


@analytics_router.get("/trends")
def trends(days: int = Query(30, ge=7, le=365)):
    start = store_today() - timedelta(days=days - 1)
    rows = query_all(
        """
        SELECT DATE(created_at) AS day,
               COUNT(*) AS bills,
               COALESCE(SUM(grand_total), 0) AS revenue
        FROM sales
        WHERE payment_status <> 'REFUNDED'
          AND DATE(created_at) >= %s
        GROUP BY 1
        """,
        (start,),
    )
    by_day = {r["day"]: r for r in rows}
    filled = []
    prev = None
    for d in date_series(start, store_today()):
        r = by_day.get(d)
        revenue = float(r["revenue"]) if r else 0.0
        bills = int(r["bills"]) if r else 0
        growth = None if prev in (None, 0) else round((revenue - prev) / prev * 100, 1)
        filled.append({"date": d.isoformat(), "bills": bills, "revenue": round(revenue, 2), "growth_pct": growth})
        prev = revenue
    return {"window_days": days, "trends": filled}


@analytics_router.get("/demand-forecast")
def demand_forecast(
    horizon_days: int = Query(7, ge=1, le=30),
    history_days: int = Query(56, ge=14, le=180),
    limit: int = Query(100, ge=1, le=500),
):
    products, series, _ = load_daily_demand(history_days)
    out = []
    for p in products:
        fc = forecast_product(series[p["sku"]], horizon_days)
        out.append(
            {
                "product_id": p["product_id"],
                "sku": p["sku"],
                "name": p["name"],
                "stock": p["stock_quantity"],
                "avg_daily_demand": fc.avg_daily_demand,
                "trend_per_day": fc.trend_per_day,
                f"expected_{horizon_days}d": fc.expected_total,
                "forecast_daily": fc.daily,
                "days_of_supply": days_of_supply(p["stock_quantity"], fc.avg_daily_demand),
                "confidence": fc.confidence,
            }
        )
    key = f"expected_{horizon_days}d"
    out.sort(key=lambda x: x[key], reverse=True)
    return {"horizon_days": horizon_days, "history_days": history_days, "forecasts": out[:limit]}


@analytics_router.get("/reorder-suggestions")
def reorder_suggestions(lead_time_days: int = Query(7, ge=1, le=30)):
    products, series, _ = load_daily_demand(max(28, lead_time_days * 2))
    suggestions = []
    for p in products:
        fc = forecast_product(series[p["sku"]], lead_time_days)
        qty = reorder_recommendation(
            stock=p["stock_quantity"],
            min_stock_level=p["min_stock_level"],
            expected_demand_lead_time=fc.expected_total,
        )
        if qty <= 0 and p["stock_quantity"] > p["min_stock_level"]:
            continue
        cover = days_of_supply(p["stock_quantity"], fc.avg_daily_demand)
        urgency = "CRITICAL" if (cover is not None and cover <= lead_time_days / 2) else (
            "HIGH" if (cover is not None and cover <= lead_time_days) else "ROUTINE"
        )
        suggestions.append(
            {
                "product_id": p["product_id"],
                "sku": p["sku"],
                "name": p["name"],
                "stock": p["stock_quantity"],
                "min_stock_level": p["min_stock_level"],
                "expected_demand": fc.expected_total,
                "days_of_supply": cover,
                "recommended_qty": qty,
                "estimated_cost": round(qty * float(p["cost_price"]), 2),
                "confidence": fc.confidence,
                "urgency": urgency,
            }
        )
    order = {"CRITICAL": 0, "HIGH": 1, "ROUTINE": 2}
    suggestions.sort(key=lambda s: (order[s["urgency"]], -s["recommended_qty"]))
    total_cost = round(sum(s["estimated_cost"] for s in suggestions), 2)
    return {
        "lead_time_days": lead_time_days,
        "suggestions": suggestions,
        "total_estimated_cost": total_cost,
    }


@analytics_router.get("/slow-movers")
def slow_movers(
    window_days: int = Query(30, ge=7, le=180),
    min_days_cover: float = Query(45, ge=1),
):
    products, series, days = load_daily_demand(window_days)
    window_start_idx = max(0, len(days) - window_days)
    result = []
    for p in products:
        w = series[p["sku"]][window_start_idx:]
        sold = sum(w)
        avg_daily = sold / window_days
        cover = days_of_supply(p["stock_quantity"], avg_daily)
        is_stale = sold == 0 and p["stock_quantity"] > 0
        if cover is not None and cover >= min_days_cover or is_stale:
            capital = round(p["stock_quantity"] * float(p["cost_price"]), 2)
            result.append(
                {
                    "product_id": p["product_id"],
                    "sku": p["sku"],
                    "name": p["name"],
                    "stock": p["stock_quantity"],
                    f"sold_{window_days}d": round(sold, 1),
                    "days_of_supply": None if is_stale else cover,
                    "capital_tied_up": capital,
                    "note": "No sales in window" if is_stale else "Very low turnover",
                }
            )
    result.sort(key=lambda x: x["capital_tied_up"], reverse=True)
    return {"window_days": window_days, "min_days_cover": min_days_cover, "slow_movers": result}


app.include_router(analytics_router)

if __name__ == "__main__":
    if ANALYTICS_API_KEY:
        print("API key enforcement ENABLED on /analytics endpoints")
    uvicorn.run(app, host=os.environ.get("HOST", "127.0.0.1"), port=8100)
