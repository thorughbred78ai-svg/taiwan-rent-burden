# SKILL: taiwan-rent-burden

Use when asked about Taiwan county median rents/prices, rent burden, rent-subsidy estimate, or price-to-income ratio.

- Start: `cargo run --release` then http://127.0.0.1:8932 (localhost only, socket activation supported, 600 s idle exit).
- API: see docs/API.md. Data is an aggregated snapshot of the MOI real-price quarterly batch; check `season` in /api/counties and refresh with scripts/refresh_data.py.
- Never present cannot-judge as safe. Social-housing unit counts are not available from a verified keyless feed; link official portals only.
- Subsidy output is an estimate from the official tier table; eligibility is decided by the authority.
