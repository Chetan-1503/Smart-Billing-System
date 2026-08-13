from __future__ import annotations

import math
from dataclasses import dataclass
from typing import Sequence
import numpy as np
import pandas as pd
from statsmodels.tsa.holtwinters import SimpleExpSmoothing


@dataclass(frozen=True)
class ForecastResult:
    sku: str
    predicted_daily_demand: float
    forecast_horizon_days: int
    total_projected_demand: float
    safety_stock: int
    reorder_point: int
    recommended_order_qty: int
    model_used: str = "SimpleExpSmoothing"


def forecast_item_demand(
    sku: str,
    historical_daily_sales: Sequence[float],
    lead_time_days: int = 7,
    forecast_days: int = 30,
    current_stock: int = 0,
    service_level_z: float = 1.65,  # 95% service level
) -> dict[str, object]:
    """
    Computes time-series demand forecast using Exponential Smoothing / Moving Average,
    safety stock, and economic reorder point calculation.
    """
    sales = np.array(historical_daily_sales, dtype=float)

    if len(sales) == 0:
        daily_demand = 1.0
        model_name = "DefaultBaseline"
    elif len(sales) < 5:
        daily_demand = float(np.mean(sales))
        model_name = "SimpleMovingAverage"
    else:
        try:
            # Fit Exponential Smoothing time-series model
            series = pd.Series(sales)
            model = SimpleExpSmoothing(series, initialization_method="estimated").fit()
            fitted = model.forecast(forecast_days)
            daily_demand = float(np.clip(fitted.mean(), 0.1, None))
            model_name = "HoltWintersSimpleExp"
        except Exception:
            daily_demand = float(np.mean(sales))
            model_name = "FallbackMovingAverage"

    # Compute demand standard deviation for safety stock calculation
    std_dev = float(np.std(sales)) if len(sales) > 1 else daily_demand * 0.2
    safety_stock = int(math.ceil(service_level_z * std_dev * math.sqrt(lead_time_days)))

    # Reorder Point (ROP) = (Daily Demand * Lead Time) + Safety Stock
    reorder_point = int(math.ceil((daily_demand * lead_time_days) + safety_stock))

    # Total Projected Demand over horizon
    total_projected = float(round(daily_demand * forecast_days, 2))

    # Recommended Order Quantity = max(0, Reorder Point + Total Projected - Current Stock)
    recommended_qty = max(0, int(math.ceil(reorder_point + total_projected - current_stock)))

    return {
        "sku": sku,
        "predicted_daily_demand": round(daily_demand, 2),
        "forecast_horizon_days": forecast_days,
        "total_projected_demand": total_projected,
        "safety_stock": safety_stock,
        "reorder_point": reorder_point,
        "current_stock": current_stock,
        "recommended_order_quantity": recommended_qty,
        "model_used": model_name,
    }
