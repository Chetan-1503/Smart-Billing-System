from __future__ import annotations

from collections import Counter
from dataclasses import dataclass
from datetime import date
from statistics import mean, median, pstdev
from typing import Sequence


@dataclass(frozen=True)
class SaleRecord:
    sold_on: str
    sku: str
    quantity: int
    revenue: float
    cost_price: float = 0.0


@dataclass(frozen=True)
class InventoryItemRecord:
    sku: str
    name: str
    on_hand: int
    cost_price: float
    selling_price: float
    reorder_point: int = 10
    last_sold_date: str | None = None


def compute_bi_dashboard(
    sales: Sequence[SaleRecord],
    inventory: Sequence[InventoryItemRecord],
) -> dict[str, object]:
    revenue_values = [s.revenue for s in sales]
    quantities = [s.quantity for s in sales]

    total_revenue = sum(revenue_values)
    total_units_sold = sum(quantities)
    total_cogs = sum(s.cost_price * s.quantity for s in sales)
    gross_profit = total_revenue - total_cogs
    gross_margin_pct = (gross_profit / total_revenue * 100) if total_revenue > 0 else 0.0

    avg_order_val = mean(revenue_values) if revenue_values else 0.0
    med_order_val = median(revenue_values) if revenue_values else 0.0
    rev_std_dev = pstdev(revenue_values) if len(revenue_values) > 1 else 0.0

    # Fast moving items by total quantity sold
    sku_qty_counter = Counter()
    for s in sales:
        sku_qty_counter[s.sku] += s.quantity

    fast_moving = [sku for sku, _ in sku_qty_counter.most_common(5)]
    sold_skus = set(sku_qty_counter.keys())

    # Low stock items
    low_stock = [item.sku for item in inventory if item.on_hand <= item.reorder_point]

    # Inventory Valuation
    total_inventory_value = sum(item.on_hand * item.cost_price for item in inventory)

    return {
        "summary": {
            "total_revenue": round(total_revenue, 2),
            "total_units_sold": total_units_sold,
            "gross_profit": round(gross_profit, 2),
            "gross_margin_pct": round(gross_margin_pct, 2),
            "average_order_value": round(avg_order_val, 2),
            "median_order_value": round(med_order_val, 2),
            "revenue_std_dev": round(rev_std_dev, 2),
        },
        "inventory_valuation": {
            "total_stock_value_cost": round(total_inventory_value, 2),
            "total_items_count": len(inventory),
            "low_stock_count": len(low_stock),
            "low_stock_skus": low_stock,
        },
        "performance": {
            "fast_moving_skus": fast_moving,
            "active_skus_count": len(sold_skus),
        },
    }


def detect_dead_stock(
    inventory: Sequence[InventoryItemRecord],
    sales: Sequence[SaleRecord],
    threshold_days: int = 30,
) -> list[dict[str, object]]:
    """Identifies inventory items with zero sales or long inactivity."""
    sold_skus = {s.sku for s in sales}
    dead_stock = []

    for item in inventory:
        if item.sku not in sold_skus:
            tied_up_capital = round(item.on_hand * item.cost_price, 2)
            dead_stock.append({
                "sku": item.sku,
                "name": item.name,
                "on_hand": item.on_hand,
                "tied_up_capital": tied_up_capital,
                "reason": f"No sales recorded in the last {threshold_days} days",
            })

    return dead_stock


def compute_inventory_turnover(
    sales: Sequence[SaleRecord],
    inventory: Sequence[InventoryItemRecord],
    period_days: int = 30,
) -> dict[str, object]:
    """Calculates Inventory Turnover Ratio and Days Sales of Inventory (DSI)."""
    total_cogs = sum(s.cost_price * s.quantity for s in sales)
    avg_inventory_value = sum(item.on_hand * item.cost_price for item in inventory)

    if avg_inventory_value == 0:
        turnover_ratio = 0.0
        dsi = 0.0
    else:
        turnover_ratio = (total_cogs / avg_inventory_value) * (365 / period_days)
        dsi = (avg_inventory_value / total_cogs * period_days) if total_cogs > 0 else 999.0

    return {
        "period_days": period_days,
        "total_cogs": round(total_cogs, 2),
        "avg_inventory_value": round(avg_inventory_value, 2),
        "annualized_turnover_ratio": round(turnover_ratio, 2),
        "days_sales_of_inventory_dsi": round(dsi, 1),
    }
