# 台灣租屋負擔與社會住宅 GIS / Taiwan Rent Burden

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-axum-orange.svg)](https://www.rust-lang.org/)
[![Creator](https://img.shields.io/badge/Creator-HHHuang-blue.svg)](https://github.com/thorughbred78ai-svg)
[![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-rent-burden)](https://github.com/thorughbred78ai-svg/taiwan-rent-burden/releases)

![Screenshot](docs/screenshot.png)

## 中文

非官方開源工具（Creator: HHHuang）：以內政部實價登錄季批次開放資料（免金鑰，data.gov.tw 資料集 18703）聚合各縣市租賃／買賣中位數，提供縣市 GIS 氣泡圖與比較表、租屋負擔試算、300 億元中央擴大租金補貼級距試算、房價所得比與房貸負擔試算、CSV 匯出。

- 資料實測（2026-12-26）：115S3 季批次 zip 可免金鑰下載（約 16 MB、237 檔）；聚合後只保留中位數與筆數，地址與個資欄位匯入時即丟棄、不儲存。
- 社會住宅：同日實測未驗證到免金鑰結構化資料源（pip.moi.gov.tw 探測回 403），故只提供官方入口連結，不顯示、不假造戶數，狀態標示無法判讀。
- 無法判讀絕不標示安全；補貼與負擔皆為試算，資格與核定以主管機關為準。補貼級距區有行政區例外，可自行覆寫 A/B/C/D。
- 執行：`cargo run --release` 後開啟 http://127.0.0.1:8932 （僅綁本機）。systemd socket activation 範例在 `systemd/`，閒置 600 秒自動退出（`IDLE_TIMEOUT_SECS=0` 停用）。
- 更新資料：`python3 scripts/refresh_data.py 115S3`（換季代碼）。

## English

Unofficial open-source tool (Creator: HHHuang): aggregates county rent/sale medians from the Ministry of the Interior real-price registry quarterly batch (keyless, data.gov.tw dataset 18703), with a county GIS bubble map and comparison table, rent-burden calculator, NT$30bn rent-subsidy tier estimate, price-to-income and mortgage-burden calculator, and CSV export.

- Verified live 2026-12-26: the 115S3 quarterly zip downloads without a key (~16 MB, 237 files); only medians and counts are kept, address/personal columns are dropped at ingest and never stored.
- Social housing: no keyless structured feed was verified the same day (pip.moi.gov.tw probe returned 403), so only official portal links are provided; no unit counts are shown or invented, status is cannot-judge.
- Cannot-judge is never marked safe; subsidy and burden figures are estimates, eligibility and approval rest with the authority. District-level subsidy exceptions exist; zone A/B/C/D is user-overridable.
- Run: `cargo run --release`, open http://127.0.0.1:8932 (localhost only). systemd socket-activation units in `systemd/`; exits after 600 s idle (`IDLE_TIMEOUT_SECS=0` disables).
- Refresh data: `python3 scripts/refresh_data.py 115S3` (change the season code).

## Docs

[API](docs/API.md) · [SKILL](SKILL.md) · [MCP status](mcp/README.md) · [Security](SECURITY.md) · [Build](docs/BUILD.md) · [Privacy](docs/PRIVACY.md) · [SBOM](docs/SBOM.md) · [Audit](docs/AUDIT.md) · [Signing](docs/SIGNING.md) · [Telegram example](telegram/README.md)
