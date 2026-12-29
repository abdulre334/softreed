"""Mutates real programs; check, fmt and lint must never crash, and fmt must be stable and keep the text.

    python3 tests/attack/mutate.py target/release/reed 0 2000
"""
import random,subprocess,glob,os,sys,re,tempfile
from concurrent.futures import ThreadPoolExecutor
reed=os.path.abspath(sys.argv[1]); root=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../..'); work=tempfile.mkdtemp(); src=[open(f,encoding='utf-8').read() for f in glob.glob(root+'/examples/**/*.reed',recursive=True)+glob.glob(root+'/lib/**/*.reed',recursive=True)+glob.glob(root+'/tests/reed/**/*.reed',recursive=True)]
src=[s for s in src if len(s)<20000]
tok=re.compile(r'\w+|"[^"\n]*"|\s+|.')
allt=[t for s in src for t in tok.findall(s) if t.strip()]
def one(i):
    r=random.Random(i); s=tok.findall(r.choice(src)); a=r.randrange(len(s)); s=s[a:a+r.randrange(20,800)]
    for _ in range(r.randrange(1,8)):
        k=r.randrange(5); p=r.randrange(len(s))
        if k==0: del s[p:p+r.randrange(1,6)]
        elif k==1: s[p]=r.choice(allt)
        elif k==2: s.insert(p,r.choice(allt))
        elif k==3: s[p:p]=s[p:p+20]*r.randrange(1,4)
        else: s.insert(p,r.choice(['{','}','(',')','[',']','"','\\','\n','é','/*','//','..','::','\t','\r','0x','1e999','_']))
        if not s: s=[' ']
    f=f'{work}/f{i}.reed'; t=''.join(s); open(f,'w',encoding='utf-8',newline='').write(t); bad=[]
    for c in ('check','lint','fmt'):
        try: p=subprocess.run([reed,c,f],capture_output=True,timeout=20)
        except subprocess.TimeoutExpired: bad.append(c+' HANGS'); continue
        if p.returncode not in(0,1) or b'panicked' in p.stderr or b'internal' in p.stderr.lower(): bad.append(f'{c} {p.returncode} {p.stderr[-150:]}')
    a=open(f,encoding='utf-8').read(); subprocess.run([reed,'fmt',f],capture_output=True)
    if open(f,encoding='utf-8').read()!=a: bad.append('fmt not stable')
    if a!=t and re.sub(r'[\s,]','',a)!=re.sub(r'[\s,]','',t): bad.append('fmt changed text')
    if bad: return i,bad
    os.remove(f)
lo,hi=map(int,sys.argv[2:4]); n=0
with ThreadPoolExecutor(8) as e:
    for x in e.map(one,range(lo,hi)):
        if x: n+=1; print(x) if n<12 else 0
print('bad',n,'of',hi-lo)
sys.exit(bool(n))
