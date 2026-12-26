"""Run with `pytest`. No database needed: the SQL layer is replaced."""

from datetime import timedelta

import pytest
from fastapi.testclient import TestClient

import main
from forecasting import days_of_supply, forecast_product, reorder_recommendation

client = TestClient(main.app)


@pytest.fixture
def shop(monkeypatch):
    today = main.store_today()

    def query_all(sql, params=()):
        if "FROM products" in sql:
            return [
                {"product_id": "1", "sku": "MILK", "name": "Milk", "stock_quantity": 5.0, "min_stock_level": 10, "cost_price": 20.0},
                {"product_id": "2", "sku": "GIFT", "name": "Gift set", "stock_quantity": 40.0, "min_stock_level": 0, "cost_price": 250.0},
            ]
        if "sale_items" in sql:
            return [{"sku": "MILK", "day": today - timedelta(days=d), "qty": 10} for d in range(28)]
        return [{"day": today, "bills": 2, "revenue": 150.0}]

    monkeypatch.setattr(main, "query_all", query_all)


def test_the_urls_the_dashboard_calls_exist(shop):
    for path in ("trends", "demand-forecast", "reorder-suggestions", "slow-movers"):
        assert client.get(f"/analytics/{path}").status_code == 200, path


def test_days_without_sales_count_as_zero(shop):
    trends = client.get("/analytics/trends?days=7").json()["trends"]
    assert [t["revenue"] for t in trends] == [0, 0, 0, 0, 0, 0, 150]


def test_fast_sellers_are_reordered_and_dead_stock_is_reported(shop):
    reorder = client.get("/analytics/reorder-suggestions").json()["suggestions"]
    assert [(s["sku"], s["urgency"]) for s in reorder] == [("MILK", "CRITICAL")]
    slow = client.get("/analytics/slow-movers").json()["slow_movers"]
    assert [(s["sku"], s["capital_tied_up"]) for s in slow] == [("GIFT", 10_000)]


def test_steady_demand_gives_a_steady_forecast():
    forecast = forecast_product([10.0] * 28, 7)
    assert forecast.expected_total == 70
    assert forecast.confidence == "HIGH"


def test_reorder_covers_demand_plus_a_quarter():
    assert reorder_recommendation(stock=20, min_stock_level=5, expected_demand_lead_time=70) == 68
    assert days_of_supply(20, 10) == 2
