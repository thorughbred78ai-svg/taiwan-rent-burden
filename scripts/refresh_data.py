#!/usr/bin/env python3
"""Download MOI real-price quarterly batch (keyless) and aggregate county medians.
Address / personal columns are never read into output; only district, totals, areas.
Usage: refresh_data.py [season]  e.g. 115S3 (default: latest complete guess, falls back)."""
import csv, io, json, re, statistics, sys, urllib.request, zipfile, datetime
META = {  # code: (zh, en, lat, lon, subsidy zone default)
 "a":("臺北市","Taipei City",25.03,121.56,"A"),"f":("新北市","New Taipei City",25.01,121.46,"B"),
 "h":("桃園市","Taoyuan City",24.99,121.30,"B"),"b":("臺中市","Taichung City",24.14,120.68,"B"),
 "d":("臺南市","Tainan City",22.99,120.21,"C"),"e":("高雄市","Kaohsiung City",22.62,120.31,"C"),
 "c":("基隆市","Keelung City",25.13,121.74,"D"),"g":("宜蘭縣","Yilan County",24.70,121.74,"D"),
 "j":("新竹縣","Hsinchu County",24.83,121.01,"B"),"o":("新竹市","Hsinchu City",24.80,120.97,"B"),
 "k":("苗栗縣","Miaoli County",24.49,120.82,"D"),"n":("彰化縣","Changhua County",23.99,120.48,"D"),
 "m":("南投縣","Nantou County",23.84,120.99,"D"),"p":("雲林縣","Yunlin County",23.71,120.43,"D"),
 "q":("嘉義縣","Chiayi County",23.45,120.29,"D"),"i":("嘉義市","Chiayi City",23.48,120.45,"D"),
 "t":("屏東縣","Pingtung County",22.55,120.62,"D"),"u":("花蓮縣","Hualien County",23.98,121.60,"D"),
 "v":("臺東縣","Taitung County",22.76,121.14,"D"),"x":("澎湖縣","Penghu County",23.57,119.58,"D"),
 "w":("金門縣","Kinmen County",24.43,118.32,"D"),"z":("連江縣","Lienchiang County",26.16,119.95,"D")}
def fetch(season):
    url=f"https://plvr.land.moi.gov.tw/DownloadSeason?season={season}&type=zip&fileName=lvr_landcsv.zip"
    import subprocess, tempfile, os
    with tempfile.NamedTemporaryFile(suffix=".zip",delete=False) as t: path=t.name
    subprocess.run(["curl","-fsSL","-m","180","-A","Mozilla/5.0","-o",path,url],check=True)
    return zipfile.ZipFile(path)
def rows(z,fn):
    if fn not in z.namelist(): return []
    r=list(csv.reader(io.StringIO(z.read(fn).decode("utf-8-sig")))); h=r[0]
    return [dict(zip(h,x)) for x in r[2:] if len(x)==len(h)]
def num(s):
    try: return float(s)
    except Exception: return 0.0
def med(v): return round(statistics.median(v)) if v else None
def main():
    season=sys.argv[1] if len(sys.argv)>1 else "115S3"
    import os
    z=zipfile.ZipFile(os.environ["LVR_ZIP"]) if os.environ.get("LVR_ZIP") else fetch(season); out=[]
    for code,(zh,en,lat,lon,zone) in META.items():
        rent=[x for x in rows(z,f"{code}_lvr_land_c.csv") if num(x["總額元"])>0 and num(x["建物總面積平方公尺"])>0 and "車位" not in x["交易標的"]]
        sale=[x for x in rows(z,f"{code}_lvr_land_a.csv") if num(x["總價元"])>100000 and num(x["建物移轉總面積平方公尺"])>0 and "車位" not in x["交易標的"]]
        districts={}
        for x in rent: districts.setdefault(x["鄉鎮市區"],[]).append(num(x["總額元"]))
        out.append({"code":code,"name_zh":zh,"name_en":en,"lat":lat,"lon":lon,"subsidy_zone":zone,
          "rent_n":len(rent),"rent_median":med([num(x["總額元"]) for x in rent]),
          "rent_per_ping":med([num(x["總額元"])/(num(x["建物總面積平方公尺"])/3.30579) for x in rent]),
          "sale_n":len(sale),"sale_median":med([num(x["總價元"]) for x in sale]),
          "sale_per_ping":med([num(x["單價元平方公尺"])*3.30579 for x in sale if num(x["單價元平方公尺"])>0]),
          "districts":[{"name_zh":k,"rent_n":len(v),"rent_median":med(v) if len(v)>=10 else None}
                       for k,v in sorted(districts.items(),key=lambda kv:-len(kv[1]))]})
    doc={"season":season,"generated":datetime.date.today().isoformat(),
      "source":"MOI real-price registry quarterly batch via plvr.land.moi.gov.tw (data.gov.tw dataset 18703), keyless",
      "privacy":"Aggregated medians only; address/personal columns dropped, never stored.",
      "counties":out}
    with open("data/counties.json","w",encoding="utf-8") as f: json.dump(doc,f,ensure_ascii=False,indent=1)
    print(season, [(c["name_en"],c["rent_n"],c["rent_median"]) for c in out])
if __name__=="__main__": main()
