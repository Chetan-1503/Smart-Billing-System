from __future__ import annotations

from collections import Counter
from dataclasses import dataclass
from datetime import date
from statistics import mean, median, pstdev
from typing import Iterable


@dataclass(frozen=True)
class ForecastRequest:
    sku: str
    days_of_history: int = 30


@dataclass(frozen=True)
class SalesObservation:
    sold_on: date
    sku: str
    quantity: int
    revenue: float


@dataclass(frozen=True)
class InventoryObservation:
    sku: str
    on_hand: int
    reorder_point: int


@dataclass(frozen=True)
class DashboardSummary:
    total_revenue: float
    total_units_sold: int
    average_order_value: float
    median_order_value: float
    revenue_std_dev: float
    fast_moving_skus: list[str]
    low_stock_skus: list[str]


def forecast_demand(request: ForecastRequest) -> dict[str, object]:
    baseline = max(1, request.days_of_history // 7)
    return {
        "sku": request.sku,
        "predicted_daily_demand": baseline,
        "reorder_quantity": baseline * 2,
        "days_of_history": request.days_of_history,
    }


def build_dashboard_summary(
    sales: Iterable[SalesObservation],
    inventory: Iterable[InventoryObservation],
) -> DashboardSummary:
    sales_list = list(sales)
    inventory_list = list(inventory)

    revenue_values = [observation.revenue for observation in sales_list]
    quantity_counts = Counter(observation.sku for observation in sales_list)

    total_revenue = sum(revenue_values)
    total_units_sold = sum(observation.quantity for observation in sales_list)
    average_order_value = mean(revenue_values) if revenue_values else 0.0
    median_order_value = median(revenue_values) if revenue_values else 0.0
    revenue_std_dev = pstdev(revenue_values) if len(revenue_values) > 1 else 0.0

    fast_moving_skus = [sku for sku, _ in quantity_counts.most_common(5)]
    low_stock_skus = [item.sku for item in inventory_list if item.on_hand <= item.reorder_point]

    return DashboardSummary(
        total_revenue=total_revenue,
        total_units_sold=total_units_sold,
        average_order_value=average_order_value,
        median_order_value=median_order_value,
        revenue_std_dev=revenue_std_dev,
        fast_moving_skus=fast_moving_skus,
        low_stock_skus=low_stock_skus,
    )


def build_sample_dashboard() -> DashboardSummary:
    return build_dashboard_summary(
        sales=[
            SalesObservation(date(2026, 8, 1), "MILK-001", 10, 520.0),
            SalesObservation(date(2026, 8, 1), "RICE-001", 4, 1240.0),
            SalesObservation(date(2026, 8, 2), "SOAP-001", 18, 504.0),
            SalesObservation(date(2026, 8, 2), "MILK-001", 7, 364.0),
        ],
        inventory=[
            InventoryObservation("MILK-001", on_hand=12, reorder_point=15),
            InventoryObservation("RICE-001", on_hand=30, reorder_point=10),
            InventoryObservation("SOAP-001", on_hand=8, reorder_point=12),
        ],
    )


if __name__ == "__main__":
    sample = ForecastRequest(sku="DEMO-SKU-001")
    print("forecast", forecast_demand(sample))
    print("dashboard", build_sample_dashboard())
