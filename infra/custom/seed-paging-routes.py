#!/usr/bin/env python3
"""Seed many sample routes, to see the Routes table's pagination.

Logs in as the dev Keycloak test user (same defaults as
seed-dashboard-data.py) and creates routes named <prefix>-001 ... <prefix>-N
in a workspace under the shared domain, through the real `api` service.
Destinations vary in length, some very long, to exercise truncation.

With --clicks it also inserts clickstream rows for these sample routes only,
so the table's Clicks column and its sort-independent counts have data. Only
rows of the sample routes are ever deleted from ClickHouse.

Safe to re-run: links that already exist are skipped.

Usage:
    python3 seed-paging-routes.py                 # 120 routes
    python3 seed-paging-routes.py --count 230 --clicks
    python3 seed-paging-routes.py --delete        # remove the sample routes

If the realm refuses the password login ("Request not allowed"), pass an
access token of a signed-in dashboard session instead, e.g. copied from the
Authorization header of an API request in the browser's dev tools:
    SHORTAS_TOKEN=eyJ... python3 seed-paging-routes.py --clicks
"""

import argparse
import datetime
import importlib.util
import json
import os
import random
import sys

# Reuse the login, HTTP and workspace helpers of the dashboard seed script.
_spec = importlib.util.spec_from_file_location(
    "seed_dashboard_data", os.path.join(os.path.dirname(os.path.abspath(__file__)), "seed-dashboard-data.py")
)
seed = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(seed)

BATCH = 50  # the API creates a batch all-or-nothing

HOSTS = [
    "shop.example.com", "blog.example.com", "docs.example.com", "events.example.com",
    "example.com", "landing.example.org", "campaigns.example.net",
]


def destination(i):
    host = HOSTS[i % len(HOSTS)]
    kind = i % 5
    if kind == 0:
        return f"https://{host}/"
    if kind == 1:
        return f"https://{host}/p/{i}"
    if kind == 2:
        return f"https://{host}/category/item-{i}?utm_source=newsletter&utm_medium=email"
    if kind == 3:
        # Very long: several path segments and a long query string.
        path = "/".join(f"section-{n}" for n in range(1, 9))
        query = "&".join(f"param{n}=value-{i}-{n}" for n in range(1, 10))
        return f"https://{host}/{path}/item-{i}?{query}"
    return f"https://{host}/campaign/{2026 - i % 3}/q{1 + i % 4}/offer-{i}"


def list_all_routes(args, token, workspace_id):
    routes, page = [], 1
    while True:
        resp = seed.http_json(
            "GET",
            f"{args.api_url}/api/v1/routes?workspace_id={workspace_id}&page_size=100&page={page}",
            token,
        ) or {}
        data = resp.get("data", [])
        routes.extend(data)
        total = (resp.get("pagination") or {}).get("total_count", len(routes))
        if not data or len(routes) >= total:
            return routes
        page += 1


def sample_routes(args, routes):
    prefix = f"{args.prefix}-"
    return [r for r in routes if r.get("link", "").startswith(prefix)]


def create(args, token, workspace_id, domain_id):
    existing = {r["link"] for r in sample_routes(args, list_all_routes(args, token, workspace_id))}
    wanted = [
        {
            "link": f"{args.prefix}-{i:03d}",
            "dest": destination(i),
            "domain_id": domain_id,
            "properties": {"workspace_id": workspace_id},
        }
        for i in range(1, args.count + 1)
        if f"{args.prefix}-{i:03d}" not in existing
    ]
    print(f"{len(existing)} sample routes exist; creating {len(wanted)} more")
    for start in range(0, len(wanted), BATCH):
        batch = wanted[start:start + BATCH]
        try:
            seed.http_json("POST", f"{args.api_url}/api/v1/routes/bulk", token, {"routes": batch})
        except RuntimeError as e:
            if "HTTP 402" in str(e):
                raise RuntimeError(
                    f"The plan's route limit was reached after {start} new routes "
                    f"(the API creates a batch all-or-nothing). Use a smaller --count "
                    f"or a plan with more routes.\n{e}"
                ) from None
            raise
        print(f"  created {batch[0]['link']} .. {batch[-1]['link']}")


def delete(args, token, workspace_id):
    ids = [r["id"] for r in sample_routes(args, list_all_routes(args, token, workspace_id))]
    if not ids:
        print("No sample routes to delete")
        return []
    for start in range(0, len(ids), 100):
        seed.http_json("DELETE", f"{args.api_url}/api/v1/routes/bulk", token, {"ids": ids[start:start + 100]})
    print(f"Deleted {len(ids)} sample routes")
    return ids


def ch_in_list(ids):
    return ", ".join("'" + i.replace("\\", "\\\\").replace("'", "\\'") + "'" for i in ids)


def delete_clicks(args, ids):
    if ids:
        seed.clickhouse(
            args,
            f"ALTER TABLE click_stream DELETE WHERE route_id IN ({ch_in_list(ids)}) SETTINGS mutations_sync = 1",
        )


def seed_clicks(args, owner_id, workspace_id, routes):
    ids = [r["id"] for r in routes]
    print(f"Replacing clickstream rows of {len(ids)} sample routes ...")
    delete_clicks(args, ids)
    # A few busy routes, most quiet, some with none at all.
    specs = []
    for r in routes:
        roll = random.random()
        base = 0 if roll < 0.2 else random.randint(1, 4) if roll < 0.8 else random.randint(10, 40)
        if base:
            specs.append((r["id"], r["dest"], base))
    rows = seed.generate_rows(owner_id, workspace_id, specs, args.days)
    if rows:
        payload = "\n".join(json.dumps(row) for row in rows).encode()
        seed.clickhouse(args, "INSERT INTO click_stream FORMAT JSONEachRow", data=payload)
    print(f"Inserted {len(rows)} clickstream rows for {len(specs)} routes")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--keycloak-url", default="http://localhost:8080")
    p.add_argument("--realm", default="shortas-dev")
    p.add_argument("--client-id", default="shortas-api")
    p.add_argument("--client-secret", default="shortas-api-secret")
    p.add_argument("--username", default="testuser")
    p.add_argument("--password", default="testpassword")
    p.add_argument("--api-url", default="http://localhost:8090")
    p.add_argument("--ch-url", default="http://localhost:8123")
    p.add_argument("--ch-user", default="default")
    p.add_argument("--ch-password", default="clickhouse")
    p.add_argument("--ch-database", default="shortas")
    p.add_argument("--workspace-name", default="Marketing Team")
    p.add_argument("--domain-id", default=None, help="Use this domain instead of the shared domain")
    p.add_argument("--count", type=int, default=120, help="How many sample routes there should be")
    p.add_argument("--prefix", default="sample", help="Link prefix of the sample routes")
    p.add_argument("--clicks", action="store_true", help="Also insert clickstream rows for the sample routes")
    p.add_argument("--days", type=int, default=30, help="Days of click history with --clicks")
    p.add_argument("--delete", action="store_true", help="Delete the sample routes (and their clicks) instead")
    args = p.parse_args()

    token = os.environ.get("SHORTAS_TOKEN", "").removeprefix("Bearer ").strip()
    if token:
        print("Using the access token from SHORTAS_TOKEN")
    else:
        print(f"Logging in as {args.username} ...")
        token = seed.get_token(args)
    owner_id = seed.decode_jwt_sub(token)
    workspace_id = seed.ensure_workspace(args, token)

    if args.delete:
        ids = delete(args, token, workspace_id)
        delete_clicks(args, ids)
        return

    if args.domain_id:
        domain_id = args.domain_id
    else:
        domain_id, domain_name = seed.ensure_domain(args, token)
        print(f"Using domain '{domain_name}' ({domain_id})")

    create(args, token, workspace_id, domain_id)

    if args.clicks:
        seed_clicks(args, owner_id, workspace_id, sample_routes(args, list_all_routes(args, token, workspace_id)))

    print()
    print(f"Done. Open the Routes page in workspace '{args.workspace_name}'.")


if __name__ == "__main__":
    try:
        main()
    except RuntimeError as e:
        print(f"error: {e}", file=sys.stderr)
        sys.exit(1)
