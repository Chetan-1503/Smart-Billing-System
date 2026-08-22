"""Concurrent load test against the Rust API.

Usage: python load_test.py [--workers 8] [--requests 200] [--base http://127.0.0.1:8000]

Measures p50/p95/p99 latency and requests/sec across read-heavy endpoints.
Stdlib only — no third-party dependencies.
"""

from __future__ import annotations

import argparse
import json
import statistics
import threading
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor

ENDPOINTS = [
    "/products",
    "/inventory",
    "/reports/sales?limit=30",
    "/sales",
    "/suppliers",
]


def http_json(url: str, token: str | None = None) -> tuple[int, float]:
    req = urllib.request.Request(url)
    if token:
        req.add_header("Authorization", f"Bearer {token}")
    start = time.perf_counter()
    try:
        with urllib.request.urlopen(req, timeout=15) as res:
            res.read()
            code = res.status
    except urllib.error.HTTPError as e:
        code = e.code
    elapsed_ms = (time.perf_counter() - start) * 1000
    return code, elapsed_ms


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--requests", type=int, default=200, help="total requests")
    parser.add_argument("--base", default="http://127.0.0.1:8000")
    args = parser.parse_args()

    login_body = json.dumps({"username": "admin", "password": "admin123"}).encode()
    req = urllib.request.Request(
        f"{args.base}/auth/login",
        data=login_body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=15) as res:
        token = json.loads(res.read())["access_token"]
    print(f"Authenticated OK. Firing {args.requests} requests with {args.workers} workers...")

    latencies: list[float] = []
    errors = 0
    lock = threading.Lock()

    def worker(n: int) -> None:
        nonlocal errors
        for i in range(n):
            ep = ENDPOINTS[i % len(ENDPOINTS)]
            code, ms = http_json(f"{args.base}{ep}", token)
            with lock:
                latencies.append(ms)
                if code != 200:
                    errors += 1

    started = time.perf_counter()
    per_worker = (args.requests + args.workers - 1) // args.workers
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        list(pool.map(worker, [per_worker] * args.workers))
    elapsed = time.perf_counter() - started

    latencies.sort()
    total = len(latencies)

    def pct(p: float) -> float:
        idx = min(total - 1, int(round(p * (total - 1))))
        return latencies[idx]

    print("\n===== LOAD TEST RESULTS =====")
    print(f"Requests:     {total}")
    print(f"Concurrency:  {args.workers}")
    print(f"Duration:     {elapsed:.2f}s")
    print(f"Throughput:   {total / elapsed:.1f} req/s")
    print(f"Errors:       {errors}")
    print(f"Latency p50:  {pct(0.50):.1f}ms")
    print(f"Latency p95:  {pct(0.95):.1f}ms")
    print(f"Latency p99:  {pct(0.99):.1f}ms")
    print(f"Mean:         {statistics.mean(latencies):.1f}ms")

    if errors > 0 or pct(0.95) > 1000:
        print("RESULT: FAILED (errors or p95 > 1s)")
        raise SystemExit(1)
    print("RESULT: PASSED")


if __name__ == "__main__":
    main()
