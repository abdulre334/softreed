import json,os,re,shutil,socket,subprocess,sys,tempfile,threading,http.client
from concurrent.futures import ThreadPoolExecutor
reed, src = sys.argv[1:3]; d = tempfile.mkdtemp() + "/n"; shutil.copytree(src, d); port = 18231
p = subprocess.Popen([reed, "run"], cwd=d, env=os.environ | {"PORT": str(port)}, stderr=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True); L = []
while "listening on" not in (L.append(p.stderr.readline()) or L[-1]): pass
port = int(re.search(r":(\d+) ", L[-1])[1]); threading.Thread(target=p.stderr.read, daemon=True).start()
def post(path, x):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=60); c.request("POST", path, json.dumps(x), {"content-type": "application/json", "origin": f"http://127.0.0.1:{port}", "host": f"127.0.0.1:{port}"}); r = c.getresponse(); r.read(); return r.status
a = post("/api/register", {"name": "sana", "password": "long enough here"})
with ThreadPoolExecutor(60) as e: r = list(e.map(lambda i: post("/api/login", {"name": "sana", "password": f"wrong wrong {i}"}), range(60)))
p.kill(); print("register", a, "| 60 wrong passwords at once:", {s: r.count(s) for s in set(r)}, "| limit is 10")
