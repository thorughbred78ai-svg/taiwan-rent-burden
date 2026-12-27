# SKILL: taiwan-rent-burden

Use when asked about Taiwan county median rents/prices, rent burden, rent-subsidy estimate, or price-to-income ratio.

- Start: `cargo run --release` then http://127.0.0.1:8932 (localhost only, socket activation supported, 600 s idle exit).
- API: see docs/API.md. Data is an aggregated snapshot of the MOI real-price quarterly batch; check `season` in /api/counties and refresh with scripts/refresh_data.py.
- Never present cannot-judge as safe. Social-housing progress covers Taipei-managed projects only (Taipei UDD keyless API, 86 projects); other counties are cannot-judge with official-portal links only, never invent counts.
- Subsidy output is an estimate from the official tier table; eligibility is decided by the authority.
- PWA (v1.4.0): installable manifest + service worker (app-shell precache, API stale-while-revalidate, offline page). Web Push is framework-only: `VAPID_PUBLIC_KEY` env unset/invalid => `cannot_judge`/not enabled; subscriptions are stored only (`PUSH_SUBSCRIPTIONS_FILE` override), server sends nothing, never claim push delivery. Map tiles are not cached.
- OGC (v1.3.0): /ogc (OGC API Features), /wfs (WFS 2.0), /wms (WMS 1.3); collections rent-counties (22 centroids) and social-housing (86, 6 null geometry). QGIS-ready; county points are approximate centroids, not boundaries.
