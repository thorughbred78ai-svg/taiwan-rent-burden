# Taiwan Rent Burden — See what rent really costs, county by county

> **Pain point:** Renters cannot tell if a price is fair or what subsidy they qualify for. This maps median rents from keyless MOI real-price data, tracks social-housing progress and estimates rent subsidies.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-rent-burden && cd taiwan-rent-burden && cargo run --release → http://127.0.0.1:8932`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣租屋負擔與社會住宅 GIS / Taiwan Rent Burden

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-axum-orange.svg)](https://www.rust-lang.org/)
[![Creator](https://img.shields.io/badge/Creator-HHHuang-blue.svg)](https://github.com/thorughbred78ai-svg)
[![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-rent-burden)](https://github.com/thorughbred78ai-svg/taiwan-rent-burden/releases)

![Screenshot](docs/screenshot.png)

## 中文

非官方開源工具（Creator: HHHuang）：以內政部實價登錄季批次開放資料（免金鑰，data.gov.tw 資料集 18703）聚合各縣市租賃／買賣中位數，提供縣市 GIS 氣泡圖與比較表、租屋負擔試算、300 億元中央擴大租金補貼級距試算、房價所得比與房貸負擔試算、CSV 匯出。

- 資料實測（2026-12-26）：115S3 季批次 zip 可免金鑰下載（約 16 MB、237 檔）；聚合後只保留中位數與筆數，地址與個資欄位匯入時即丟棄、不儲存。
- 社會住宅進度 GIS（v1.1.0）：臺北市都發局免金鑰 BigData API 實測串接 86 案（規劃 24,840 戶；已完工 58、施工中及待開工 11、規劃中 15、都更聯開分回 2；含新北 2 案，6 案無座標只進清單），關鍵字/縣市/區別/進度搜尋＋地圖點選。內政部 pip.moi.gov.tw 程式存取被 WAF 拒絕、臺中開放資料 API 需授權且無座標（2026-12-26 實測），其他縣市只提供官方入口，無法判讀、不假造。
- PWA 離線＋推播框架（v1.4.0）：`manifest.webmanifest`（雙語名稱、原創 PNG icons）可安裝到主畫面；Service Worker 快取 app shell、API stale-while-revalidate、離線頁提示，安裝提示 UI 與離線橫幅雙語。地圖圖磚/CDN 不快取，離線地圖可能空白，表格與試算用快取（可能過期）。Web Push 僅框架：VAPID 公鑰由環境變數 `VAPID_PUBLIC_KEY` 讀取，未設定或無效時誠實標示 `cannot_judge`／未啟用；訂閱只儲存（預設 `~/.local/state/taiwan-rent-burden/push-subscriptions.json`，mode 600，可用 `PUSH_SUBSCRIPTIONS_FILE` 改路徑、設空字串改記憶體），伺服器不發送推播，絕不假造推播成功。PWA 需 HTTPS 或 localhost 安全內容。 金鑰產生與寄送端現況見 [docs/VAPID.md](docs/VAPID.md)。
- OGC 服務（v1.3.0）：OGC API Features（`/ogc`、`/ogc/collections`）＋ WFS 2.0（`/wfs`）＋ WMS 1.3（`/wms`，SVG/BMP、GetFeatureInfo），2 collections：`rent-counties`（22 縣市中心點，中位租金/房價）與 `social-housing`（86 案，6 案無座標 geometry 為 null、不假造）；支援 bbox/limit/offset/q/county/district/progress 篩選，可接 QGIS。縣市點為概略中心、非行政界線。
- 無法判讀絕不標示安全；補貼與負擔皆為試算，資格與核定以主管機關為準。補貼級距區有行政區例外，可自行覆寫 A/B/C/D。
- 執行：`cargo run --release` 後開啟 http://127.0.0.1:8932 （僅綁本機）。systemd socket activation 範例在 `systemd/`，閒置 600 秒自動退出（`IDLE_TIMEOUT_SECS=0` 停用）。
- 更新資料：`python3 scripts/refresh_data.py 115S3`（換季代碼）；社宅：`python3 scripts/refresh_social.py`。

## English

Unofficial open-source tool (Creator: HHHuang): aggregates county rent/sale medians from the Ministry of the Interior real-price registry quarterly batch (keyless, data.gov.tw dataset 18703), with a county GIS bubble map and comparison table, rent-burden calculator, NT$30bn rent-subsidy tier estimate, price-to-income and mortgage-burden calculator, and CSV export.

- Verified live 2026-12-26: the 115S3 quarterly zip downloads without a key (~16 MB, 237 files); only medians and counts are kept, address/personal columns are dropped at ingest and never stored.
- Social-housing progress GIS (v1.1.0): Taipei UDD keyless BigData API connected live, 86 projects (24,840 planned households; 58 completed, 11 under construction/pending, 15 planning, 2 urban-renewal shareback; incl. 2 in New Taipei, 6 without coordinates are list-only), keyword/county/district/progress search plus map popups. MOI pip.moi.gov.tw rejects programmatic access (WAF) and Taichung open-data API requires auth with no coordinates (probed 2026-12-26); other counties are official-portal links only, cannot-judge, never invented.
- PWA offline + push framework (v1.4.0): installable `manifest.webmanifest` (bilingual name, original PNG icons); service worker precaches the app shell, API stale-while-revalidate, offline page, bilingual install prompt and offline banner. Map tiles/CDN are not cached, so offline maps may be blank while tables/calculators use cached data (may be stale). Web Push is framework-only: the VAPID public key comes from the `VAPID_PUBLIC_KEY` environment variable; unset/invalid is honestly `cannot_judge` / not enabled. Subscriptions are stored only (default `~/.local/state/taiwan-rent-burden/push-subscriptions.json`, mode 600; override with `PUSH_SUBSCRIPTIONS_FILE`, empty string = memory only); the server sends no pushes and never fakes delivery. PWA requires HTTPS or localhost (secure context). Key generation and honest sender status: [docs/VAPID.md](docs/VAPID.md).
- OGC services (v1.3.0): OGC API Features (`/ogc`, `/ogc/collections`), WFS 2.0 (`/wfs`) and WMS 1.3 (`/wms`, SVG/BMP, GetFeatureInfo) with 2 collections: `rent-counties` (22 county centroids, median rent/price) and `social-housing` (86 projects; 6 without coordinates keep null geometry, never invented). Supports bbox/limit/offset/q/county/district/progress filters; QGIS-ready. County points are approximate centroids, not boundaries.
- Cannot-judge is never marked safe; subsidy and burden figures are estimates, eligibility and approval rest with the authority. District-level subsidy exceptions exist; zone A/B/C/D is user-overridable.
- Run: `cargo run --release`, open http://127.0.0.1:8932 (localhost only). systemd socket-activation units in `systemd/`; exits after 600 s idle (`IDLE_TIMEOUT_SECS=0` disables).
- Refresh data: `python3 scripts/refresh_data.py 115S3` (change the season code); social housing: `python3 scripts/refresh_social.py`.

## Docs

[API](docs/API.md) · [SKILL](SKILL.md) · [MCP status](mcp/README.md) · [Security](SECURITY.md) · [Build](docs/BUILD.md) · [Privacy](docs/PRIVACY.md) · [SBOM](docs/SBOM.md) · [Audit](docs/AUDIT.md) · [Signing](docs/SIGNING.md) · [Telegram example](telegram/README.md)

## 地圖引擎 / Map engine

- 繁體中文：互動地圖使用 MapLibre GL JS 4.7.1 與 OpenFreeMap 向量圖磚（OpenStreetMap 資料）；NLSC 臺灣通用電子地圖與 WMS 疊圖仍可切換。縮放、拖曳、popup 與搜尋行為維持不變；無資料或無法判讀時不標示安全。
- English: Interactive maps use MapLibre GL JS 4.7.1 with OpenFreeMap vector tiles (OpenStreetMap data); NLSC e-Map raster and WMS overlays remain switchable. Zoom, pan, popups and search are preserved; missing or cannot-judge data is never shown as safe.

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。PMTiles：`GET /api/pmtiles` 目前 cannot_judge（writer 已納入、collection 未接線，絕不回空檔）。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
