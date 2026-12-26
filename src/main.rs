use axum::{extract::Query, http::{header, StatusCode}, response::{Html, IntoResponse}, routing::get, Json, Router};
use serde_json::{json, Value};
use std::{collections::HashMap, net::SocketAddr, sync::{atomic::{AtomicU64, Ordering}, Arc}, time::{Duration, SystemTime, UNIX_EPOCH}};

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

static DATA: &str = include_str!("../data/counties.json");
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
async fn health() -> Json<Value> { touch(); Json(json!({"status":"ok","service":"taiwan-rent-burden","version":env!("CARGO_PKG_VERSION"),"port":8932})) }
async fn api_counties() -> Json<Value> { touch(); Json(data()) }
async fn api_sources() -> Json<Value> { touch(); Json(json!({"sources":[
 {"name":"MOI real-price registry quarterly batch (plvr.land.moi.gov.tw / data.gov.tw dataset 18703)","key_required":false,"status":"verified_live_2026-12-26","note":"Aggregated medians only; address and personal columns dropped at ingest."},
 {"name":"Rent subsidy tiers (Executive Yuan Gazette 2026-01-09, 2026-10-13)","key_required":false,"status":"verified_official_table","note":"District-level exceptions exist; zone can be overridden. Final approval is by the authority."},
 {"name":"Social housing (socialhousing.tw / pip.moi.gov.tw / NGIS layer)","key_required":false,"status":"cannot_judge","note":"No keyless structured feed verified (pip.moi.gov.tw returned 403 on probe 2026-12-26). Links only; no unit counts are shown or invented."},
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

#[tokio::main]
async fn main() {
    touch();
    let idle: u64 = std::env::var("IDLE_TIMEOUT_SECS").ok().and_then(|v|v.parse().ok()).unwrap_or(600);
    if idle > 0 { tokio::spawn(async move { loop { tokio::time::sleep(Duration::from_secs(15)).await;
        if now().saturating_sub(LAST.load(Ordering::Relaxed)) >= idle { std::process::exit(0); } } }); }
    let app = Router::new().route("/", get(index)).route("/api/health", get(health))
        .route("/api/counties", get(api_counties)).route("/api/county", get(api_county))
        .route("/api/compare", get(api_compare)).route("/api/sources", get(api_sources))
        .route("/api/calc/rent-burden", get(api_burden)).route("/api/calc/subsidy", get(api_subsidy))
        .route("/api/calc/affordability", get(api_afford)).route("/api/export.csv", get(api_csv));
    // systemd socket activation: fd 3 when LISTEN_FDS>=1
    if std::env::var("LISTEN_FDS").ok().and_then(|v|v.parse::<i32>().ok()).unwrap_or(0) >= 1 {
        #[cfg(unix)] {
            use std::os::unix::io::FromRawFd;
            let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
            std_listener.set_nonblocking(true).expect("nonblocking");
            let listener = tokio::net::TcpListener::from_std(std_listener).expect("tokio listener");
            axum::serve(listener, app).await.expect("serve"); return;
        }
    }
    let port: u16 = std::env::var("PORT").ok().and_then(|v|v.parse().ok()).unwrap_or(8932);
    let addr = SocketAddr::from(([127,0,0,1], port));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind 127.0.0.1");
    println!("taiwan-rent-burden listening on http://{}", addr);
    axum::serve(listener, app).await.expect("serve");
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
    #[test] fn data_has_22_counties_and_nulls_not_zero() {
        let cs = counties(); assert_eq!(cs.len(), 22);
        for c in &cs { if c["rent_n"].as_u64().unwrap_or(0) == 0 { assert!(c["rent_median"].is_null()); } }
    }
}
