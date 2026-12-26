# API

Base: `http://127.0.0.1:8932` (localhost only)

| Endpoint | Description |
|---|---|
| `GET /` | Bilingual UI (zh-TW / English) |
| `GET /api/health` | Health check |
| `GET /api/counties` | All 22 counties: medians, counts, centroids, districts, season |
| `GET /api/county?code=h` | One county by registry code (h = Taoyuan) |
| `GET /api/compare?a=a&b=h` | Two counties side by side |
| `GET /api/calc/rent-burden?rent=15000&income=50000` | Rent burden % and band; invalid input => `cannot_judge` |
| `GET /api/calc/subsidy?zone=B&level=3&rent=15000&kind=single_youth&children=0` | Subsidy estimate (zone A-D, level 1-3, kind: none/single_youth/newlywed_pre2026/newlywed_2026/children_pre2026/children_2026/economic/social) |
| `GET /api/calc/affordability?price=10000000&annual_income=1032200&loan_ratio_pct=70&rate_pct=2.309&years=20` | Price-to-income, monthly payment, mortgage burden |
| `GET /api/export.csv` | County table CSV |
| `GET /api/social-housing?q=&county=&district=&progress=` | Taipei social-housing projects (86), keyword/county/district/progress filters |
| `GET /api/social-housing/stats` | Totals by progress/district and coverage note |
| `GET /api/sources` | Data sources and verification status |
