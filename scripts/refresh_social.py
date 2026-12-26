#!/usr/bin/env python3
"""Fetch Taipei social-housing project progress (keyless UDD BigData API) and
normalize into data/social_housing.json. MOI pip.moi.gov.tw is WAF-blocked for
programmatic access and Taichung open-data API requires auth (probed
2026-12-26), so those remain official-portal links only, never invented."""
import collections, datetime, json, subprocess, sys

URL = "https://hms.udd.gov.taipei/api/BigData/project"
DISTRICT_EN = {"中正區":"Zhongzheng","大同區":"Datong","中山區":"Zhongshan","松山區":"Songshan",
 "大安區":"Da'an","萬華區":"Wanhua","信義區":"Xinyi","士林區":"Shilin","北投區":"Beitou",
 "內湖區":"Neihu","南港區":"Nangang","文山區":"Wenshan","新店區":"Xindian","三重區":"Sanchong"}
PROGRESS_EN = {"已完工":"completed","施工中及待開工":"under_construction_or_pending",
 "規劃中":"planning","都更聯開分回":"urban_renewal_shareback"}

def num(s):
    try: return int(str(s).replace(",", ""))
    except Exception: return None

def main():
    raw = subprocess.run(["curl", "-fsSL", "-m", "60", URL], capture_output=True, check=True).stdout
    rows = json.loads(raw)
    out, dropped = [], 0
    for r in rows:
        try: lat, lon = float(r["lat"]), float(r["lng"])
        except Exception: lat = lon = None
        if lat is not None and not (21.5 <= lat <= 25.5 and 119.0 <= lon <= 122.5):
            lat = lon = None
        if lat is None: dropped += 1  # kept in list, excluded from map only
        district = (r.get("distict") or "").strip()
        county = "新北市" if district in ("新店區", "三重區") else "臺北市"
        out.append({
            "name_zh": (r.get("name") or "").strip(),
            "county_zh": county,
            "county_en": "New Taipei City" if county == "新北市" else "Taipei City",
            "district_zh": district,
            "district_en": DISTRICT_EN.get(district, district),
            "address_zh": (r.get("address") or "").strip(),
            "lat": lat, "lon": lon,
            "households": num(r.get("houseHolds")),
            "persons": num(r.get("persons")),
            "floors_zh": (r.get("floors") or "").strip(),
            "progress_zh": (r.get("progress") or "").strip(),
            "progress_en": PROGRESS_EN.get((r.get("progress") or "").strip(), "cannot_judge"),
        })
    by_progress = collections.Counter(x["progress_zh"] for x in out)
    doc = {
        "fetched": datetime.date.today().isoformat(),
        "source": "Taipei City Urban Development Department BigData API (keyless), " + URL,
        "note": "Taipei-managed projects only (incl. 2 in New Taipei). MOI pip.moi.gov.tw programmatic access is WAF-rejected and Taichung open-data API requires auth (probed 2026-12-26); other counties are official-portal links only, counts are never invented.",
        "no_coords_map_excluded": dropped,
        "stats": {
            "projects": len(out),
            "households_total": sum(x["households"] or 0 for x in out),
            "by_progress": dict(by_progress),
            "by_district": dict(collections.Counter(x["district_zh"] for x in out)),
        },
        "projects": out,
    }
    with open("data/social_housing.json", "w", encoding="utf-8") as f:
        json.dump(doc, f, ensure_ascii=False, indent=1)
    print(doc["fetched"], doc["stats"], "dropped", dropped)

if __name__ == "__main__":
    main()
