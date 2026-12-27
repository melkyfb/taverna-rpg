import os, json, urllib.request as http, uuid, time
from urllib.error import HTTPError
from concurrent.futures import ThreadPoolExecutor

owner=str(uuid.uuid4())
base = os.getenv("URL", "http://127.0.0.1:8080") + "/api"
def call(path, body=None, status=200):
    try:
        r = http.urlopen(http.Request(base + path, None if body is None else json.dumps(body).encode(),
                         {"X-Session":owner,"Content-Type":"application/json"}),timeout=5)
    except HTTPError as e:
        r=e
    assert r.status==status,(r.status,r.read())
    return json.load(r) if status<400 else None

def create():
    c=call("/campaigns",{},201)
    return "/campaigns/"+c["id"],c

p,c=create()
assert c["version"]==1 and not c["held"]
def action(v=1):
    return dict(request_id=str(uuid.uuid4()),expected_version=v,item_id=c["item"])
def result(a):
    for _ in range(100):
        r=call(p+"/requests/"+a["request_id"])
        if r["status"]!="pending": return r
        time.sleep(.05)
    raise AssertionError("timeout")
a,b=action(),action()
q,d=create()
call(q+"/actions",a,404)
with ThreadPoolExecutor(2) as ex:
    list(ex.map(lambda x:call(p+"/actions",x,202),[a,b]))
if result(a)["status"]!="done": a,b=b,a
assert result(a)["status"]=="done" and result(b)["status"]=="conflict"
assert call(p+"/actions",a,202)==result(a)
call(p+"/actions",dict(a,item_id=d["item"]),409)
x=action(2)
call(p+"/actions",x,202)
assert result(x)["status"]=="rejected"
assert call(p)["version"]==2 and call(p)["held"]
assert call(p+"/replay")==call(p)
print("OK: criação, isolamento, concorrência, repetição, rejeição e replay")
