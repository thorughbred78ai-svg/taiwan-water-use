// 台灣水權與用水統計 / Taiwan Water Rights & Water Use Statistics
// Creator: HHHuang. License: MIT.
//
// 資料來源（2026-12-25 實測，免金鑰；只列實測可得者，未串接者明標）：
//   - 水權統計資料（data.gov.tw 36696 / opendata.wra.gov.tw）：中央主管機關
//     有效水權月快照，含縣市/水系/標的/狀照類別與 1-12 月引用水量。
//     上游無權利人姓名等個資欄位；本服務只輸出彙總，不輸出逐筆紀錄。
//   - 自來水生活用水量統計（data.gov.tw 8316）：縣市別年資料（西元年）。
//   - 水利署工業用水量來源統計（data.gov.tw 58691）：區域別年資料（民國年，
//     百萬立方公尺），僅取審核通過（status=2）並以 (年,區域) 去重。
//   - 水利署各項農業用水統計（data.gov.tw 58698）：區域別灌溉/養殖/畜牧
//     年資料（民國年，百萬立方公尺），僅取審核通過。
// 未串接（實測後明標，不假造）：
//   - 水利署生活用水量統計（58694）：縣市代碼列有重複、最新審核通過至
//     民國 109 年，品質不足以作縣市彙總，故不串接；生活用水改用 8316
//     （自來水部分，範圍較窄，已標示）。
//   - 縣市主管機關核發之水權：36696 範圍僅中央主管機關，不含地方核發。
//   - 各標的用水統計年報最新總量：未找到可機器讀取之公開資料集，未內建。
//
// 水權引用水量單位：詮釋資料標示「立方公尺/秒」，但數值量級為每月水量
// （例：5,184,000 = 2 m3/s x 30 天秒數），年加總量級亦與水利統計年報
// 登記引用水量（千立方公尺）一致，故以「立方公尺/月」加總為年登記量，
// 並於介面與 README 註明此判讀。水力用水多為非耗水性引用（發電後回流），
// 登記量不等於實際耗水量。
//
// 上游抓取以系統 curl 子程序進行（與同系列專案一致，免額外 HTTP 相依）；
// 服務端快取 6 小時（月/年資料），抓取失敗回舊快取（若有）並標示 stale。

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const INDEX: &str = include_str!("index.html");
const CACHE_TTL_SECS: u64 = 6 * 3600;

const URL_WATER_RIGHTS: &str =
    "https://opendata.wra.gov.tw/api/v2/03be73eb-5da8-45d4-87d9-4e78d476a843?format=JSON&size=100000";
const URL_TAP_DOMESTIC: &str =
    "https://opendata.wra.gov.tw/api/v2/76249361-736b-449d-9d96-2c74b5013b93?format=JSON&size=100000";
const URL_INDUSTRIAL: &str =
    "https://opendata.wra.gov.tw/api/v2/e197b9f7-240b-44b6-bcf3-60997f966147?format=JSON&size=100000";
const URL_AGRICULTURE: &str =
    "https://opendata.wra.gov.tw/api/v2/55bd8e78-5e8b-47a5-9ea3-d7403d06a131?format=JSON&size=100000";

const MONTH_FIELDS: [&str; 12] = [
    "quantityofchanneledwaterinmonthjanuary",
    "quantityofchanneledwaterinmonthfebruary",
    "quantityofchanneledwaterinmonthmarch",
    "quantityofchanneledwaterinmonthapril",
    "quantityofchanneledwaterinmonthmay",
    "quantityofchanneledwaterinmonthjune",
    "quantityofchanneledwaterinmonthjuly",
    "quantityofchanneledwaterinmonthaugust",
    "quantityofchanneledwaterinmonthseptember",
    "quantityofchanneledwaterinmonthoctober",
    "quantityofchanneledwaterinmonthnovember",
    "quantityofchanneledwaterinmonthdecember",
];

#[derive(Clone)]
struct App {
    cache: Arc<Mutex<HashMap<String, (Instant, String)>>>,
}

// ---------- upstream fetch (curl subprocess, cached) ----------

async fn curl_text(url: &str) -> Result<String, String> {
    let out = tokio::process::Command::new("curl")
        .args([
            "-sL",
            "-m",
            "60",
            "-A",
            "taiwan-water-use/1.0 (+https://github.com/thorughbred78ai-svg/taiwan-water-use)",
            url,
        ])
        .output()
        .await
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    if out.stdout.is_empty() {
        return Err(format!(
            "upstream empty response (curl exit {:?})",
            out.status.code()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Returns (body, stale, cache_age_secs).
async fn fetch_cached(app: &App, url: &str) -> Result<(String, bool, u64), String> {
    {
        let cache = app.cache.lock().unwrap();
        if let Some((at, body)) = cache.get(url) {
            let age = at.elapsed().as_secs();
            if age < CACHE_TTL_SECS {
                return Ok((body.clone(), false, age));
            }
        }
    }
    match curl_text(url).await {
        Ok(body) => {
            app.cache
                .lock()
                .unwrap()
                .insert(url.to_string(), (Instant::now(), body.clone()));
            Ok((body, false, 0))
        }
        Err(e) => {
            let cache = app.cache.lock().unwrap();
            if let Some((at, body)) = cache.get(url) {
                Ok((body.clone(), true, at.elapsed().as_secs()))
            } else {
                Err(e)
            }
        }
    }
}

async fn fetch_json(app: &App, url: &str) -> Result<(Vec<Value>, bool, u64), String> {
    let (body, stale, age) = fetch_cached(app, url).await?;
    let arr: Vec<Value> =
        serde_json::from_str(&body).map_err(|e| format!("upstream JSON parse failed: {e}"))?;
    Ok((arr, stale, age))
}

fn err_json(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}

fn fnum(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', "").parse::<f64>().ok(),
        _ => None,
    }
}

fn sfield<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("").trim()
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// ---------- water rights aggregates ----------

#[derive(Clone, Debug)]
struct WaterRight {
    county: String,
    basin: String,
    purpose: String,
    license: String,
    authority: String,
    monthly_m3: [f64; 12],
}

impl WaterRight {
    fn annual_m3(&self) -> f64 {
        self.monthly_m3.iter().sum()
    }
}

fn parse_water_rights(rows: &[Value]) -> (Vec<WaterRight>, String, String) {
    let mut out = Vec::new();
    let mut year = String::new();
    let mut month = String::new();
    for r in rows {
        // 只取彙總所需欄位；上游無個資欄位，序號亦不保留、不輸出。
        let mut monthly = [0.0f64; 12];
        for (i, f) in MONTH_FIELDS.iter().enumerate() {
            monthly[i] = fnum(&r[*f]).unwrap_or(0.0).max(0.0);
        }
        if year.is_empty() {
            year = sfield(r, "statisticsyear").to_string();
            month = sfield(r, "statisticsmonth").to_string();
        }
        out.push(WaterRight {
            county: sfield(r, "countyofchanneledwaterloation").to_string(),
            basin: sfield(r, "minorstreamofchanneledwatersource").to_string(),
            purpose: sfield(r, "waterconsumptionpurpose").to_string(),
            license: sfield(r, "licenseclass").to_string(),
            authority: sfield(r, "authority").to_string(),
            monthly_m3: monthly,
        });
    }
    (out, year, month)
}

fn purpose_en(p: &str) -> &'static str {
    match p {
        "農業用水" => "Agriculture",
        "家用及公共給水" => "Domestic & public supply",
        "工業用水" => "Industry",
        "水力用水" => "Hydropower",
        "其他用途" => "Other",
        "水運" => "Navigation",
        _ => "Other",
    }
}

fn license_en(l: &str) -> &'static str {
    match l {
        "水權狀" => "Water right license",
        "臨時用水" => "Temporary water use",
        _ => "Other license class",
    }
}

/// Aggregate water rights by one dimension. Returns rows sorted by volume desc.
fn aggregate_rights(rows: &[WaterRight], group: &str) -> Vec<Value> {
    #[derive(Default)]
    struct Agg {
        count: u64,
        annual: f64,
        monthly: [f64; 12],
        by_purpose: BTreeMap<String, (u64, f64)>,
    }
    let mut map: BTreeMap<String, Agg> = BTreeMap::new();
    for r in rows {
        let key = match group {
            "basin" => {
                if r.basin.is_empty() {
                    "（未標示水系）".to_string()
                } else {
                    r.basin.clone()
                }
            }
            "purpose" => r.purpose.clone(),
            "license" => r.license.clone(),
            "authority" => r.authority.clone(),
            _ => r.county.clone(),
        };
        let a = map.entry(key).or_default();
        a.count += 1;
        a.annual += r.annual_m3();
        for i in 0..12 {
            a.monthly[i] += r.monthly_m3[i];
        }
        let p = a.by_purpose.entry(r.purpose.clone()).or_default();
        p.0 += 1;
        p.1 += r.annual_m3();
    }
    let total: f64 = map.values().map(|a| a.annual).sum();
    let total_count: u64 = map.values().map(|a| a.count).sum();
    let mut out: Vec<Value> = map
        .into_iter()
        .map(|(name, a)| {
            json!({
                "name_en": match group {
                    "purpose" => purpose_en(&name),
                    "license" => license_en(&name),
                    _ => "",
                },
                "name": name,
                "count": a.count,
                "count_share_pct": if total_count > 0 { round2(a.count as f64 * 100.0 / total_count as f64) } else { 0.0 },
                "annual_registered_m3": round2(a.annual),
                "volume_share_pct": if total > 0.0 { round2(a.annual * 100.0 / total) } else { 0.0 },
                "monthly_m3": a.monthly.iter().map(|v| round2(*v)).collect::<Vec<_>>(),
                "by_purpose": a.by_purpose.iter().map(|(p, (c, v))| json!({
                    "purpose": p, "purpose_en": purpose_en(p),
                    "count": c, "annual_registered_m3": round2(*v),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b["annual_registered_m3"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["annual_registered_m3"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

#[derive(Deserialize)]
struct RightsQ {
    group: Option<String>,
    county: Option<String>,
    purpose: Option<String>,
    license: Option<String>,
}

async fn water_rights(State(app): State<App>, Query(q): Query<RightsQ>) -> Response {
    let (rows, stale, age) = match fetch_json(&app, URL_WATER_RIGHTS).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    let (all, year, month) = parse_water_rights(&rows);
    let county = q.county.as_deref().unwrap_or("").trim();
    let purpose = q.purpose.as_deref().unwrap_or("").trim();
    let license = q.license.as_deref().unwrap_or("").trim();
    let filtered: Vec<WaterRight> = all
        .iter()
        .filter(|r| county.is_empty() || r.county == county)
        .filter(|r| purpose.is_empty() || r.purpose == purpose)
        .filter(|r| license.is_empty() || r.license == license)
        .cloned()
        .collect();
    let group = q.group.as_deref().unwrap_or("county");
    let group = if ["county", "basin", "purpose", "license", "authority"].contains(&group) {
        group
    } else {
        "county"
    };
    let total_annual: f64 = filtered.iter().map(|r| r.annual_m3()).sum();
    let mut monthly = [0.0f64; 12];
    for r in &filtered {
        for i in 0..12 {
            monthly[i] += r.monthly_m3[i];
        }
    }
    Json(json!({
        "service": "taiwan-water-use",
        "dataset": "水權統計資料",
        "dataset_en": "Water rights statistics (central authority)",
        "data_gov_tw": "https://data.gov.tw/dataset/36696",
        "upstream_url": URL_WATER_RIGHTS,
        "snapshot_year": year,
        "snapshot_month": month,
        "scope_zh": "中央主管機關核准之有效水權（不含縣市主管機關核發）；登記引用水量非實際耗水量，水力用水多為發電後回流之非耗水性引用。",
        "scope_en": "Effective water rights approved by the central authority only (county-issued rights excluded). Registered channeled volume is not actual consumption; hydropower is mostly non-consumptive (returned after generation).",
        "unit": "m3/year (sum of monthly registered channeled volume)",
        "group": group,
        "filters": { "county": county, "purpose": purpose, "license": license },
        "total_records": filtered.len(),
        "total_annual_registered_m3": round2(total_annual),
        "monthly_m3": monthly.iter().map(|v| round2(*v)).collect::<Vec<_>>(),
        "rows": aggregate_rights(&filtered, group),
        "by_purpose": aggregate_rights(&filtered, "purpose"),
        "by_license": aggregate_rights(&filtered, "license"),
        "stale": stale,
        "cache_age_secs": age,
    }))
    .into_response()
}

// ---------- water-use trends (agriculture / industry / tap domestic) ----------

fn roc_to_ce(roc: i64) -> i64 {
    roc + 1911
}

fn area_en(code: &str) -> &'static str {
    match code {
        "1" => "North",
        "2" => "Central",
        "3" => "South",
        "4" => "East",
        "5" => "Other",
        _ => "Other",
    }
}

fn area_zh(code: &str) -> &'static str {
    match code {
        "1" => "北部",
        "2" => "中部",
        "3" => "南部",
        "4" => "東部",
        "5" => "其他",
        _ => "其他",
    }
}

/// Normalize county names; upstream has mojibake for 南投縣 in some years.
fn normalize_county(name: &str) -> String {
    let n = name.trim();
    if n.contains("投縣") && n != "南投縣" {
        return "南投縣".to_string();
    }
    n.replace('\u{fffd}', "")
}

/// Year-over-year change (%) of the last point vs the previous point.
fn yoy_pct(series: &[(i64, f64)]) -> Option<f64> {
    if series.len() < 2 {
        return None;
    }
    let prev = series[series.len() - 2].1;
    let last = series[series.len() - 1].1;
    if prev == 0.0 {
        return None;
    }
    Some(round2((last - prev) * 100.0 / prev))
}

/// Compound annual growth rate (%) first -> last.
fn cagr_pct(series: &[(i64, f64)]) -> Option<f64> {
    if series.len() < 2 {
        return None;
    }
    let (y0, v0) = series[0];
    let (y1, v1) = series[series.len() - 1];
    if v0 <= 0.0 || v1 <= 0.0 || y1 <= y0 {
        return None;
    }
    Some(round2(((v1 / v0).powf(1.0 / (y1 - y0) as f64) - 1.0) * 100.0))
}

/// Least-squares slope (units per year).
fn trend_slope(series: &[(i64, f64)]) -> Option<f64> {
    if series.len() < 2 {
        return None;
    }
    let n = series.len() as f64;
    let mx = series.iter().map(|(x, _)| *x as f64).sum::<f64>() / n;
    let my = series.iter().map(|(_, y)| *y).sum::<f64>() / n;
    let num: f64 = series
        .iter()
        .map(|(x, y)| (*x as f64 - mx) * (y - my))
        .sum();
    let den: f64 = series.iter().map(|(x, _)| (*x as f64 - mx).powi(2)).sum();
    if den == 0.0 {
        return None;
    }
    Some(round2(num / den))
}

fn series_json(series: &[(i64, f64)]) -> Value {
    json!({
        "points": series.iter().map(|(y, v)| json!({ "year": y, "value": round2(*v) })).collect::<Vec<_>>(),
        "first_year": series.first().map(|p| p.0),
        "last_year": series.last().map(|p| p.0),
        "last_value": series.last().map(|p| round2(p.1)),
        "yoy_pct": yoy_pct(series),
        "cagr_pct": cagr_pct(series),
        "slope_per_year": trend_slope(series),
    })
}

/// Agriculture: approved rows only; components irrigation/aquaculture/livestock
/// by region (north/central/south/east), million m3, ROC year -> CE.
fn agriculture_series(rows: &[Value]) -> (Vec<(i64, f64)>, Vec<Value>, Vec<Value>) {
    let regions = [
        ("north", "北部", "North"),
        ("central", "中部", "Central"),
        ("south", "南部", "South"),
        ("east", "東部", "East"),
    ];
    let mut totals: BTreeMap<i64, f64> = BTreeMap::new();
    let mut components: BTreeMap<i64, (f64, f64, f64)> = BTreeMap::new(); // irrigation, aquaculture, livestock
    let mut region_rows: Vec<Value> = Vec::new();
    let mut seen_years: HashSet<i64> = HashSet::new();
    for r in rows {
        if sfield(r, "status") != "2" {
            continue;
        }
        let roc: i64 = match sfield(r, "year").parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        if !seen_years.insert(roc) {
            continue; // one approved row per year expected; keep first
        }
        let ce = roc_to_ce(roc);
        let mut year_total = 0.0;
        let mut comp = (0.0, 0.0, 0.0);
        for (key, zh, en) in regions {
            let irr = fnum(&r[format!("{key}districtirrigationthedomesticconsumptionofwater")])
                .unwrap_or(0.0);
            let aqu = fnum(&r[format!("{key}districtcultivationthedomesticconsumptionofwater")])
                .unwrap_or(0.0);
            let liv =
                fnum(&r[format!("{key}districtanimalhusbandrythedomesticconsumptionofwater")])
                    .unwrap_or(0.0);
            comp.0 += irr;
            comp.1 += aqu;
            comp.2 += liv;
            year_total += irr + aqu + liv;
            region_rows.push(json!({
                "year": ce, "region_zh": zh, "region_en": en,
                "irrigation_million_m3": round2(irr),
                "aquaculture_million_m3": round2(aqu),
                "livestock_million_m3": round2(liv),
                "total_million_m3": round2(irr + aqu + liv),
            }));
        }
        totals.insert(ce, year_total);
        components.insert(ce, comp);
    }
    let series: Vec<(i64, f64)> = totals.into_iter().collect();
    let comp_rows: Vec<Value> = components
        .into_iter()
        .map(|(y, (i, a, l))| {
            json!({ "year": y, "irrigation_million_m3": round2(i),
                    "aquaculture_million_m3": round2(a), "livestock_million_m3": round2(l) })
        })
        .collect();
    (series, comp_rows, region_rows)
}

/// Industry: approved rows only, deduped by (year, area) because upstream
/// repeats some year/area rows verbatim. Million m3, ROC year -> CE.
fn industrial_series(rows: &[Value]) -> (Vec<(i64, f64)>, Vec<Value>, Vec<Value>) {
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut totals: BTreeMap<i64, (f64, f64, f64)> = BTreeMap::new(); // total, tap, self
    let mut region_rows: Vec<Value> = Vec::new();
    for r in rows {
        if sfield(r, "status") != "2" {
            continue;
        }
        let year_s = sfield(r, "year").to_string();
        let area = sfield(r, "area").to_string();
        if !seen.insert((year_s.clone(), area.clone())) {
            continue;
        }
        let roc: i64 = match year_s.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let ce = roc_to_ce(roc);
        let total = fnum(&r["totalconsumptionofwater"]).unwrap_or(0.0);
        let tap = fnum(&r["tapconsumptionofwater"]).unwrap_or(0.0);
        let self_intake = fnum(&r["selfintakeconsumptionofwater"]).unwrap_or(0.0);
        let e = totals.entry(ce).or_default();
        e.0 += total;
        e.1 += tap;
        e.2 += self_intake;
        region_rows.push(json!({
            "year": ce, "region_zh": area_zh(&area), "region_en": area_en(&area),
            "total_million_m3": round2(total),
            "tap_million_m3": round2(tap),
            "self_intake_million_m3": round2(self_intake),
        }));
    }
    region_rows.sort_by_key(|r| r["year"].as_i64().unwrap_or(0));
    let series: Vec<(i64, f64)> = totals.iter().map(|(y, t)| (*y, t.0)).collect();
    let source_rows: Vec<Value> = totals
        .into_iter()
        .map(|(y, (t, tap, s))| {
            json!({ "year": y, "total_million_m3": round2(t),
                    "tap_million_m3": round2(tap), "self_intake_million_m3": round2(s) })
        })
        .collect();
    (series, source_rows, region_rows)
}

/// Tap-water domestic use by county. m3 -> million m3 for the national series.
fn tap_domestic_series(rows: &[Value]) -> Vec<(i64, f64)> {
    let mut totals: BTreeMap<i64, f64> = BTreeMap::new();
    for r in rows {
        let year: i64 = match sfield(r, "year").parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        *totals.entry(year).or_default() += fnum(&r["consumptionofwater"]).unwrap_or(0.0) / 1e6;
    }
    totals.into_iter().collect()
}

async fn trend(State(app): State<App>) -> Response {
    let (agri_rows, agri_stale, _) = match fetch_json(&app, URL_AGRICULTURE).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("agriculture upstream: {e}")),
    };
    let (ind_rows, ind_stale, _) = match fetch_json(&app, URL_INDUSTRIAL).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("industrial upstream: {e}")),
    };
    let (tap_rows, tap_stale, _) = match fetch_json(&app, URL_TAP_DOMESTIC).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("tap domestic upstream: {e}")),
    };
    let (agri, agri_comp, agri_regions) = agriculture_series(&agri_rows);
    let (ind, ind_source, ind_regions) = industrial_series(&ind_rows);
    let tap = tap_domestic_series(&tap_rows);
    Json(json!({
        "service": "taiwan-water-use",
        "unit": "million m3/year",
        "note_zh": "三序列範圍不同，不可直接相加為全國總用水：農業/工業為水利署各標的用水統計（審核通過列，資料至民國109年=2020年）；生活為自來水生活用水（不含自行取水與簡易自來水，至2025年）。",
        "note_en": "The three series have different scopes and must not be summed into a national total: agriculture/industry are WRA sector statistics (approved rows, through ROC 109 = 2020); domestic is tap-water domestic use only (excludes self-intake and simple tap systems, through 2025).",
        "agriculture": {
            "dataset_zh": "水利署各項農業用水統計", "dataset_en": "WRA agricultural water use by item",
            "data_gov_tw": "https://data.gov.tw/dataset/58698", "upstream_url": URL_AGRICULTURE,
            "series": series_json(&agri), "components": agri_comp, "regions": agri_regions,
            "stale": agri_stale,
        },
        "industry": {
            "dataset_zh": "水利署工業用水量來源統計", "dataset_en": "WRA industrial water use by source",
            "data_gov_tw": "https://data.gov.tw/dataset/58691", "upstream_url": URL_INDUSTRIAL,
            "series": series_json(&ind), "by_source": ind_source, "regions": ind_regions,
            "stale": ind_stale,
        },
        "tap_domestic": {
            "dataset_zh": "自來水生活用水量統計", "dataset_en": "Tap-water domestic consumption by county",
            "data_gov_tw": "https://data.gov.tw/dataset/8316", "upstream_url": URL_TAP_DOMESTIC,
            "series": series_json(&tap),
            "stale": tap_stale,
        },
    }))
    .into_response()
}

#[derive(Deserialize)]
struct CountyQ {
    year: Option<i64>,
}

async fn county_domestic(State(app): State<App>, Query(q): Query<CountyQ>) -> Response {
    let (rows, stale, age) = match fetch_json(&app, URL_TAP_DOMESTIC).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    let mut years: Vec<i64> = rows
        .iter()
        .filter_map(|r| sfield(r, "year").parse::<i64>().ok())
        .collect();
    years.sort();
    years.dedup();
    let year = q.year.filter(|y| years.contains(y)).unwrap_or_else(|| *years.last().unwrap_or(&0));
    let mut out: Vec<Value> = rows
        .iter()
        .filter(|r| sfield(r, "year").parse::<i64>().ok() == Some(year))
        .map(|r| {
            json!({
                "county": normalize_county(sfield(r, "executingunit")),
                "consumption_m3": fnum(&r["consumptionofwater"]).unwrap_or(0.0),
                "population_served": fnum(&r["populationserved"]).unwrap_or(0.0),
                "per_person_per_day_litre": fnum(&r["thedailydomesticconsumptionofwaterperperson"]).map(round2),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b["consumption_m3"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["consumption_m3"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let total: f64 = out.iter().map(|r| r["consumption_m3"].as_f64().unwrap_or(0.0)).sum();
    Json(json!({
        "service": "taiwan-water-use",
        "dataset_zh": "自來水生活用水量統計",
        "dataset_en": "Tap-water domestic consumption by county",
        "data_gov_tw": "https://data.gov.tw/dataset/8316",
        "upstream_url": URL_TAP_DOMESTIC,
        "scope_zh": "自來水生活用水（不含自行取水、簡易自來水與工業用水）",
        "scope_en": "Tap-water domestic use only (excludes self-intake, simple tap systems and industrial use)",
        "year": year,
        "available_years": years,
        "total_m3": round2(total),
        "rows": out,
        "stale": stale,
        "cache_age_secs": age,
    }))
    .into_response()
}

// ---------- sources ----------

async fn sources(State(app): State<App>) -> Response {
    async fn probe(app: &App, url: &str) -> (bool, usize, bool, String) {
        match fetch_json(app, url).await {
            Ok((rows, stale, _)) => (true, rows.len(), stale, String::new()),
            Err(e) => (false, 0, false, e),
        }
    }
    let (wr_ok, wr_n, wr_stale, wr_err) = probe(&app, URL_WATER_RIGHTS).await;
    let (tap_ok, tap_n, tap_stale, tap_err) = probe(&app, URL_TAP_DOMESTIC).await;
    let (ind_ok, ind_n, ind_stale, ind_err) = probe(&app, URL_INDUSTRIAL).await;
    let (agri_ok, agri_n, agri_stale, agri_err) = probe(&app, URL_AGRICULTURE).await;
    let mk = |id: &str, zh: &str, en: &str, page: &str, url: &str, api: &str,
              ok: bool, n: usize, stale: bool, err: String, note_zh: &str, note_en: &str| {
        json!({
            "id": id, "name_zh": zh, "name_en": en, "data_gov_tw": page,
            "upstream_url": url, "auth": "none", "api": api,
            "status": if ok { "ok" } else { "error" }, "records": n,
            "stale": stale,
            "error": if err.is_empty() { Value::Null } else { json!(err) },
            "note_zh": note_zh, "note_en": note_en,
        })
    };
    Json(json!({
        "service": "taiwan-water-use",
        "version": env!("CARGO_PKG_VERSION"),
        "cache_ttl_secs": CACHE_TTL_SECS,
        "verified": "2026-12-25",
        "sources": [
            mk("water-rights", "水權統計資料（中央主管機關有效水權）",
               "Water rights statistics (central authority, effective rights)",
               "https://data.gov.tw/dataset/36696", URL_WATER_RIGHTS, "/api/water-rights",
               wr_ok, wr_n, wr_stale, wr_err,
               "月快照；縣市/水系/標的/狀照類別彙總。上游無權利人個資欄位，本服務不輸出逐筆紀錄。",
               "Monthly snapshot aggregated by county/basin/purpose/license. Upstream carries no holder personal data; this service never returns per-record rows."),
            mk("tap-domestic", "自來水生活用水量統計（縣市別）",
               "Tap-water domestic consumption by county",
               "https://data.gov.tw/dataset/8316", URL_TAP_DOMESTIC, "/api/county-domestic",
               tap_ok, tap_n, tap_stale, tap_err,
               "西元年縣市別；僅自來水生活用水，不含自行取水。",
               "County by calendar year; tap-water domestic use only, excludes self-intake."),
            mk("industrial", "水利署工業用水量來源統計（區域別）",
               "WRA industrial water use by source and region",
               "https://data.gov.tw/dataset/58691", URL_INDUSTRIAL, "/api/trend",
               ind_ok, ind_n, ind_stale, ind_err,
               "民國年、百萬立方公尺；僅審核通過列並去重，資料至民國109年（2020）。",
               "ROC years, million m3; approved rows only, deduplicated, through ROC 109 (2020)."),
            mk("agriculture", "水利署各項農業用水統計（區域別）",
               "WRA agricultural water use by item and region",
               "https://data.gov.tw/dataset/58698", URL_AGRICULTURE, "/api/trend",
               agri_ok, agri_n, agri_stale, agri_err,
               "民國年、百萬立方公尺；灌溉/養殖/畜牧，僅審核通過列，資料至民國109年（2020）。",
               "ROC years, million m3; irrigation/aquaculture/livestock, approved rows only, through ROC 109 (2020)."),
            {
                "id": "domestic-total", "name_zh": "水利署生活用水量統計（58694）",
                "name_en": "WRA domestic water use statistics (58694)",
                "data_gov_tw": "https://data.gov.tw/dataset/58694",
                "upstream_url": "https://opendata.wra.gov.tw/api/v2/a6f34dee-05f3-48e9-9fb1-94c688609018?format=JSON",
                "auth": "none", "api": null, "status": "not-integrated", "records": 0,
                "stale": false, "error": null,
                "note_zh": "實測可存取但未串接：縣市代碼列重複（如民國109年同代碼兩列且缺縣市）、最新審核通過至民國109年，品質不足以彙總。生活用水改用 8316 自來水部分並標示範圍。",
                "note_en": "Reachable when tested but not integrated: duplicated county-code rows (e.g. ROC 109) with missing counties and approved data only through ROC 109. Domestic use uses dataset 8316 (tap-water portion, scope labelled) instead.",
            },
            {
                "id": "county-issued-rights", "name_zh": "縣市主管機關核發之水權",
                "name_en": "County-issued water rights",
                "data_gov_tw": null, "upstream_url": null,
                "auth": "none", "api": null, "status": "not-integrated", "records": 0,
                "stale": false, "error": null,
                "note_zh": "未串接：36696 範圍僅中央主管機關核准之有效水權，未找到涵蓋地方核發水權之免金鑰彙總資料集，不假造補齊。",
                "note_en": "Not integrated: dataset 36696 covers central-authority rights only, and no key-free aggregate dataset covering county-issued rights was found. Nothing is fabricated to fill the gap.",
            },
        ],
    }))
    .into_response()
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok", "service": "taiwan-water-use", "version": env!("CARGO_PKG_VERSION") }))
}

// ---------- CSV export ----------

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[derive(Deserialize)]
struct ExportQ {
    dataset: Option<String>,
    year: Option<i64>,
}

async fn export_csv(State(app): State<App>, Query(q): Query<ExportQ>) -> Response {
    let dataset = q.dataset.as_deref().unwrap_or("water-rights-county");
    let mut out = String::from("\u{feff}"); // BOM for Excel zh-TW
    let filename;
    match dataset {
        "water-rights-county" | "water-rights-basin" | "water-rights-purpose"
        | "water-rights-license" => {
            let group = dataset.trim_start_matches("water-rights-");
            let (rows, _, _) = match fetch_json(&app, URL_WATER_RIGHTS).await {
                Ok(v) => v,
                Err(e) => return err_json(StatusCode::BAD_GATEWAY, &e),
            };
            let (all, year, month) = parse_water_rights(&rows);
            out.push_str(&format!(
                "# taiwan-water-use water rights aggregate by {group}; snapshot {year}-{month}; source data.gov.tw/dataset/36696 (central authority only)\n"
            ));
            out.push_str("name,count,count_share_pct,annual_registered_m3,volume_share_pct\n");
            for r in aggregate_rights(&all, group) {
                out.push_str(&format!(
                    "{},{},{},{},{}\n",
                    csv_escape(r["name"].as_str().unwrap_or("")),
                    r["count"],
                    r["count_share_pct"],
                    r["annual_registered_m3"],
                    r["volume_share_pct"]
                ));
            }
            filename = format!("water-rights-{group}.csv");
        }
        "trend" => {
            let (agri_rows, _, _) = match fetch_json(&app, URL_AGRICULTURE).await {
                Ok(v) => v,
                Err(e) => return err_json(StatusCode::BAD_GATEWAY, &e),
            };
            let (ind_rows, _, _) = match fetch_json(&app, URL_INDUSTRIAL).await {
                Ok(v) => v,
                Err(e) => return err_json(StatusCode::BAD_GATEWAY, &e),
            };
            let (tap_rows, _, _) = match fetch_json(&app, URL_TAP_DOMESTIC).await {
                Ok(v) => v,
                Err(e) => return err_json(StatusCode::BAD_GATEWAY, &e),
            };
            let (agri, _, _) = agriculture_series(&agri_rows);
            let (ind, _, _) = industrial_series(&ind_rows);
            let tap = tap_domestic_series(&tap_rows);
            let ag: BTreeMap<i64, f64> = agri.into_iter().collect();
            let idm: BTreeMap<i64, f64> = ind.into_iter().collect();
            let tm: BTreeMap<i64, f64> = tap.into_iter().collect();
            let mut years: Vec<i64> = ag.keys().chain(idm.keys()).chain(tm.keys()).cloned().collect();
            years.sort();
            years.dedup();
            out.push_str("# taiwan-water-use trend; unit million m3/year; agriculture=data.gov.tw/58698 industry=58691 tap_domestic=8316; scopes differ, do not sum\n");
            out.push_str("year,agriculture_million_m3,industry_million_m3,tap_domestic_million_m3\n");
            for y in years {
                let f = |m: &BTreeMap<i64, f64>| {
                    m.get(&y).map(|v| format!("{:.2}", v)).unwrap_or_default()
                };
                out.push_str(&format!("{},{},{},{}\n", y, f(&ag), f(&idm), f(&tm)));
            }
            filename = "water-use-trend.csv".to_string();
        }
        "county-domestic" => {
            let (rows, _, _) = match fetch_json(&app, URL_TAP_DOMESTIC).await {
                Ok(v) => v,
                Err(e) => return err_json(StatusCode::BAD_GATEWAY, &e),
            };
            let mut years: Vec<i64> = rows
                .iter()
                .filter_map(|r| sfield(r, "year").parse::<i64>().ok())
                .collect();
            years.sort();
            years.dedup();
            let year = q.year.filter(|y| years.contains(y)).unwrap_or_else(|| *years.last().unwrap_or(&0));
            out.push_str(&format!(
                "# taiwan-water-use tap-water domestic consumption by county {year}; source data.gov.tw/dataset/8316\n"
            ));
            out.push_str("county,consumption_m3,population_served,per_person_per_day_litre\n");
            for r in rows.iter().filter(|r| sfield(r, "year").parse::<i64>().ok() == Some(year)) {
                out.push_str(&format!(
                    "{},{},{},{}\n",
                    csv_escape(&normalize_county(sfield(r, "executingunit"))),
                    fnum(&r["consumptionofwater"]).unwrap_or(0.0),
                    fnum(&r["populationserved"]).unwrap_or(0.0),
                    fnum(&r["thedailydomesticconsumptionofwaterperperson"])
                        .map(|v| format!("{:.2}", v))
                        .unwrap_or_default()
                ));
            }
            filename = format!("county-domestic-{year}.csv");
        }
        _ => return err_json(StatusCode::BAD_REQUEST, "unknown dataset"),
    }
    Response::builder()
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .body(axum::body::Body::from(out))
        .unwrap()
}

// ---------- CSV import (aggregate only; personal columns dropped) ----------

const PERSONAL_HINTS: [&str; 24] = [
    "姓名", "權利人", "水權人", "申請人", "身分證", "身份證", "統一編號", "電話",
    "手機", "住址", "地址", "email", "e-mail", "name", "holder", "applicant",
    "id_number", "national_id", "phone", "mobile", "address", "contact",
    "owner", "person",
];

fn is_personal_column(header: &str) -> bool {
    let h = header.trim().to_lowercase();
    PERSONAL_HINTS.iter().any(|hint| h.contains(hint))
}

/// Minimal RFC4180-style CSV parser (quotes, escaped quotes, CRLF, BOM).
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => row.push(std::mem::take(&mut field)),
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.into_iter()
        .filter(|r| r.iter().any(|c| !c.trim().is_empty()))
        .collect()
}

#[derive(Deserialize)]
struct ImportIn {
    csv: String,
}

fn find_col(headers: &[String], hints: &[&str]) -> Option<usize> {
    headers.iter().position(|h| {
        let hl = h.trim().to_lowercase();
        hints.iter().any(|hint| hl == *hint || hl.contains(hint))
    })
}

fn import_aggregate(csv: &str) -> Result<Value, String> {
    if csv.len() > 2_000_000 {
        return Err("CSV too large (max 2 MB)".to_string());
    }
    let rows = parse_csv(csv);
    if rows.len() < 2 {
        return Err("CSV needs a header row and at least one data row".to_string());
    }
    let headers = &rows[0];
    // 個資欄位先標記捨棄，之後完全不讀取其值。
    let dropped: Vec<String> = headers
        .iter()
        .filter(|h| is_personal_column(h))
        .map(|h| h.trim().to_string())
        .collect();
    let usable = |idx: Option<usize>| idx.filter(|i| !is_personal_column(&headers[*i]));
    let year_i = usable(find_col(headers, &["year", "年份", "年度"]));
    let county_i = usable(find_col(headers, &["county", "縣市"]));
    let basin_i = usable(find_col(headers, &["basin", "流域", "水系", "河川"]));
    let purpose_i = usable(find_col(headers, &["purpose", "標的", "用途"]));
    let volume_i = usable(find_col(
        headers,
        &["volume_m3", "annual_registered_m3", "consumption_m3", "用水量", "引用水量", "水量", "volume"],
    ));
    let count_i = usable(find_col(headers, &["count", "件數"]));
    let volume_i = match volume_i {
        Some(i) => i,
        None => {
            return Err(
                "no volume column found (expected one of volume_m3/用水量/引用水量/水量)".to_string(),
            )
        }
    };
    if rows.len() - 1 > 50_000 {
        return Err("too many rows (max 50000)".to_string());
    }
    let mut by_county: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut by_basin: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut by_purpose: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut by_year: BTreeMap<i64, f64> = BTreeMap::new();
    let mut used = 0usize;
    let mut skipped = 0usize;
    let mut total_volume = 0.0f64;
    let mut total_count = 0.0f64;
    for row in &rows[1..] {
        let get = |i: Option<usize>| -> String {
            i.and_then(|idx| row.get(idx)).map(|s| s.trim().to_string()).unwrap_or_default()
        };
        let volume: f64 = match get(Some(volume_i)).replace(',', "").parse() {
            Ok(v) if v >= 0.0 => v,
            _ => {
                skipped += 1;
                continue;
            }
        };
        let count: f64 = get(count_i).replace(',', "").parse().unwrap_or(1.0);
        used += 1;
        total_volume += volume;
        total_count += count;
        for (map, key) in [
            (&mut by_county, get(county_i)),
            (&mut by_basin, get(basin_i)),
            (&mut by_purpose, get(purpose_i)),
        ] {
            if !key.is_empty() {
                let e = map.entry(key).or_default();
                e.0 += count;
                e.1 += volume;
            }
        }
        if let Ok(mut y) = get(year_i).parse::<i64>() {
            if y < 1000 {
                y = roc_to_ce(y); // 民國年自動換算
            }
            *by_year.entry(y).or_default() += volume;
        }
    }
    let agg = |map: BTreeMap<String, (f64, f64)>| -> Vec<Value> {
        let mut v: Vec<Value> = map
            .into_iter()
            .map(|(name, (c, vol))| {
                json!({ "name": name, "count": round2(c), "volume_m3": round2(vol),
                        "volume_share_pct": if total_volume > 0.0 { round2(vol * 100.0 / total_volume) } else { 0.0 } })
            })
            .collect();
        v.sort_by(|a, b| {
            b["volume_m3"].as_f64().unwrap_or(0.0)
                .partial_cmp(&a["volume_m3"].as_f64().unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        v
    };
    let year_series: Vec<(i64, f64)> = by_year.into_iter().collect();
    Ok(json!({
        "rows_total": rows.len() - 1,
        "rows_used": used,
        "rows_skipped": skipped,
        "dropped_personal_columns": dropped,
        "total_count": round2(total_count),
        "total_volume_m3": round2(total_volume),
        "by_county": agg(by_county),
        "by_basin": agg(by_basin),
        "by_purpose": agg(by_purpose),
        "by_year": series_json(&year_series),
        "note_zh": "僅彙總統計；個資欄位（姓名/權利人/身分證/電話/地址等）於匯入時即捨棄，不儲存、不回傳其值。",
        "note_en": "Aggregates only; personal columns (name/holder/id/phone/address etc.) are dropped on import and their values are neither stored nor returned.",
    }))
}

async fn import_csv(Json(input): Json<ImportIn>) -> Response {
    match import_aggregate(&input.csv) {
        Ok(v) => Json(v).into_response(),
        Err(e) => err_json(StatusCode::BAD_REQUEST, &e),
    }
}

// ---------- systemd socket activation + idle auto-exit (house pattern) ----------

static LAST_ACTIVITY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn idle_now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn track_activity(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    next.run(req).await
}

fn spawn_idle_exit() {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    let timeout: u64 = std::env::var("IDLE_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    if timeout == 0 {
        return;
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(timeout.min(5).max(1)));
        let last = LAST_ACTIVITY.load(std::sync::atomic::Ordering::Relaxed);
        if idle_now_secs().saturating_sub(last) >= timeout {
            println!("idle timeout ({timeout}s) reached, exiting");
            std::process::exit(0);
        }
    });
}

async fn make_listener(addr: &str) -> std::io::Result<tokio::net::TcpListener> {
    let listen_fds: i32 = std::env::var("LISTEN_FDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if listen_fds >= 1 {
        use std::os::unix::io::FromRawFd;
        // systemd passes the listening socket as fd 3.
        let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
        std_listener.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(std_listener)
    } else {
        tokio::net::TcpListener::bind(&addr).await
    }
}

#[tokio::main]
async fn main() {
    let app_state = App {
        cache: Arc::new(Mutex::new(HashMap::new())),
    };
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/health", get(health))
        .route("/api/sources", get(sources))
        .route("/api/water-rights", get(water_rights))
        .route("/api/trend", get(trend))
        .route("/api/county-domestic", get(county_domestic))
        .route("/api/export.csv", get(export_csv))
        .route("/api/import", post(import_csv))
        .layer(axum::extract::DefaultBodyLimit::max(4 * 1024 * 1024))
        .with_state(app_state)
        .layer(axum::middleware::from_fn(track_activity));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8906);
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| format!("127.0.0.1:{port}"));
    println!("taiwan-water-use listening on http://{addr}");
    let listener = match make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    spawn_idle_exit();
    if let Err(e) = axum::serve(listener, app).await { eprintln!("error: server failed: {e}"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn right(county: &str, basin: &str, purpose: &str, monthly: f64) -> WaterRight {
        WaterRight {
            county: county.to_string(),
            basin: basin.to_string(),
            purpose: purpose.to_string(),
            license: "水權狀".to_string(),
            authority: "經濟部水利署".to_string(),
            monthly_m3: [monthly; 12],
        }
    }

    #[test]
    fn aggregate_rights_by_county_and_purpose() {
        let rows = vec![
            right("桃園市", "大漢溪", "農業用水", 100.0),
            right("桃園市", "大漢溪", "工業用水", 50.0),
            right("花蓮縣", "秀姑巒溪", "水力用水", 1000.0),
        ];
        let by_county = aggregate_rights(&rows, "county");
        assert_eq!(by_county[0]["name"], json!("花蓮縣"));
        assert_eq!(by_county[0]["count"], json!(1));
        assert_eq!(by_county[0]["annual_registered_m3"], json!(12000.0));
        let taoyuan = by_county.iter().find(|r| r["name"] == json!("桃園市")).unwrap();
        assert_eq!(taoyuan["count"], json!(2));
        assert_eq!(taoyuan["annual_registered_m3"], json!(1800.0));
        assert_eq!(taoyuan["by_purpose"].as_array().unwrap().len(), 2);
        let by_purpose = aggregate_rights(&rows, "purpose");
        assert_eq!(by_purpose[0]["name"], json!("水力用水"));
        // shares sum to ~100
        let share: f64 = by_county
            .iter()
            .map(|r| r["volume_share_pct"].as_f64().unwrap())
            .sum();
        assert!((share - 100.0).abs() < 0.1);
    }

    #[test]
    fn parse_water_rights_monthly_fields() {
        let mut row = json!({
            "countyofchanneledwaterloation": "桃園市",
            "minorstreamofchanneledwatersource": "大漢溪",
            "waterconsumptionpurpose": "農業用水",
            "licenseclass": "水權狀",
            "authority": "經濟部水利署北區水資源分署",
            "statisticsyear": "2026", "statisticsmonth": "10",
            "serialnumber": "999"
        });
        for f in MONTH_FIELDS {
            row[f] = json!("100");
        }
        let (parsed, year, month) = parse_water_rights(&[row]);
        assert_eq!((year.as_str(), month.as_str()), ("2026", "10"));
        assert_eq!(parsed[0].annual_m3(), 1200.0);
    }

    #[test]
    fn trend_statistics() {
        let s = vec![(2020, 100.0), (2021, 110.0), (2022, 121.0)];
        assert_eq!(yoy_pct(&s), Some(10.0));
        assert_eq!(cagr_pct(&s), Some(10.0));
        // slope of 100,110,121 over 2020-2022 = 10.5/yr
        assert_eq!(trend_slope(&s), Some(10.5));
        assert_eq!(yoy_pct(&[(2020, 1.0)]), None);
        assert_eq!(roc_to_ce(109), 2020);
    }

    #[test]
    fn industrial_dedupes_and_filters_status() {
        let rows = vec![
            json!({"year":"109","area":"1","status":"2","totalconsumptionofwater":"100","tapconsumptionofwater":"40","selfintakeconsumptionofwater":"60"}),
            json!({"year":"109","area":"1","status":"2","totalconsumptionofwater":"100","tapconsumptionofwater":"40","selfintakeconsumptionofwater":"60"}),
            json!({"year":"109","area":"2","status":"4","totalconsumptionofwater":"999","tapconsumptionofwater":"0","selfintakeconsumptionofwater":"0"}),
            json!({"year":"108","area":"1","status":"2","totalconsumptionofwater":"90","tapconsumptionofwater":"30","selfintakeconsumptionofwater":"60"}),
        ];
        let (series, _, regions) = industrial_series(&rows);
        assert_eq!(series, vec![(2019, 90.0), (2020, 100.0)]);
        assert_eq!(regions.len(), 2);
    }

    #[test]
    fn agriculture_components_sum() {
        let mut row = json!({"year":"109","status":"2"});
        for region in ["north", "central", "south", "east"] {
            row[format!("{region}districtirrigationthedomesticconsumptionofwater")] = json!("10");
            row[format!("{region}districtcultivationthedomesticconsumptionofwater")] = json!("2");
            row[format!("{region}districtanimalhusbandrythedomesticconsumptionofwater")] =
                json!("1");
        }
        let (series, comp, regions) = agriculture_series(&[row]);
        assert_eq!(series, vec![(2020, 52.0)]);
        assert_eq!(comp[0]["irrigation_million_m3"], json!(40.0));
        assert_eq!(regions.len(), 4);
    }

    #[test]
    fn normalize_county_mojibake() {
        assert_eq!(normalize_county("南投縣"), "南投縣");
        assert_eq!(normalize_county("\u{fffd}\u{fffd}投縣"), "南投縣");
        assert_eq!(normalize_county(" 桃園市 "), "桃園市");
    }

    #[test]
    fn import_drops_personal_columns() {
        let csv = "year,county,purpose,volume_m3,權利人姓名,身分證字號,phone\n\
                   2024,桃園市,農業用水,1000,王小明,A123456789,0912345678\n\
                   2025,桃園市,工業用水,500,李小華,B987654321,0987654321\n\
                   2025,花蓮縣,農業用水,300,陳小英,C111111111,0900000000\n";
        let out = import_aggregate(csv).unwrap();
        assert_eq!(out["rows_used"], json!(3));
        assert_eq!(out["total_volume_m3"], json!(1800.0));
        let dropped = out["dropped_personal_columns"].as_array().unwrap();
        assert_eq!(dropped.len(), 3);
        let text = out.to_string();
        for secret in ["王小明", "A123456789", "0912345678", "李小華"] {
            assert!(!text.contains(secret), "personal value leaked: {secret}");
        }
        assert_eq!(out["by_county"][0]["name"], json!("桃園市"));
        assert_eq!(out["by_year"]["last_year"], json!(2025));
    }

    #[test]
    fn import_roc_year_and_quoted_csv() {
        let csv = "年份,縣市,用水量\n109,\"桃園市\",100\n110,\"桃園市\",110\n";
        let out = import_aggregate(csv).unwrap();
        assert_eq!(out["by_year"]["first_year"], json!(2020));
        assert_eq!(out["by_year"]["yoy_pct"], json!(10.0));
        assert!(import_aggregate("a,b\n1,2\n").is_err());
    }

    #[test]
    fn parse_csv_quotes_and_bom() {
        let rows = parse_csv("\u{feff}a,b\n\"x,y\",\"q\"\"z\"\n");
        assert_eq!(rows[1], vec!["x,y".to_string(), "q\"z".to_string()]);
    }
}
