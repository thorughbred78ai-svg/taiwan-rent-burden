use axum::{extract::{Path, Query, State}, http::{header, StatusCode}, response::{Html, IntoResponse, Response}, routing::{get, post}, Json, Router};
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex}, time::{Duration, SystemTime, UNIX_EPOCH}};

#[cfg(feature = "mimalloc")]
service_core::define_global_allocator!();

mod ai_feature;
mod ai_status;
#[allow(dead_code)]
mod pmtiles;
static DATA: &str = include_str!("../data/counties.json");
static SOCIAL: &str = include_str!("../data/social_housing.json");
static MANIFEST: &str = include_str!("manifest.webmanifest");
static SW_JS: &str = include_str!("sw.js");
static OFFLINE: &str = include_str!("offline.html");
static ICON_192: &[u8] = include_bytes!("icons/icon-192.png");
static ICON_512: &[u8] = include_bytes!("icons/icon-512.png");
static ICON_MASKABLE_512: &[u8] = include_bytes!("icons/icon-maskable-512.png");
static LAST: AtomicU64 = AtomicU64::new(0);
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn touch() { LAST.store(now(), Ordering::Relaxed); }
fn data() -> Value { serde_json::from_str(DATA).unwrap_or(json!({"counties":[]})) }
fn counties() -> Vec<Value> { data()["counties"].as_array().cloned().unwrap_or_default() }
fn find(code: &str) -> Option<Value> { counties().into_iter().find(|c| c["code"].as_str() == Some(code)) }
fn qf(q: &HashMap<String,String>, k: &str) -> f64 { q.get(k).and_then(|v| v.parse().ok()).unwrap_or(0.0) }


/// Rent burden: rent / monthly income. Missing/invalid input => cannot_judge, never "safe".
pub fn rent_burden(rent: f64, income: f64) -> (Option<f64>, &'static str) {
    if rent <= 0.0 || income <= 0.0 || !rent.is_finite() || !income.is_finite() { return (None, "cannot_judge"); }
    let r = rent / income * 100.0;
    let v = if r <= 30.0 { "within_30" } else if r <= 40.0 { "30_to_40" } else if r <= 50.0 { "40_to_50" } else { "over_50" };
    (Some((r*100.0).round()/100.0), v)
}
/// Monthly payment, equal principal+interest.
pub fn monthly_payment(principal: f64, annual_rate_pct: f64, years: f64) -> Option<f64> {
    if principal <= 0.0 || years <= 0.0 || annual_rate_pct < 0.0 { return None; }
    let n = years * 12.0; let r = annual_rate_pct / 100.0 / 12.0;
    if r == 0.0 { return Some(principal / n); }
    Some(principal * r * (1.0+r).powf(n) / ((1.0+r).powf(n) - 1.0))
}
/// 300億元中央擴大租金補貼 base caps by zone (A Taipei, B high, C mid, D other) and level 1..3.
/// Source: 行政院公報 2026-01-09 / 2026-10-13 tables. District exceptions exist; zone is user-overridable.
pub fn subsidy_base(zone: &str, level: u32) -> Option<f64> {
    let t: [f64;3] = match zone { "A" => [8000.,5000.,3000.], "B" => [5000.,4000.,2400.],
        "C" => [4000.,3600.,2200.], "D" => [3600.,3200.,2000.], _ => return None };
    t.get((level.checked_sub(1)?) as usize).copied()
}
pub fn subsidy_multiplier(kind: &str, children: u32) -> f64 {
    match kind {
        "single_youth" => 1.2, "newlywed_pre2026" => 1.3, "newlywed_2026" => 1.5,
        "children_pre2026" => match children { 0=>1.0, 1=>1.4, 2=>1.6, n=>1.8 + 0.2*((n-3) as f64) },
        "children_2026" => match children { 0=>1.0, 1=>2.0, 2=>2.5, _=>3.0 },
        "economic" => 1.4, "social" => 1.2, _ => 1.0,
    }
}
pub fn subsidy(zone:&str, level:u32, rent:f64, kind:&str, children:u32) -> Option<(f64,f64,f64)> {
    let base = subsidy_base(zone, level)?; if rent <= 0.0 { return None; }
    let m = subsidy_multiplier(kind, children);
    Some((base, m, (base*m).min(rent)))
}

async fn index() -> Html<&'static str> { touch(); Html(INDEX) }
async fn health() -> Json<Value> { touch(); Json(json!({"status":"ok","service":"taiwan-rent-burden","version":env!("CARGO_PKG_VERSION"),"port":8932,"pwa":true,"push_enabled":vapid_public_key().is_some(),"push_sending":"not_implemented"})) }

// ---- PWA (v1.4.0): manifest, service worker, offline page, Web Push framework ----
// Push is a framework only: subscriptions are stored, never sent to.
// Without a valid VAPID_PUBLIC_KEY the feature is cannot_judge / not enabled;
// no push success is ever claimed (sending = "not_implemented").
fn is_base64url(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '=')
}
/// VAPID public key: base64url uncompressed P-256 point (65 bytes => 87 chars).
pub fn valid_vapid_key(s: &str) -> bool {
    (80..=120).contains(&s.len()) && is_base64url(s)
}
pub fn vapid_public_key() -> Option<String> {
    std::env::var("VAPID_PUBLIC_KEY").ok()
        .map(|v| v.trim().to_string())
        .filter(|v| valid_vapid_key(v))
}
/// Validate + normalize a PushSubscription JSON. Endpoint must be https
/// (http allowed only for loopback testing); keys must be base64url.
pub fn validate_subscription(v: &Value) -> Result<Value, &'static str> {
    let endpoint = v["endpoint"].as_str().ok_or("missing_endpoint")?;
    if endpoint.len() > 2048 || endpoint.chars().any(|c| c.is_whitespace()) {
        return Err("invalid_endpoint");
    }
    let ok_scheme = endpoint.starts_with("https://")
        || endpoint.starts_with("http://127.0.0.1")
        || endpoint.starts_with("http://localhost");
    if !ok_scheme { return Err("endpoint_must_be_https"); }
    let p256dh = v["keys"]["p256dh"].as_str().ok_or("missing_p256dh")?;
    let auth = v["keys"]["auth"].as_str().ok_or("missing_auth")?;
    for k in [p256dh, auth] {
        if !(10..=512).contains(&k.len()) || !is_base64url(k) { return Err("invalid_key"); }
    }
    Ok(json!({"endpoint": endpoint,
              "expirationTime": v["expirationTime"].clone(),
              "keys": {"p256dh": p256dh, "auth": auth}}))
}
/// Insert or replace by endpoint. Returns true when newly added.
pub fn upsert_subscription(list: &mut Vec<Value>, sub: Value) -> bool {
    let ep = sub["endpoint"].as_str().unwrap_or("").to_string();
    if let Some(slot) = list.iter_mut().find(|x| x["endpoint"].as_str() == Some(&ep)) {
        *slot = sub; false
    } else { list.push(sub); true }
}
pub fn remove_subscription(list: &mut Vec<Value>, endpoint: &str) -> bool {
    let before = list.len();
    list.retain(|x| x["endpoint"].as_str() != Some(endpoint));
    list.len() != before
}
pub struct PushState { subs: Mutex<Vec<Value>>, file: Option<PathBuf> }
fn push_subscriptions_file() -> Option<PathBuf> {
    if let Ok(v) = std::env::var("PUSH_SUBSCRIPTIONS_FILE") {
        let v = v.trim().to_string();
        return if v.is_empty() { None } else { Some(PathBuf::from(v)) };
    }
    std::env::var("HOME").ok().filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".local/state/taiwan-rent-burden/push-subscriptions.json"))
}
fn load_push_state() -> Arc<PushState> {
    let file = push_subscriptions_file();
    let mut subs: Vec<Value> = Vec::new();
    if let Some(f) = &file {
        if let Ok(text) = std::fs::read_to_string(f) {
            match serde_json::from_str::<Vec<Value>>(&text) {
                Ok(v) => subs = v.into_iter()
                    .filter_map(|x| validate_subscription(&x).ok()).collect(),
                Err(_) => eprintln!("warning: push subscriptions file unreadable/corrupt; starting empty"),
            }
        }
    }
    Arc::new(PushState { subs: Mutex::new(subs), file })
}
/// Persist subscriptions (mode 600 on Unix). Returns storage label; the
/// endpoint values are never logged or returned by any API.
fn persist_push(state: &PushState, list: &[Value]) -> &'static str {
    let Some(file) = &state.file else { return "memory_only" };
    let write = (|| -> std::io::Result<()> {
        if let Some(parent) = file.parent() { std::fs::create_dir_all(parent)?; }
        let tmp = file.with_extension(format!("json.tmp{}", std::process::id()));
        std::fs::write(&tmp, serde_json::to_string(list).unwrap_or_else(|_| "[]".into()))?;
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, file)
    })();
    if write.is_ok() { "file" } else { "memory_only_persist_failed" }
}
async fn manifest() -> Response {
    touch();
    ([(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
      (header::CACHE_CONTROL, "public, max-age=3600")], MANIFEST).into_response()
}
async fn sw_js() -> Response {
    touch();
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
      (header::CACHE_CONTROL, "no-cache"),
      (header::HeaderName::from_static("service-worker-allowed"), "/")], SW_JS).into_response()
}
async fn offline_page() -> Html<&'static str> { touch(); Html(OFFLINE) }
async fn icon(Path(name): Path<String>) -> Response {
    touch();
    let bytes: &[u8] = match name.as_str() {
        "icon-192.png" => ICON_192,
        "icon-512.png" => ICON_512,
        "icon-maskable-512.png" => ICON_MASKABLE_512,
        _ => return (StatusCode::NOT_FOUND,
                     Json(json!({"error":"icon_not_found","verdict":"cannot_judge"}))).into_response(),
    };
    ([(header::CONTENT_TYPE, "image/png"),
      (header::CACHE_CONTROL, "public, max-age=86400")], bytes).into_response()
}
async fn api_push_config() -> Json<Value> {
    touch();
    match vapid_public_key() {
        Some(key) => Json(json!({"push_enabled": true, "vapid_public_key": key,
            "verdict": "configured", "sending": "not_implemented",
            "note": "Subscriptions are stored only; this server does not send pushes yet. No push delivery is claimed."})),
        None => Json(json!({"push_enabled": false, "vapid_public_key": null,
            "verdict": "cannot_judge", "sending": "not_implemented",
            "note": "VAPID_PUBLIC_KEY is not set or invalid; Web Push is not enabled. Set a valid VAPID public key to enable subscription storage. Sending is not implemented."})),
    }
}
async fn api_push_subscribe(State(state): State<Arc<PushState>>, Json(body): Json<Value>) -> impl IntoResponse {
    touch();
    if vapid_public_key().is_none() {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"stored": false,
            "push_enabled": false, "verdict": "cannot_judge", "sending": "not_implemented",
            "note": "VAPID_PUBLIC_KEY is not set or invalid; push is not enabled and nothing was stored."}))).into_response();
    }
    let sub = match validate_subscription(&body) {
        Ok(v) => v,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({"stored": false,
            "error": e, "verdict": "cannot_judge", "sending": "not_implemented"}))).into_response(),
    };
    let mut list = state.subs.lock().unwrap_or_else(|e| e.into_inner());
    let is_new = upsert_subscription(&mut list, sub);
    let storage = persist_push(&state, &list);
    let count = list.len();
    Json(json!({"stored": true, "already_existed": !is_new, "subscriptions": count,
        "storage": storage, "verdict": "stored_not_sent", "sending": "not_implemented",
        "note": "Subscription stored only; no push was sent and none will be sent until a sender is implemented."})).into_response()
}
async fn api_push_unsubscribe(State(state): State<Arc<PushState>>, Json(body): Json<Value>) -> impl IntoResponse {
    touch();
    let endpoint = body["endpoint"].as_str().unwrap_or("");
    if endpoint.is_empty() {
        return (StatusCode::BAD_REQUEST, Json(json!({"removed": false,
            "error": "missing_endpoint", "verdict": "cannot_judge"}))).into_response();
    }
    let mut list = state.subs.lock().unwrap_or_else(|e| e.into_inner());
    let removed = remove_subscription(&mut list, endpoint);
    let storage = persist_push(&state, &list);
    Json(json!({"removed": removed, "subscriptions": list.len(), "storage": storage,
        "sending": "not_implemented"})).into_response()
}

async fn api_counties() -> Json<Value> { touch(); Json(data()) }
async fn api_sources() -> Json<Value> { touch(); Json(json!({"sources":[
 {"name":"MOI real-price registry quarterly batch (plvr.land.moi.gov.tw / data.gov.tw dataset 18703)","key_required":false,"status":"verified_live_2026-12-26","note":"Aggregated medians only; address and personal columns dropped at ingest."},
 {"name":"Rent subsidy tiers (Executive Yuan Gazette 2026-01-09, 2026-10-13)","key_required":false,"status":"verified_official_table","note":"District-level exceptions exist; zone can be overridden. Final approval is by the authority."},
 {"name":"Taipei social-housing progress (UDD BigData API hms.udd.gov.taipei/api/BigData/project)","key_required":false,"status":"verified_live_2026-12-26","note":"86 Taipei-managed projects with district/address/coords/planned households/persons/floors/progress; snapshot in data/social_housing.json, refresh via scripts/refresh_social.py."},
 {"name":"MOI social-housing progress (pip.moi.gov.tw/Publicize/Info/B5010?mode=7)","key_required":false,"status":"cannot_judge","note":"Programmatic access WAF-rejected on probe 2026-12-26 (Request Rejected). Official portal link only; no counts invented."},
 {"name":"Taichung social-housing sites (opendata.taichung.gov.tw dataset, Swagger api-docs)","key_required":true,"status":"cannot_judge","note":"Open-data API returned NO_AUTH on probe 2026-12-26 and the dataset has land parcels/areas without coordinates (metadata updated 2024-12-18). Official portal link only."},
 {"name":"DGBAS household income","key_required":false,"status":"user_input","note":"No keyless county income API verified; ratios use income you enter. Nothing is pre-filled as official."}
]})) }
async fn api_county(Query(q): Query<HashMap<String,String>>) -> impl IntoResponse {
    touch(); let code = q.get("code").cloned().unwrap_or_default();
    match find(&code) { Some(c) => Json(json!({"county":c})).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({"error":"county_not_found","verdict":"cannot_judge"}))).into_response() }
}
async fn api_compare(Query(q): Query<HashMap<String,String>>) -> impl IntoResponse {
    touch(); let a = find(q.get("a").map(|s|s.as_str()).unwrap_or(""));
    let b = find(q.get("b").map(|s|s.as_str()).unwrap_or(""));
    match (a,b) { (Some(a),Some(b)) => Json(json!({"a":a,"b":b})).into_response(),
        _ => (StatusCode::NOT_FOUND, Json(json!({"error":"county_not_found","verdict":"cannot_judge"}))).into_response() }
}
async fn api_burden(Query(q): Query<HashMap<String,String>>) -> Json<Value> {
    touch(); let (pct, v) = rent_burden(qf(&q,"rent"), qf(&q,"income"));
    Json(json!({"rent_burden_pct":pct,"verdict":v,"note":"cannot_judge is never safe; enter positive rent and income."}))
}
async fn api_subsidy(Query(q): Query<HashMap<String,String>>) -> Json<Value> {
    touch(); let zone = q.get("zone").cloned().unwrap_or_else(||"D".into());
    let level: u32 = q.get("level").and_then(|v|v.parse().ok()).unwrap_or(0);
    let children: u32 = q.get("children").and_then(|v|v.parse().ok()).unwrap_or(0);
    let kind = q.get("kind").cloned().unwrap_or_else(||"none".into());
    match subsidy(&zone, level, qf(&q,"rent"), &kind, children) {
        Some((base,m,amt)) => Json(json!({"base_cap_twd":base,"multiplier":m,"estimated_monthly_twd":amt,"verdict":"estimate_only","note":"Estimate from official tier table; eligibility and final amount are decided by the authority. District exceptions may lower the cap."})),
        None => Json(json!({"estimated_monthly_twd":null,"verdict":"cannot_judge"})) }
}
async fn api_afford(Query(q): Query<HashMap<String,String>>) -> Json<Value> {
    touch(); let price=qf(&q,"price"); let income=qf(&q,"annual_income");
    let ratio = if price>0.0 && income>0.0 { Some(((price/income)*100.0).round()/100.0) } else { None };
    let loan = price * qf(&q,"loan_ratio_pct")/100.0;
    let pay = monthly_payment(loan, qf(&q,"rate_pct"), qf(&q,"years"));
    let burden = match (pay, income) { (Some(p), i) if i>0.0 => Some(((p/(i/12.0))*10000.0).round()/100.0), _ => None };
    let verdict = if ratio.is_none() { "cannot_judge" } else { "estimate_only" };
    Json(json!({"price_to_income_ratio":ratio,"loan_twd":if loan>0.0{Some(loan)}else{None},"monthly_payment_twd":pay.map(|p|p.round()),"mortgage_burden_pct":burden,"verdict":verdict}))
}

fn social_doc() -> Value { serde_json::from_str(SOCIAL).unwrap_or(json!({"projects":[]})) }
/// Filter social-housing projects; empty filter = match all. Keyword matches name/address/district.
pub fn filter_social(projects: &[Value], q: &str, county: &str, district: &str, progress: &str) -> Vec<Value> {
    projects.iter().filter(|x| {
        (county.is_empty() || x["county_zh"].as_str() == Some(county) || x["county_en"].as_str() == Some(county))
        && (district.is_empty() || x["district_zh"].as_str() == Some(district) || x["district_en"].as_str() == Some(district))
        && (progress.is_empty() || x["progress_zh"].as_str() == Some(progress) || x["progress_en"].as_str() == Some(progress))
        && (q.is_empty() || ["name_zh","address_zh","district_zh","county_zh"].iter()
            .any(|k| x[*k].as_str().unwrap_or("").contains(q)))
    }).cloned().collect()
}
async fn api_social(Query(q): Query<HashMap<String,String>>) -> Json<Value> {
    touch(); let doc = social_doc();
    let all = doc["projects"].as_array().cloned().unwrap_or_default();
    let g = |k: &str| q.get(k).cloned().unwrap_or_default();
    let hits = filter_social(&all, &g("q"), &g("county"), &g("district"), &g("progress"));
    Json(json!({"fetched":doc["fetched"],"source":doc["source"],"note":doc["note"],
        "total":all.len(),"count":hits.len(),"projects":hits}))
}
async fn api_social_stats() -> Json<Value> {
    touch(); let doc = social_doc();
    Json(json!({"fetched":doc["fetched"],"source":doc["source"],"stats":doc["stats"],
        "no_coords_map_excluded":doc["no_coords_map_excluded"],
        "coverage":"Taipei-managed projects only; other counties cannot_judge, official portals only."}))
}

async fn api_csv() -> impl IntoResponse {
    touch(); let mut s = String::from("code,county_zh,county_en,rent_n,rent_median_twd,rent_per_ping_median_twd,sale_n,sale_median_twd,sale_per_ping_median_twd,season\n");
    let season = data()["season"].as_str().unwrap_or("").to_string();
    for c in counties() {
        let g=|k:&str| c[k].as_f64().map(|v|format!("{}",v as i64)).unwrap_or_default();
        s.push_str(&format!("{},{},{},{},{},{},{},{},{},{}\n", c["code"].as_str().unwrap_or(""),
            c["name_zh"].as_str().unwrap_or(""), c["name_en"].as_str().unwrap_or(""),
            g("rent_n"),g("rent_median"),g("rent_per_ping"),g("sale_n"),g("sale_median"),g("sale_per_ping"),season));
    }
    ([(header::CONTENT_TYPE,"text/csv; charset=utf-8"),(header::CONTENT_DISPOSITION,"attachment; filename=\"taiwan-rent-burden-counties.csv\"")], s)
}


// ---- v1.3.0 OGC API - Features / WFS 2.0 / WMS 1.3 ----
// Collections: rent-counties (22 county centroids, median rent/sale) and
// social-housing (86 Taipei-managed projects; 6 without coordinates keep
// null geometry, never invented). Cannot-judge is never marked safe.

const COLLECTIONS: [(&str, &str, &str); 2] = [
    ("rent-counties", "縣市租金中位數", "County median rent and price"),
    ("social-housing", "社會住宅進度（臺北市管）", "Social-housing progress (Taipei-managed)"),
];
fn collection_title(id: &str) -> Option<(&'static str, &'static str)> {
    COLLECTIONS.iter().find(|c| c.0 == id).map(|c| (c.1, c.2))
}
fn xml_escape(s: &str) -> String {
    tw_data_utils::xml_escape(s)
}
fn parse_bbox(s: &str) -> Option<(f64, f64, f64, f64)> {
    ogc_features::parse_bbox_tuple(s)
}
fn in_bbox(p: &Value, bb: Option<(f64, f64, f64, f64)>) -> bool {
    match bb {
        None => true,
        Some((minx, miny, maxx, maxy)) => match (p["lon"].as_f64(), p["lat"].as_f64()) {
            (Some(lon), Some(lat)) => lon >= minx && lon <= maxx && lat >= miny && lat <= maxy,
            _ => false,
        },
    }
}
/// Normalized feature rows for a collection; None = unknown collection.
pub fn ogc_rows(id: &str) -> Option<Vec<Value>> {
    match id {
        "rent-counties" => {
            let season = data()["season"].clone();
            Some(counties().iter().map(|c| json!({
                "id": c["code"], "collection": "rent-counties",
                "name_zh": c["name_zh"], "name_en": c["name_en"],
                "county_zh": c["name_zh"], "county_en": c["name_en"], "district_zh": null,
                "lat": c["lat"], "lon": c["lon"], "subsidy_zone": c["subsidy_zone"],
                "rent_n": c["rent_n"], "rent_median_twd": c["rent_median"],
                "rent_per_ping_median_twd": c["rent_per_ping"],
                "sale_n": c["sale_n"], "sale_median_twd": c["sale_median"],
                "sale_per_ping_median_twd": c["sale_per_ping"],
                "district_count": c["districts"].as_array().map(|a| a.len()),
                "season": season,
                "status": if c["rent_median"].is_null() { "cannot_judge" } else { "ok" },
                "note": "County centroid (approximate), not an administrative boundary. cannot_judge is never safe."
            })).collect())
        }
        "social-housing" => {
            let doc = social_doc();
            let all = doc["projects"].as_array().cloned().unwrap_or_default();
            Some(all.iter().enumerate().map(|(i, p)| json!({
                "id": format!("sh-{:03}", i + 1), "collection": "social-housing",
                "name_zh": p["name_zh"], "name_en": null,
                "county_zh": p["county_zh"], "county_en": p["county_en"],
                "district_zh": p["district_zh"], "district_en": p["district_en"],
                "address_zh": p["address_zh"], "lat": p["lat"], "lon": p["lon"],
                "households": p["households"], "persons": p["persons"],
                "floors_zh": p["floors_zh"],
                "progress_zh": p["progress_zh"], "progress_en": p["progress_en"],
                "status": p["progress_en"],
                "note": "Taipei-managed projects only; other counties cannot_judge. Projects without coordinates keep null geometry."
            })).collect())
        }
        _ => None,
    }
}
fn ogc_filter(rows: Vec<Value>, q: &HashMap<String, String>) -> Vec<Value> {
    let bb = q.get("bbox").and_then(|s| parse_bbox(s));
    let g = |k: &str| q.get(k).cloned().unwrap_or_default();
    let (kw, county, district, progress) = (g("q"), g("county"), g("district"), g("progress"));
    rows.into_iter().filter(|p| in_bbox(p, bb)
        && (county.is_empty() || p["county_zh"].as_str() == Some(&county) || p["county_en"].as_str() == Some(&county))
        && (district.is_empty() || p["district_zh"].as_str() == Some(&district) || p["district_en"].as_str() == Some(&district))
        && (progress.is_empty() || p["progress_zh"].as_str() == Some(&progress) || p["progress_en"].as_str() == Some(&progress))
        && (kw.is_empty() || ["name_zh", "name_en", "address_zh", "district_zh", "county_zh"].iter()
            .any(|k| p[*k].as_str().unwrap_or("").contains(&kw)))
    ).collect()
}
fn feature_geojson(p: &Value) -> Value {
    let geometry = match (p["lon"].as_f64(), p["lat"].as_f64()) {
        (Some(lon), Some(lat)) => json!({"type":"Point","coordinates":[lon,lat]}),
        _ => Value::Null,
    };
    json!({"type":"Feature","id":p["id"],"geometry":geometry,"properties":p})
}
fn collection_json(id: &str, count: usize) -> Value {
    let (zh, en) = collection_title(id).unwrap_or(("", ""));
    json!({"id":id,"title":format!("{en} / {zh}"),"itemType":"feature",
        "description":"Unofficial. Cannot-judge / missing geometry is never safe; see /api/sources.",
        "crs":["http://www.opengis.net/def/crs/OGC/1.3/CRS84"],
        "extent":{"spatial":{"bbox":[[118.0,21.0,122.1,26.5]],
            "crs":"http://www.opengis.net/def/crs/OGC/1.3/CRS84"}},
        "numberMatched":count,
        "links":[{"href":format!("/ogc/collections/{id}/items"),"rel":"items",
            "type":"application/geo+json","title":"Features"},
            {"href":format!("/ogc/collections/{id}"),"rel":"self","type":"application/json"}]})
}
fn ogc_not_found(what: &str) -> Response {
    (StatusCode::NOT_FOUND, Json(json!({"code":"NotFound","description":what}))).into_response()
}
async fn ogc_landing() -> Json<Value> { touch();
    Json(json!({"title":"Taiwan Rent Burden OGC API - Features",
        "description":"Two collections: county median rent/price (22 centroids) and Taipei-managed social-housing progress (86 projects, 6 without coordinates). Cannot-judge is never safe; other counties' social housing is cannot-judge, official portals only.",
        "links":[
            {"href":"/ogc","rel":"self","type":"application/json"},
            {"href":"/ogc/conformance","rel":"conformance","type":"application/json"},
            {"href":"/ogc/collections","rel":"data","type":"application/json"},
            {"href":"/wfs?service=WFS&version=2.0.0&request=GetCapabilities","rel":"wfs","type":"application/xml"},
            {"href":"/wms?service=WMS&version=1.3.0&request=GetCapabilities","rel":"wms","type":"application/xml"}]}))
}
async fn ogc_conformance() -> Json<Value> { touch();
    Json(json!({"conformsTo":ogc_features::CONFORMANCE}))
}
async fn ogc_collections() -> Json<Value> { touch();
    let cols: Vec<Value> = COLLECTIONS.iter()
        .map(|c| collection_json(c.0, ogc_rows(c.0).map(|r| r.len()).unwrap_or(0))).collect();
    Json(json!({"collections":cols,
        "links":[{"href":"/ogc/collections","rel":"self","type":"application/json"}]}))
}
async fn ogc_collection(Path(id): Path<String>) -> Response { touch();
    match ogc_rows(&id) {
        Some(rows) => Json(collection_json(&id, rows.len())).into_response(),
        None => ogc_not_found("unknown collection"),
    }
}
async fn ogc_items(Path(id): Path<String>, Query(q): Query<HashMap<String, String>>) -> Response { touch();
    let Some(rows) = ogc_rows(&id) else { return ogc_not_found("unknown collection"); };
    if q.contains_key("bbox") && q.get("bbox").and_then(|s| parse_bbox(s)).is_none() {
        return (StatusCode::BAD_REQUEST,
            Json(json!({"code":"InvalidParameterValue","description":"invalid bbox; use minLon,minLat,maxLon,maxLat"}))).into_response();
    }
    let rows = ogc_filter(rows, &q);
    let matched = rows.len();
    let limit: usize = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(100usize).clamp(1, 1000);
    let offset: usize = q.get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
    let page: Vec<Value> = rows.into_iter().skip(offset).take(limit).map(|p| feature_geojson(&p)).collect();
    let returned = page.len();
    let mut links = vec![json!({"href":format!("/ogc/collections/{id}/items?limit={limit}&offset={offset}"),
        "rel":"self","type":"application/geo+json"})];
    if offset + returned < matched {
        links.push(json!({"href":format!("/ogc/collections/{id}/items?limit={limit}&offset={}", offset + returned),
            "rel":"next","type":"application/geo+json"}));
    }
    if offset > 0 {
        links.push(json!({"href":format!("/ogc/collections/{id}/items?limit={limit}&offset={}", offset.saturating_sub(limit)),
            "rel":"prev","type":"application/geo+json"}));
    }
    ([(header::CONTENT_TYPE, "application/geo+json")],
     Json(json!({"type":"FeatureCollection","features":page,
        "numberMatched":matched,"numberReturned":returned,"links":links}))).into_response()
}
async fn ogc_item(Path((id, fid)): Path<(String, String)>) -> Response { touch();
    let Some(rows) = ogc_rows(&id) else { return ogc_not_found("unknown collection"); };
    match rows.iter().find(|p| p["id"].as_str() == Some(fid.as_str())) {
        Some(p) => ([(header::CONTENT_TYPE, "application/geo+json")], Json(feature_geojson(p))).into_response(),
        None => ogc_not_found("unknown feature"),
    }
}
fn kv_lower(q: &HashMap<String, String>) -> HashMap<String, String> {
    q.iter().map(|(k, v)| (k.to_lowercase(), v.clone())).collect()
}
fn xml_response(body: String) -> Response {
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], body).into_response()
}
fn ows_exception(msg: &str) -> Response {
    (StatusCode::BAD_REQUEST, [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
     format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><ows:ExceptionReport xmlns:ows=\"http://www.opengis.net/ows/1.1\" version=\"1.1.0\"><ows:Exception exceptionCode=\"InvalidParameterValue\"><ows:ExceptionText>{}</ows:ExceptionText></ows:Exception></ows:ExceptionReport>",
        xml_escape(msg))).into_response()
}
fn pick_collections(raw: Option<&String>) -> Option<Vec<String>> {
    let raw = raw.cloned().unwrap_or_else(|| "all".into());
    if raw == "all" { return Some(COLLECTIONS.iter().map(|c| c.0.to_string()).collect()); }
    let ids: Vec<String> = raw.split(',').map(|t| t.trim().rsplit(':').next().unwrap_or("").to_string()).collect();
    if ids.iter().all(|i| collection_title(i).is_some()) { Some(ids) } else { None }
}
async fn wfs(Query(raw): Query<HashMap<String, String>>) -> Response { touch();
    let q = kv_lower(&raw);
    let req = q.get("request").map(|s| s.to_lowercase()).unwrap_or_default();
    match req.as_str() {
        "getcapabilities" => {
            let types: String = COLLECTIONS.iter().map(|c| {
                format!("<FeatureType><Name>rentburden:{}</Name><Title>{} / {}</Title><DefaultCRS>urn:ogc:def:crs:OGC:1.3:CRS84</DefaultCRS><WGS84BoundingBox><LowerCorner>118.0 21.0</LowerCorner><UpperCorner>122.1 26.5</UpperCorner></WGS84BoundingBox></FeatureType>",
                    c.0, xml_escape(c.2), xml_escape(c.1))
            }).collect();
            xml_response(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><WFS_Capabilities xmlns=\"http://www.opengis.net/wfs/2.0\" xmlns:ows=\"http://www.opengis.net/ows/1.1\" xmlns:rentburden=\"https://github.com/thorughbred78ai-svg/taiwan-rent-burden\" version=\"2.0.0\"><ows:ServiceIdentification><ows:Title>Taiwan Rent Burden WFS</ows:Title><ows:Abstract>County median rent/price and Taipei-managed social-housing progress. Cannot-judge is never safe; missing geometry is never invented.</ows:Abstract></ows:ServiceIdentification><ows:OperationsMetadata><ows:Operation name=\"GetCapabilities\"/><ows:Operation name=\"DescribeFeatureType\"/><ows:Operation name=\"GetFeature\"/></ows:OperationsMetadata><FeatureTypeList>{types}</FeatureTypeList></WFS_Capabilities>"))
        }
        "describefeaturetype" => xml_response(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><xsd:schema xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" targetNamespace=\"https://github.com/thorughbred78ai-svg/taiwan-rent-burden\" elementFormDefault=\"qualified\"><xsd:element name=\"feature\" type=\"rentburden:FeatureType\" xmlns:rentburden=\"https://github.com/thorughbred78ai-svg/taiwan-rent-burden\"/><xsd:complexType name=\"FeatureType\"><xsd:sequence><xsd:element name=\"geometry\" type=\"gml:PointPropertyType\" minOccurs=\"0\"/><xsd:element name=\"name_zh\" type=\"xsd:string\"/><xsd:element name=\"collection\" type=\"xsd:string\"/><xsd:element name=\"county_zh\" type=\"xsd:string\" minOccurs=\"0\"/><xsd:element name=\"district_zh\" type=\"xsd:string\" minOccurs=\"0\"/><xsd:element name=\"status\" type=\"xsd:string\"/><xsd:element name=\"rent_median_twd\" type=\"xsd:double\" minOccurs=\"0\"/><xsd:element name=\"households\" type=\"xsd:double\" minOccurs=\"0\"/></xsd:sequence></xsd:complexType></xsd:schema>".into()),
        "getfeature" => {
            let Some(ids) = pick_collections(q.get("typenames").or_else(|| q.get("typename"))) else {
                return ows_exception("unknown typeNames");
            };
            let mut rows: Vec<Value> = Vec::new();
            for id in &ids { rows.extend(ogc_filter(ogc_rows(id).unwrap_or_default(), &q)); }
            let matched = rows.len();
            let count: usize = q.get("count").or_else(|| q.get("maxfeatures"))
                .and_then(|s| s.parse().ok()).unwrap_or(1000usize).clamp(1, 10000);
            let start: usize = q.get("startindex").and_then(|s| s.parse().ok()).unwrap_or(0);
            let page: Vec<Value> = rows.into_iter().skip(start).take(count).collect();
            let fmt = q.get("outputformat").map(|s| s.to_lowercase()).unwrap_or_default();
            if fmt.contains("json") {
                let feats: Vec<Value> = page.iter().map(feature_geojson).collect();
                ([(header::CONTENT_TYPE, "application/geo+json")],
                 Json(json!({"type":"FeatureCollection","features":feats,
                    "numberMatched":matched,"numberReturned":feats.len()}))).into_response()
            } else {
                let members: String = page.iter().map(|p| {
                    let geom = match (p["lat"].as_f64(), p["lon"].as_f64()) {
                        (Some(lat), Some(lon)) => format!("<rentburden:geometry><gml:Point srsName=\"urn:ogc:def:crs:OGC:1.3:CRS84\"><gml:pos>{lon} {lat}</gml:pos></gml:Point></rentburden:geometry>"),
                        _ => String::new(),
                    };
                    let rent = p["rent_median_twd"].as_f64().map(|v| format!("<rentburden:rent_median_twd>{v}</rentburden:rent_median_twd>")).unwrap_or_default();
                    let hh = p["households"].as_f64().map(|v| format!("<rentburden:households>{v}</rentburden:households>")).unwrap_or_default();
                    format!("<wfs:member><rentburden:feature gml:id=\"{}\">{geom}<rentburden:name_zh>{}</rentburden:name_zh><rentburden:collection>{}</rentburden:collection><rentburden:county_zh>{}</rentburden:county_zh><rentburden:district_zh>{}</rentburden:district_zh><rentburden:status>{}</rentburden:status>{rent}{hh}</rentburden:feature></wfs:member>",
                        xml_escape(p["id"].as_str().unwrap_or("")),
                        xml_escape(p["name_zh"].as_str().unwrap_or("")),
                        xml_escape(p["collection"].as_str().unwrap_or("")),
                        xml_escape(p["county_zh"].as_str().unwrap_or("")),
                        xml_escape(p["district_zh"].as_str().unwrap_or("")),
                        xml_escape(p["status"].as_str().unwrap_or("")))
                }).collect();
                xml_response(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:rentburden=\"https://github.com/thorughbred78ai-svg/taiwan-rent-burden\" numberMatched=\"{matched}\" numberReturned=\"{}\">{members}</wfs:FeatureCollection>", page.len()))
            }
        }
        _ => ows_exception("unsupported WFS request"),
    }
}
fn wms_bbox(q: &HashMap<String, String>) -> Option<(f64, f64, f64, f64)> {
    let bb = parse_bbox(q.get("bbox")?)?;
    let crs = q.get("crs").or_else(|| q.get("srs")).map(|s| s.to_uppercase()).unwrap_or_default();
    // WMS 1.3.0 EPSG:4326 axis order is lat,lon; CRS:84 is lon,lat.
    if crs.contains("4326") { Some((bb.1, bb.0, bb.3, bb.2)) } else { Some(bb) }
}
fn point_fill(p: &Value) -> &'static str {
    match (p["collection"].as_str(), p["status"].as_str()) {
        (_, Some("cannot_judge")) => "#94a3b8",
        (Some("social-housing"), Some("completed")) => "#16a34a",
        (Some("social-housing"), _) => "#d97706",
        _ => "#0369a1",
    }
}
async fn wms(Query(raw): Query<HashMap<String, String>>) -> Response { touch();
    let q = kv_lower(&raw);
    let req = q.get("request").map(|s| s.to_lowercase()).unwrap_or_default();
    match req.as_str() {
        "getcapabilities" => {
            let layers: String = COLLECTIONS.iter().map(|c| {
                format!("<Layer queryable=\"1\"><Name>{}</Name><Title>{} / {}</Title><CRS>EPSG:4326</CRS><CRS>CRS:84</CRS><EX_GeographicBoundingBox><westBoundLongitude>118.0</westBoundLongitude><eastBoundLongitude>122.1</eastBoundLongitude><southBoundLatitude>21.0</southBoundLatitude><northBoundLatitude>26.5</northBoundLatitude></EX_GeographicBoundingBox></Layer>",
                    c.0, xml_escape(c.2), xml_escape(c.1))
            }).collect();
            xml_response(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><WMS_Capabilities xmlns=\"http://www.opengis.net/wms\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" version=\"1.3.0\"><Service><Name>WMS</Name><Title>Taiwan Rent Burden WMS</Title><Abstract>County median rent and Taipei-managed social housing as point layers. Cannot-judge renders grey; absence never means safe.</Abstract></Service><Capability><Request><GetCapabilities><Format>text/xml</Format></GetCapabilities><GetMap><Format>image/svg+xml</Format><Format>image/bmp</Format></GetMap><GetFeatureInfo><Format>application/json</Format></GetFeatureInfo></Request><Exception><Format>XML</Format></Exception><Layer><Title>Taiwan Rent Burden</Title><CRS>EPSG:4326</CRS><CRS>CRS:84</CRS>{layers}</Layer></Capability></WMS_Capabilities>"))
        }
        "getmap" | "getfeatureinfo" => {
            let Some(ids) = pick_collections(q.get("layers").or_else(|| q.get("query_layers"))) else {
                return ows_exception("unknown layers");
            };
            let Some(bb) = wms_bbox(&q) else { return ows_exception("invalid bbox"); };
            let width: usize = q.get("width").and_then(|s| s.parse().ok()).unwrap_or(800usize).clamp(64, 2048);
            let height: usize = q.get("height").and_then(|s| s.parse().ok()).unwrap_or(600usize).clamp(64, 2048);
            let mut rows: Vec<Value> = Vec::new();
            for id in &ids {
                rows.extend(ogc_rows(id).unwrap_or_default().into_iter()
                    .filter(|p| p["lat"].is_number() && in_bbox(p, Some(bb))));
            }
            if req == "getfeatureinfo" {
                let px: f64 = q.get("i").or_else(|| q.get("x")).and_then(|s| s.parse().ok()).unwrap_or(-1.0);
                let py: f64 = q.get("j").or_else(|| q.get("y")).and_then(|s| s.parse().ok()).unwrap_or(-1.0);
                let mut best: Option<(f64, Value)> = None;
                for p in &rows {
                    let (lon, lat) = (p["lon"].as_f64().unwrap(), p["lat"].as_f64().unwrap());
                    let x = (lon - bb.0) / (bb.2 - bb.0) * width as f64;
                    let y = (bb.3 - lat) / (bb.3 - bb.1) * height as f64;
                    let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
                    if d <= 12.0 && best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                        best = Some((d, feature_geojson(p)));
                    }
                }
                let feats: Vec<Value> = best.into_iter().map(|(_, f)| f).collect();
                return Json(json!({"type":"FeatureCollection","features":feats})).into_response();
            }
            let fmt = q.get("format").map(|s| s.to_lowercase()).unwrap_or_else(|| "image/svg+xml".into());
            if fmt.contains("bmp") {
                let row_bytes = ((width * 3 + 3) / 4) * 4;
                let img_size = row_bytes * height;
                let mut bmp = Vec::with_capacity(54 + img_size);
                bmp.extend_from_slice(b"BM");
                bmp.extend_from_slice(&((54 + img_size) as u32).to_le_bytes());
                bmp.extend_from_slice(&[0; 4]);
                bmp.extend_from_slice(&54u32.to_le_bytes());
                bmp.extend_from_slice(&40u32.to_le_bytes());
                bmp.extend_from_slice(&(width as i32).to_le_bytes());
                bmp.extend_from_slice(&(height as i32).to_le_bytes());
                bmp.extend_from_slice(&1u16.to_le_bytes());
                bmp.extend_from_slice(&24u16.to_le_bytes());
                bmp.extend_from_slice(&[0; 24]);
                bmp.extend_from_slice(&(img_size as u32).to_le_bytes());
                bmp.extend_from_slice(&[0; 16]);
                let mut pixels = vec![255u8; img_size];
                for p in &rows {
                    let (lon, lat) = (p["lon"].as_f64().unwrap(), p["lat"].as_f64().unwrap());
                    let cx = ((lon - bb.0) / (bb.2 - bb.0) * width as f64) as i32;
                    let cy = ((bb.3 - lat) / (bb.3 - bb.1) * height as f64) as i32;
                    let hex = point_fill(p);
                    let (r, g, b) = (u8::from_str_radix(&hex[1..3], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[3..5], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[5..7], 16).unwrap_or(0));
                    for dy in -3..=3 { for dx in -3..=3 {
                        let (x, y) = (cx + dx, cy + dy);
                        if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height
                            && dx * dx + dy * dy <= 9 {
                            let row = height - 1 - y as usize;
                            let i = row * row_bytes + x as usize * 3;
                            pixels[i] = b; pixels[i + 1] = g; pixels[i + 2] = r;
                        }
                    } }
                }
                bmp.extend_from_slice(&pixels);
                ([(header::CONTENT_TYPE, "image/bmp")], bmp).into_response()
            } else if fmt.contains("svg") {
                let circles: String = rows.iter().map(|p| {
                    let (lon, lat) = (p["lon"].as_f64().unwrap(), p["lat"].as_f64().unwrap());
                    let x = (lon - bb.0) / (bb.2 - bb.0) * width as f64;
                    let y = (bb.3 - lat) / (bb.3 - bb.1) * height as f64;
                    format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"4\" fill=\"{}\"><title>{} ({})</title></circle>",
                        point_fill(p),
                        xml_escape(p["name_zh"].as_str().unwrap_or("")),
                        xml_escape(p["collection"].as_str().unwrap_or("")))
                }).collect();
                ([(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
                 format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\"><rect width=\"100%\" height=\"100%\" fill=\"#f0f9ff\"/>{circles}</svg>")).into_response()
            } else {
                ows_exception("unsupported format; use image/svg+xml or image/bmp")
            }
        }
        _ => ows_exception("unsupported WMS request"),
    }
}


// ---- Batch B flagship rollout: local AI gate + evidence + PMTiles info ----
fn ai_gate_b() -> &'static std::sync::atomic::AtomicBool {
    static GATE: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    GATE.get_or_init(|| std::sync::atomic::AtomicBool::new(
        std::env::var("AI_ENABLED").map(|v| v.trim() != "0").unwrap_or(true)))
}
fn ai_enabled_b() -> bool { ai_gate_b().load(std::sync::atomic::Ordering::Relaxed) }
async fn ai_status_h() -> axum::Json<serde_json::Value> {
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_start_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(true, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_stop_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(false, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(false, "127.0.0.1:11434"))
}
async fn ai_task_h(axum::Json(req): axum::Json<serde_json::Value>) -> axum::Json<serde_json::Value> {
    let enabled = ai_enabled_b();
    axum::Json(tokio::task::spawn_blocking(move || {
        ai_feature::run_task(enabled, &req, "rent burden, real-price registration and social housing; no data is cannot_judge", "127.0.0.1:11434")
    }).await.unwrap_or_else(|_| serde_json::json!({"status":"cannot_judge","cannot_judge":true,"reason":"task_panicked"})))
}
async fn evidence_h() -> axum::Json<serde_json::Value> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0);
    axum::Json(serde_json::json!({
        "service": "taiwan-rent-burden",
        "evidence_status": "partial",
        "provenance_zh": "資料來源清單見 README.md 與 docs/API.md；本服務未儲存逐筆來源紀錄，未記錄者為 cannot_judge，不代表安全/正常/合格",
        "provenance_en": "Sources are listed in README.md and docs/API.md; per-record provenance is not stored by this service and unrecorded provenance is cannot_judge, never safe",
        "per_record_provenance": "cannot_judge",
        "ai_status_endpoint": "/api/ai/status",
        "generated_at_unix": now
    }))
}

async fn pmtiles_info_h() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "service": "taiwan-rent-burden", "status": "cannot_judge", "judgeable": false,
        "format": "PMTiles v3 (MVT, uncompressed)",
        "reason_zh": "PMTiles v3 writer 已納入 src/pmtiles.rs（含單元測試），但本批尚未將本服務 collection 接上封存產生；回 cannot_judge，絕不回空檔或臆測幾何",
        "reason_en": "PMTiles v3 writer is included (src/pmtiles.rs, unit-tested) but no collection of this service is wired to archive generation in this batch; cannot_judge, never an empty or guessed archive",
        "existing_geo_endpoints": ["/ogc/collections", "/api/export.csv"],
        "max_zoom_range": [0, 14],
        "languages": ["zh-TW", "en", "ja", "ko", "fr", "de"],
        "i18n_note": "Homepage main copy only in six languages; untranslated content remains zh-TW/en (partial, labelled in UI)"
    }))
}

#[tokio::main]
async fn main() {
    touch();
    let idle: u64 = std::env::var("IDLE_TIMEOUT_SECS").ok().and_then(|v|v.parse().ok()).unwrap_or(600);
    if idle > 0 { tokio::spawn(async move { loop { tokio::time::sleep(Duration::from_secs(15)).await;
        if now().saturating_sub(LAST.load(Ordering::Relaxed)) >= idle { std::process::exit(0); } } }); }
    let push_state = load_push_state();
    let app = Router::new().route("/", get(index))
        .route("/api/ai/status", axum::routing::get(ai_status_h))
        .route("/api/ai/start", axum::routing::post(ai_start_h))
        .route("/api/ai/stop", axum::routing::post(ai_stop_h))
        .route("/api/ai/task", axum::routing::post(ai_task_h))
        .route("/api/evidence", axum::routing::get(evidence_h))
        .route("/api/pmtiles", axum::routing::get(pmtiles_info_h)).route("/api/health", get(health))
        .route("/manifest.webmanifest", get(manifest)).route("/sw.js", get(sw_js))
        .route("/offline.html", get(offline_page)).route("/icons/{name}", get(icon))
        .route("/api/push/config", get(api_push_config))
        .route("/api/push/subscribe", post(api_push_subscribe))
        .route("/api/push/unsubscribe", post(api_push_unsubscribe))
        .route("/api/counties", get(api_counties)).route("/api/county", get(api_county))
        .route("/api/compare", get(api_compare)).route("/api/sources", get(api_sources))
        .route("/api/calc/rent-burden", get(api_burden)).route("/api/calc/subsidy", get(api_subsidy))
        .route("/api/calc/affordability", get(api_afford)).route("/api/export.csv", get(api_csv))
        .route("/api/social-housing", get(api_social)).route("/api/social-housing/stats", get(api_social_stats))
        .route("/ogc", get(ogc_landing)).route("/ogc/conformance", get(ogc_conformance))
        .route("/ogc/collections", get(ogc_collections))
        .route("/ogc/collections/{id}", get(ogc_collection))
        .route("/ogc/collections/{id}/items", get(ogc_items))
        .route("/ogc/collections/{id}/items/{fid}", get(ogc_item))
        .route("/wfs", get(wfs)).route("/wms", get(wms))
        .with_state(push_state);
    let addr = service_core::bind_from_env(8932);
    let listener = match service_core::runtime::make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    println!("taiwan-rent-burden listening on http://{}", addr);
    if let Err(e) = axum::serve(listener, app).await { eprintln!("error: server failed: {e}"); std::process::exit(1); }
    let _ = Arc::new(());
}

static INDEX: &str = include_str!("index.html");

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn burden_cannot_judge_never_safe() {
        assert_eq!(rent_burden(15000.0, 0.0), (None, "cannot_judge"));
        assert_eq!(rent_burden(0.0, 50000.0).1, "cannot_judge");
        assert_eq!(rent_burden(15000.0, 50000.0), (Some(30.0), "within_30"));
        assert_eq!(rent_burden(30000.0, 50000.0).1, "over_50");
    }
    #[test] fn subsidy_tiers_and_cap() {
        assert_eq!(subsidy("A",3,15000.0,"single_youth",0), Some((3000.0,1.2,3600.0)));
        assert_eq!(subsidy("B",2,3000.0,"newlywed_2026",0).unwrap().2, 3000.0); // capped at rent
        assert_eq!(subsidy("Z",1,10000.0,"none",0), None);
        assert_eq!(subsidy_multiplier("children_2026",2), 2.5);
    }
    #[test] fn mortgage_math() {
        let p = monthly_payment(7_000_000.0, 2.309, 20.0).unwrap();
        assert!((p - 36445.0).abs() < 5.0, "{}", p);
        assert_eq!(monthly_payment(0.0, 2.0, 20.0), None);
    }
    #[test] fn social_housing_snapshot_and_filter() {
        let doc = social_doc(); let all = doc["projects"].as_array().unwrap();
        assert_eq!(all.len(), 86);
        assert_eq!(doc["stats"]["households_total"].as_u64().unwrap(), 24840);
        assert_eq!(filter_social(all, "", "", "文山區", "").len(), 18);
        assert_eq!(filter_social(all, "", "新北市", "", "").len(), 2);
        assert_eq!(filter_social(all, "", "", "", "completed").len(), 58);
        assert!(filter_social(all, "興隆", "", "", "").len() >= 1);
        assert_eq!(filter_social(all, "不存在的關鍵字xyz", "", "", "").len(), 0);
        // no-coord projects stay in list, never given invented coordinates
        assert!(all.iter().any(|x| x["lat"].is_null()));
    }

    #[test] fn ogc_collections_counts_and_null_geometry() {
        assert_eq!(ogc_rows("rent-counties").unwrap().len(), 22);
        let sh = ogc_rows("social-housing").unwrap();
        assert_eq!(sh.len(), 86);
        assert_eq!(sh.iter().filter(|p| p["lat"].is_null()).count(), 6);
        assert!(ogc_rows("nope").is_none());
        let f = feature_geojson(&sh.iter().find(|p| p["lat"].is_null()).unwrap().clone());
        assert!(f["geometry"].is_null()); // never invented
        let taipei = ogc_rows("rent-counties").unwrap().into_iter()
            .find(|p| p["id"] == "a").unwrap();
        assert_eq!(taipei["status"], "ok");
        assert!(taipei["rent_median_twd"].as_f64().unwrap() > 0.0);
    }
    #[test] fn ogc_bbox_and_filters() {
        let mut q = HashMap::new();
        q.insert("bbox".into(), "121.4,24.9,121.7,25.2".into());
        let hits = ogc_filter(ogc_rows("social-housing").unwrap(), &q);
        assert!(!hits.is_empty() && hits.len() < 86);
        assert!(hits.iter().all(|p| p["lat"].is_number()));
        let mut q2 = HashMap::new();
        q2.insert("progress".into(), "completed".into());
        assert_eq!(ogc_filter(ogc_rows("social-housing").unwrap(), &q2).len(), 58);
        assert_eq!(parse_bbox("121,25,120,24"), None);
        assert_eq!(xml_escape("a<b>&\"'"), "a&lt;b&gt;&amp;&quot;&apos;");
        assert_eq!(pick_collections(Some(&"rentburden:rent-counties".into())).unwrap().len(), 1);
        assert!(pick_collections(Some(&"bogus".into())).is_none());
    }
    #[test] fn wms_epsg4326_axis_order() {
        let mut q = HashMap::new();
        q.insert("bbox".into(), "21.0,118.0,26.5,122.1".into());
        q.insert("crs".into(), "EPSG:4326".into());
        assert_eq!(wms_bbox(&q), Some((118.0, 21.0, 122.1, 26.5)));
        q.insert("crs".into(), "CRS:84".into());
        q.insert("bbox".into(), "118.0,21.0,122.1,26.5".into());
        assert_eq!(wms_bbox(&q), Some((118.0, 21.0, 122.1, 26.5)));
    }

    #[test] fn pwa_manifest_sw_offline_assets() {
        let m: Value = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(m["display"], "standalone");
        assert_eq!(m["start_url"], "/");
        assert!(m["name"].as_str().unwrap().contains("Taiwan Rent Burden"));
        let icons = m["icons"].as_array().unwrap();
        assert_eq!(icons.len(), 3);
        assert!(icons.iter().any(|i| i["purpose"] == "maskable"));
        for png in [ICON_192, ICON_512, ICON_MASKABLE_512] {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        }
        assert!(SW_JS.contains("stale-while-revalidate"));
        assert!(SW_JS.contains("/offline.html"));
        assert!(SW_JS.contains("cannot_judge"));
        assert!(SW_JS.contains("showNotification"));
        assert!(OFFLINE.contains("You are offline"));
        assert!(OFFLINE.contains("目前離線"));
    }
    #[test] fn push_vapid_and_subscription_validation() {
        assert!(valid_vapid_key(&"A".repeat(87)));
        assert!(!valid_vapid_key(""));
        assert!(!valid_vapid_key("too-short"));
        assert!(!valid_vapid_key(&"!".repeat(87)));
        let good = json!({"endpoint": "https://push.example.com/sub/abc",
            "expirationTime": null,
            "keys": {"p256dh": "B".repeat(87), "auth": "C".repeat(22)}});
        assert!(validate_subscription(&good).is_ok());
        let http = json!({"endpoint": "http://push.example.com/sub/abc",
            "keys": {"p256dh": "B".repeat(87), "auth": "C".repeat(22)}});
        assert_eq!(validate_subscription(&http), Err("endpoint_must_be_https"));
        let nokeys = json!({"endpoint": "https://push.example.com/x"});
        assert!(validate_subscription(&nokeys).is_err());
        let mut list: Vec<Value> = Vec::new();
        assert!(upsert_subscription(&mut list, validate_subscription(&good).unwrap()));
        assert!(!upsert_subscription(&mut list, validate_subscription(&good).unwrap()));
        assert_eq!(list.len(), 1);
        assert!(remove_subscription(&mut list, "https://push.example.com/sub/abc"));
        assert!(!remove_subscription(&mut list, "https://push.example.com/sub/abc"));
    }
    #[test] fn data_has_22_counties_and_nulls_not_zero() {
        let cs = counties(); assert_eq!(cs.len(), 22);
        for c in &cs { if c["rent_n"].as_u64().unwrap_or(0) == 0 { assert!(c["rent_median"].is_null()); } }
    }
}
