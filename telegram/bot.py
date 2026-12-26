#!/usr/bin/env python3
"""Example only. Token from env, whitelist enforced, no secrets in code."""
import json, os, time, urllib.request
TOKEN=os.environ["TELEGRAM_BOT_TOKEN"]
WHITE={int(x) for x in os.environ.get("TELEGRAM_WHITELIST","").split(",") if x.strip()}
API=os.environ.get("RENT_BURDEN_API","http://127.0.0.1:8932")
def call(method,payload):
    req=urllib.request.Request(f"https://api.telegram.org/bot{TOKEN}/{method}",
        data=json.dumps(payload).encode(),headers={"Content-Type":"application/json"})
    return json.load(urllib.request.urlopen(req,timeout=30))
def get(path):
    return json.load(urllib.request.urlopen(API+path,timeout=10))
offset=0
while True:
    for u in call("getUpdates",{"offset":offset,"timeout":25}).get("result",[]):
        offset=u["update_id"]+1; m=u.get("message") or {}
        chat=(m.get("chat") or {}).get("id"); text=m.get("text","")
        if chat not in WHITE: continue
        try:
            p=text.split()
            if p[:1]==["/rent"] and len(p)==2: reply=str(get(f"/api/county?code={p[1]}"))
            elif p[:1]==["/burden"] and len(p)==3: reply=str(get(f"/api/calc/rent-burden?rent={p[1]}&income={p[2]}"))
            else: reply="Usage: /rent <code> | /burden <rent> <income>"
        except Exception as e: reply=f"cannot-judge: {type(e).__name__}"
        call("sendMessage",{"chat_id":chat,"text":reply[:3500]})
    time.sleep(1)
