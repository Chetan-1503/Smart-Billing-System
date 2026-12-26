"""Fill an empty S-Mart server with three months of believable shop data.

    python demo/seed.py [--base http://127.0.0.1:8000] [--days 92]

Everything goes through the public API, the same way the real clients work:
goods are bought from suppliers, sold at two offline tills that upload their
bills later, some customers buy on credit, a few items come back. Standard
library only. Safe to run again: it stops if the shop already has products.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import sys
import urllib.error
import urllib.request
import uuid
from collections import defaultdict
from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError



def shop_zone():
    try:
        return ZoneInfo(os.environ.get("STORE_TIME_ZONE", "Asia/Kolkata"))
    except ZoneInfoNotFoundError:  # Windows Python without the tzdata package
        return timezone(timedelta(hours=5, minutes=30))


STORE = "00000000-0000-0000-0000-000000000001"

# sku, name, price incl. GST, GST %, HSN, popularity, margin on the ex-GST price
CATALOG = {
    "Staples": [
        ("RIC-5KG", "Sona Masoori Rice 5 kg", 385, 5, "1006", 9, .13),
        ("ATT-5KG", "Whole Wheat Atta 5 kg", 265, 5, "1101", 10, .12),
        ("DAL-1KG", "Toor Dal 1 kg", 168, 5, "0713", 9, .14),
        ("CHN-500", "Chana Dal 500 g", 62, 5, "0713", 6, .15),
        ("OIL-1L", "Sunflower Oil 1 L", 152, 5, "1512", 10, .11),
        ("SAL-1KG", "Iodised Salt 1 kg", 24, 0, "2501", 8, .18),
    ],
    "Fresh": [
        ("ONI-KG", "Onion (loose)", 38, 0, "0703", 12, .22),
        ("POT-KG", "Potato (loose)", 32, 0, "0701", 12, .22),
        ("TOM-KG", "Tomato (loose)", 45, 0, "0702", 10, .24),
        ("BAN-KG", "Banana (loose)", 55, 0, "0803", 7, .25),
    ],
    "Dairy": [
        ("MLK-500", "Toned Milk 500 ml", 28, 0, "0401", 16, .08),
        ("CRD-400", "Curd 400 g", 40, 5, "0403", 9, .14),
        ("PAN-200", "Paneer 200 g", 92, 0, "0406", 6, .17),
        ("BUT-100", "Butter 100 g", 60, 5, "0405", 5, .13),
    ],
    "Snacks & Drinks": [
        ("BIS-GLU", "Glucose Biscuits 250 g", 30, 5, "1905", 10, .19),
        ("NMK-200", "Bhujia Namkeen 200 g", 58, 5, "2106", 8, .22),
        ("CHP-052", "Potato Chips 52 g", 20, 5, "2005", 11, .24),
        ("TEA-250", "Assam Tea 250 g", 142, 5, "0902", 7, .18),
        ("COF-100", "Instant Coffee 100 g", 215, 5, "2101", 3, .17),
        ("COL-750", "Cola 750 ml", 45, 40, "2202", 6, .20),
    ],
    "Home & Personal Care": [
        ("SOP-4PK", "Bath Soap (pack of 4)", 156, 5, "3401", 5, .21),
        ("SHM-180", "Herbal Shampoo 180 ml", 145, 5, "3305", 4, .24),
        ("TPT-150", "Toothpaste 150 g", 98, 5, "3306", 6, .23),
        ("DET-1KG", "Detergent Powder 1 kg", 118, 18, "3402", 6, .19),
        ("DSH-500", "Dishwash Gel 500 ml", 105, 18, "3402", 5, .22),
        ("CLN-1L", "Floor Cleaner 1 L", 189, 18, "3808", 3, .24),
        ("LED-9W", "LED Bulb 9 W", 110, 18, "8539", 2, .28),
        ("CND-SET", "Scented Candle Gift Set", 499, 18, "3406", 0, .35),
    ],
}
SHELF_LIFE_DAYS = {"Dairy": 6, "Fresh": 5, "Snacks & Drinks": 120, "Staples": 240}
SUPPLIERS = {
    "Shree Ganesh Wholesale": ["Staples", "Snacks & Drinks"],
    "Kolhapur Fresh & Dairy": ["Fresh", "Dairy"],
    "Deccan Home Distributors": ["Home & Personal Care"],
}
CUSTOMERS = [
    ("Anita Patil", "9800000001", 8000), ("Rahul Desai", "9800000002", 8000),
    ("Sunita Jadhav", "9800000003", 8000), ("Vikram Shinde", "9800000004", 8000),
    ("Meera Kulkarni", "9800000005", 8000), ("Hotel Annapurna", "9800000006", 25000),
]
MONTHLY_EXPENSES = [
    ("RENT", "Shop rent", 14000, 1), ("SALARY", "Staff wages", 22000, 2),
    ("UTILITIES", "Electricity bill", 4200, 8), ("TRANSPORT", "Delivery fuel", 1800, 15),
]


class Api:
    def __init__(self, base: str):
        self.base = base.rstrip("/")
        self.token = ""

    def call(self, method: str, path: str, body=None):
        request = urllib.request.Request(
            self.base + path,
            method=method,
            data=None if body is None else json.dumps(body).encode(),
            headers={"Content-Type": "application/json", "Authorization": f"Bearer {self.token}"},
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                payload = json.loads(response.read())
        except urllib.error.HTTPError as error:
            sys.exit(f"{method} {path} failed ({error.code}): {error.read().decode()}")
        return payload.get("data", payload)

    def get(self, path):
        return self.call("GET", path)

    def post(self, path, body=None):
        return self.call("POST", path, body or {})


def paise(rupees: float) -> int:
    return int(rupees * 100 + 0.5)


def price_line(quantity: float, price: float, rate: float) -> dict:
    """GST is inside the shelf price; same rounding as the tills."""
    net = paise(quantity * price)
    taxable = int(net / (1 + rate / 100) + 0.5)
    tax = net - taxable
    return {"net": net, "taxable": taxable, "sgst": tax // 2, "cgst": tax - tax // 2}


def financial_year(day: datetime) -> str:
    start = day.year if day.month >= 4 else day.year - 1
    return f"{start % 100:02d}{(start + 1) % 100:02d}"


def plan_bills(rng, products, customers, days, now):
    """Decide every bill first, so purchases can cover exactly what is sold."""
    sellable = [p for p in products if p["popularity"] > 0]
    weights = [p["popularity"] for p in sellable]
    counters = defaultdict(int)
    bills = []
    for offset in range(days - 1, -1, -1):
        day = (now - timedelta(days=offset)).replace(hour=0, minute=0, second=0, microsecond=0)
        growth = 1 + 0.25 * (days - offset) / days
        busy = 1.35 if day.weekday() >= 5 else 1.0
        times = sorted(
            day + timedelta(minutes=rng.triangular(*rng.choice([(480, 780, 600), (990, 1290, 1140)])),
                            seconds=rng.randrange(60))
            for _ in range(int(rng.randint(20, 32) * growth * busy))
        )
        for at in times:
            if at > now:
                break
            lines = []
            wanted = {p["sku"]: p for p in rng.choices(sellable, weights, k=rng.choice([1, 2, 2, 3, 3, 4, 5, 7]))}
            for product in wanted.values():
                quantity = round(rng.uniform(.25, 2.5), 2) if product["is_weighted"] else rng.choice([1, 1, 1, 2, 2, 3])
                lines.append((product, quantity))
            till = rng.choice(["P01", "P01", "P02"])
            counters[till, financial_year(at)] += 1
            number = f"{till}/{financial_year(at)}/{counters[till, financial_year(at)]:06d}"
            customer = rng.choice(customers) if rng.random() < .12 else None
            method = rng.choices(["CASH", "UPI", "CARD"], [44, 47, 9])[0]
            if customer and rng.random() < .2:
                method = "CREDIT"
            bills.append({"at": at, "till": till, "number": number, "lines": lines,
                          "customer": customer, "method": method})
    return bills


def sale_event(bill, cashier_id) -> dict:
    items, totals = [], defaultdict(int)
    for product, quantity in bill["lines"]:
        line = price_line(quantity, product["selling_price"], product["gst_rate"])
        for key, value in line.items():
            totals[key] += value
        items.append({
            "sku": product["sku"], "name": product["name"], "quantity": quantity,
            "unit_price": product["selling_price"], "discount_amount": 0,
            "gst_rate": product["gst_rate"], "line_total": line["net"] / 100,
        })
    customer = bill["customer"]
    return {
        "event_type": "SALE_CREATED",
        "event_id": str(uuid.uuid4()),
        "device_id": bill["till"],
        "occurred_at": bill["at"].astimezone(timezone.utc).isoformat(),
        "payload": {
            "bill_no": bill["number"], "device_id": bill["till"], "cashier_id": cashier_id,
            "customer_id": customer and customer["id"], "customer_name": customer and customer["name"],
            "customer_phone": customer and customer["phone"],
            "subtotal": totals["net"] / 100, "discount_amount": 0,
            "taxable_amount": totals["taxable"] / 100, "cgst_amount": totals["cgst"] / 100,
            "sgst_amount": totals["sgst"] / 100, "grand_total": totals["net"] / 100,
            "payment_method": bill["method"], "items": items,
        },
    }


def buy(api, supplier_id, number, order, expiry_days, now):
    """Order goods and book them in, batch by batch."""
    purchase = api.post("/purchases", {
        "purchase_no": number, "supplier_id": supplier_id, "store_id": STORE,
        "items": [{"product_id": p["id"], "quantity_ordered": quantity,
                   "unit_cost": p["cost_price"], "gst_rate": p["gst_rate"]} for p, quantity in order],
    })
    categories = {p["id"]: p["category"] for p, _ in order}
    batches = []
    for item in purchase["items"]:
        life = expiry_days(categories[item["product_id"]])
        batches.append({
            "purchase_item_id": item["id"],
            "batch_no": f"{number}-{len(batches) + 1:02d}",
            "expiry_date": life and (now + timedelta(days=life)).date().isoformat(),
        })
    api.post(f"/purchases/{purchase['purchase']['id']}/receive", {"batch_assignments": batches})
    return purchase["purchase"]["grand_total"]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--base", default="http://127.0.0.1:8000")
    parser.add_argument("--days", type=int, default=92)
    parser.add_argument("--username", default="admin")
    parser.add_argument("--password", default="admin123")
    args = parser.parse_args()

    rng = random.Random(2026)
    now = datetime.now(shop_zone())
    api = Api(args.base)
    api.token = api.call("POST", "/auth/login", {"username": args.username, "password": args.password})["access_token"]
    if api.get("/products"):
        print("The shop already has products; nothing to do.")
        return

    print("Staff, catalog, suppliers and customers...")
    cashier = api.post("/users", {"username": "cashier", "password": "cashier123",
                                  "full_name": "Priya (Till 1)", "role": "CASHIER"})
    api.post("/users", {"username": "manager", "password": "manager123",
                        "full_name": "Arjun (Manager)", "role": "MANAGER"})

    products = []
    for category, rows in CATALOG.items():
        category_id = api.post("/categories", {"name": category})["id"]
        for sku, name, price, rate, hsn, popularity, margin in rows:
            product = api.post("/products", {
                "sku": sku, "name": name, "barcode": f"890{len(products) + 1:010d}",
                "mrp": price, "selling_price": price, "gst_rate": rate, "hsn_code": hsn,
                "cost_price": round(price / (1 + rate / 100) * (1 - margin), 2),
                "min_stock_level": 10 if popularity < 6 else 25, "category_id": category_id,
                "is_weighted": category == "Fresh", "quantity_precision": 3 if category == "Fresh" else 0,
            })
            products.append({**product, "popularity": popularity, "category": category})

    suppliers = {name: api.post("/suppliers", {"name": name, "phone": f"98111111{i:02d}"})["id"]
                 for i, name in enumerate(SUPPLIERS)}
    customers = [api.post("/customers", {"name": name, "phone": phone, "credit_limit": limit})
                 for name, phone, limit in CUSTOMERS]

    bills = plan_bills(rng, products, customers, args.days, now)
    demand = defaultdict(float)
    for bill in bills:
        for product, quantity in bill["lines"]:
            demand[product["sku"]] += quantity

    print("Buying stock...")
    leftovers = {"COF-100": 0, "PAN-200": 4, "TEA-250": 7, "OIL-1L": 11, "CND-SET": 40}
    for i, (name, categories) in enumerate(SUPPLIERS.items(), 1):
        order = []
        for product in (p for p in products if p["category"] in categories):
            spare = leftovers.get(product["sku"], rng.randint(40, 110))
            quantity = demand[product["sku"]] + spare
            order.append((product, round(quantity, 3) if product["is_weighted"] else int(quantity)))
        total = buy(api, suppliers[name], f"PO-{now.year}-{i:03d}", order, lambda _: None, now)
        api.post(f"/suppliers/{suppliers[name]}/payments",
                 {"amount": round(total * .92, 2), "payment_method": "UPI", "reference": f"NEFT-{i:04d}"})

    print(f"Uploading {len(bills)} bills from two offline tills...")
    for start in range(0, len(bills), 100):
        events = [sale_event(bill, cashier["id"]) for bill in bills[start:start + 100]]
        result = api.post("/sync/push", {"events": events})
        if result["failed"]:
            sys.exit(f"{result['failed']} bills failed: {next(r for r in result['results'] if r.get('error'))}")

    print("Fresh deliveries, expenses, returns and the cash drawer...")
    for i, (name, categories) in enumerate(SUPPLIERS.items(), 11):
        fresh = [p for p in products if p["category"] in categories and p["category"] in SHELF_LIFE_DAYS
                 and p["sku"] not in leftovers]
        if fresh:
            buy(api, suppliers[name], f"PO-{now.year}-{i:03d}",
                [(p, rng.randint(12, 30)) for p in fresh], SHELF_LIFE_DAYS.get, now)

    first = now - timedelta(days=args.days - 1)
    month = first.replace(day=1)
    while month <= now:
        for category, description, amount, day in MONTHLY_EXPENSES:
            due = month.replace(day=day)
            if first.date() <= due.date() <= now.date():
                api.post("/expenses", {"category": category, "description": description, "payment_method": "UPI",
                                       "amount": round(amount * rng.uniform(.95, 1.05)), "expense_date": due.date().isoformat()})
        month = (month + timedelta(days=32)).replace(day=1)

    shift = api.post("/registers", {"opening_cash": 2000, "notes": "Morning float"})
    sold = api.get("/sales?limit=40&payment_method=CASH")
    for sale in rng.sample(sold, min(4, len(sold))):
        item = api.get(f"/sales/{sale['id']}")["items"][0]
        api.post("/returns", {"original_sale_id": sale["id"], "refund_method": "CASH", "reason": "Damaged pack",
                              "items": [{"sale_item_id": item["id"], "quantity": item["quantity"]}]})
    for customer in api.get("/customers"):
        if customer["balance"] > 200:
            api.post(f"/customers/{customer['id']}/payments",
                     {"amount": round(customer["balance"] * .6), "payment_method": "CASH", "notes": "Part payment"})
    expected = api.get(f"/registers/{shift['id']}")["breakdown"]["expected_cash"]
    api.post(f"/registers/{shift['id']}/close", {"actual_cash": max(0, round(expected) - 20), "notes": "Short by a note"})
    api.post("/registers", {"opening_cash": 2000})

    print("\nReady. Sign in as admin / admin123, manager / manager123 or cashier / cashier123.")


if __name__ == "__main__":
    main()
