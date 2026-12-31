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
| `GET /manifest.webmanifest` | PWA manifest (bilingual name, original PNG icons) |
| `GET /sw.js` | Service worker: app-shell precache, API stale-while-revalidate, offline fallback, push display |
| `GET /offline.html` | Bilingual offline page |
| `GET /icons/icon-192.png` / `icon-512.png` / `icon-maskable-512.png` | PWA icons |
| `GET /api/push/config` | Web Push config: `push_enabled`, `vapid_public_key` (from `VAPID_PUBLIC_KEY` env), `verdict` (`configured` / `cannot_judge`), `sending: not_implemented` |
| `POST /api/push/subscribe` | Store a PushSubscription (https endpoint + keys validated); 503 `cannot_judge` when VAPID unset. Stored only, never sent to |
| `POST /api/push/unsubscribe` | Remove a stored subscription by `endpoint` |

| `GET /ogc` | OGC API - Features landing page |
| `GET /ogc/conformance` | OGC conformance classes |
| `GET /ogc/collections` | 2 collections: `rent-counties` (22), `social-housing` (86) |
| `GET /ogc/collections/{id}` | One collection metadata |
| `GET /ogc/collections/{id}/items?bbox=minLon,minLat,maxLon,maxLat&limit=&offset=&q=&county=&district=&progress=` | GeoJSON features (CRS84); null geometry kept for 6 social-housing projects without coordinates |
| `GET /ogc/collections/{id}/items/{fid}` | One GeoJSON feature (county code e.g. `a`, or `sh-001`) |
| `GET /wfs?service=WFS&version=2.0.0&request=GetCapabilities` | WFS 2.0 capabilities |
| `GET /wfs?service=WFS&version=2.0.0&request=DescribeFeatureType` | WFS feature schema (XSD) |
| `GET /wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=rentburden:rent-counties&bbox=&count=&startIndex=&outputFormat=application/geo+json` | WFS GetFeature, GML (default) or GeoJSON; `typeNames=all` for both |
| `GET /wms?service=WMS&version=1.3.0&request=GetCapabilities` | WMS 1.3 capabilities |
| `GET /wms?service=WMS&version=1.3.0&request=GetMap&layers=rent-counties,social-housing&crs=CRS:84&bbox=118,21,122.1,26.5&width=800&height=600&format=image/svg+xml` | WMS GetMap (SVG or BMP; EPSG:4326 uses lat,lon axis order) |
| `GET /wms?service=WMS&version=1.3.0&request=GetFeatureInfo&layers=social-housing&crs=CRS:84&bbox=&width=&height=&i=&j=` | Nearest feature within 12 px as GeoJSON |

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。PMTiles：`GET /api/pmtiles` 目前 cannot_judge（writer 已納入、collection 未接線，絕不回空檔）。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
