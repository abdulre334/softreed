import os,re,shutil,subprocess,json
src='/home/claude/softreed-pay'; M=[
("signature is not checked","shop.reed","if not stripe.is_signed(","if false and not stripe.is_signed("),
("old messages are accepted","stripe.reed","good and (now - (at.to_int() ?? 0)).abs() <= tolerance","good and now > 0"),
("amount is not compared","store.reed","s.amount != o.amount or ",""),
("order number is not compared","store.reed","s.reference != o.code or ",""),
("orders of others can be opened","store.reed","AND user = ?","AND ? > 0"),
("form proof is not checked","shop.reed",'if r.method == "POST" and not crypto.same(','if r.method == "NONE" and not crypto.same('),
("origin is not checked","shop.reed",'r.path == "/webhook/stripe" or from_us(s, r)','r.path == "/webhook/stripe" or r.path != ""'),
("administration for all","shop.reed","if u.admin { work(u) }","if u.id > 0 { work(u) }"),
("the login keeps a planted session","accounts.reed","let new = crypto.random_token()",'let new = if token(r, secure) != "" { token(r, secure) } else { crypto.random_token() }'),
("text is not escaped","html.reed",None,None),
("own order twice for one form","store.reed",'if let some(r) = db.first("SELECT * FROM orders WHERE user = ? AND once = ?"','if let some(r) = db.first("SELECT * FROM orders WHERE user = ? AND once = ? AND 1 = 0"'),
]
for n,(name,f,a,b) in enumerate(M):
    d=f'/tmp/mut/{n}'; shutil.rmtree(d,ignore_errors=True); shutil.copytree(src,d,ignore=shutil.ignore_patterns('.git','data')); p=f'{d}/src/{f}'; t=open(p).read()
    if a is None: m=re.search(r'replace\("<", "&lt;"\)|server\.escape\((\w+)\)',t); a=m[0]; b=m[1] if m[1] else 'replace("<", "<")'
    if t.count(a)<1: print('NOT APPLIED',name,flush=True); continue
    open(p,'w').write(t.replace(a,b))
    c=subprocess.run(['/tmp/bin9/reed','check'],cwd=d,capture_output=True,text=True)
    if c.returncode: print('DOES NOT COMPILE',name,c.stderr[:300],flush=True); continue
    try: r=subprocess.run(['python3','tests/attacks.py'],cwd=d,env=os.environ|{'PATH':'/tmp/bin9:'+os.environ['PATH'],'REED':'/tmp/bin9/reed'},capture_output=True,text=True,timeout=400); o=r.stdout; hit=[l.strip()[:150] for l in o.splitlines() if 'BROKEN' in l] or ([r.stderr.strip().splitlines()[-1][:150]] if r.returncode else [])
    except subprocess.TimeoutExpired: hit=['timeout']
    print(('noticed    ' if hit else 'NOT NOTICED'),name,'|',hit[:2],flush=True)
