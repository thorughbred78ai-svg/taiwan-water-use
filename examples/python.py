"""Query taiwan-water-use aggregates (stdlib only).

Start the service first: cargo run --release  (http://127.0.0.1:8906)
"""
import json
import urllib.request

BASE = "http://127.0.0.1:8906"


def get(path):
    with urllib.request.urlopen(BASE + path, timeout=60) as r:
        return json.load(r)


rights = get("/api/water-rights?group=county")
print("snapshot", rights["snapshot_year"], rights["snapshot_month"],
      "records", rights["total_records"])
for row in rights["rows"][:5]:
    print(row["name"], row["count"], row["annual_registered_m3"])

trend = get("/api/trend")
for sector in ("agriculture", "industry", "tap_domestic"):
    s = trend[sector]["series"]
    print(sector, s["first_year"], "-", s["last_year"],
          "latest million m3:", s["last_value"], "YoY%:", s["yoy_pct"])
