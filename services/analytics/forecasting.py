from __future__ import annotations

import math
from dataclasses import dataclass


def least_squares_slope(values: list[float]) -> float:
    n = len(values)
    if n < 2:
        return 0.0
    mean_x = (n - 1) / 2
    mean_y = sum(values) / n
    num = sum((i - mean_x) * (y - mean_y) for i, y in enumerate(values))
    den = sum((i - mean_x) ** 2 for i in range(n))
    return num / den if den else 0.0


@dataclass
class Forecast:
    avg_daily_demand: float
    trend_per_day: float
    expected_total: float
    daily: list[float]
    confidence: str
    active_days: int


def forecast_product(
    daily_quantities: list[float],
    horizon_days: int,
    recent_window: int = 14,
) -> Forecast:
    """Forecast demand from a daily quantity series ordered oldest -> newest."""
    window = daily_quantities[-recent_window:]
    avg_daily = sum(window) / len(window) if window else 0.0

    trend_series = daily_quantities[-28:]
    slope = least_squares_slope(trend_series)
    damped = slope * 0.5

    daily: list[float] = []
    total = 0.0
    for k in range(1, horizon_days + 1):
        v = max(0.0, avg_daily + damped * k)
        daily.append(round(v, 2))
        total += v

    active_days = sum(1 for q in daily_quantities if q > 0)
    if active_days >= 10:
        confidence = "HIGH"
    elif active_days >= 4:
        confidence = "MEDIUM"
    else:
        confidence = "LOW"

    return Forecast(
        avg_daily_demand=round(avg_daily, 3),
        trend_per_day=round(damped, 3),
        expected_total=round(total, 1),
        daily=daily,
        confidence=confidence,
        active_days=active_days,
    )


def days_of_supply(stock: int, avg_daily: float) -> float | None:
    if stock <= 0:
        return 0.0
    if avg_daily <= 0:
        return None
    return round(stock / avg_daily, 1)


def reorder_recommendation(
    stock: int,
    min_stock_level: int,
    expected_demand_lead_time: float,
    safety_factor: float = 0.25,
) -> int:
    """Units to order so stock covers lead-time demand plus safety buffer."""
    target = expected_demand_lead_time * (1 + safety_factor)
    target = max(target, float(min_stock_level))
    need = math.ceil(target - stock)
    return max(0, need)
