"""Random programs, once in SoftReed and once in Python; both must print the same, or both must stop.

    python3 tests/attack/compare.py target/release/reed 0 2000        numbers of the programs
"""
import random,subprocess,sys,os,copy,io,contextlib,tempfile
work=tempfile.mkdtemp()
from concurrent.futures import ThreadPoolExecutor
class Panic(Exception): pass
I=2**63
def chk(v):
    if not -I<=v<I: raise Panic()
    return v
def div(a,b):
    if b==0: raise Panic()
    q=abs(a)//abs(b); return chk(q if (a<0)==(b<0) else -q)
def rem(a,b):
    if b==0: raise Panic()
    r=abs(a)%abs(b); return -r if a<0 else r
def idx(l,i):
    if not 0<=i<len(l): raise Panic()
    return l[i]
def st(v):
    if v is True: return 'true'
    if v is False: return 'false'
    return str(v)
class G:
    def __init__(s,seed): s.r=random.Random(seed); s.n=0; s.fns=[]
    def name(s,p): s.n+=1; return f'{p}{s.n}'
    def pick(s,env,t,mut=False):
        c=[n for n,(ty,m) in env.items() if ty==t and (m or not mut)]
        return s.r.choice(c) if c else None
    def e(s,env,t,d):
        r=s.r; v=s.pick(env,t)
        if d<=0 or r.random()<.2:
            if v and r.random()<.75: return v,(f'copy.deepcopy({v})' if t in('L','P','M') else v)
            return s.lit(t)
        d-=1
        if t=='Int':
            k=r.randrange(12)
            a,pa=s.e(env,'Int',d)
            if k<4:
                b,pb=s.e(env,'Int',d); o=r.choice('+-*'); return f'({a} {o} {b})',f'chk({pa} {o} {pb})'
            b,pb=s.e(env,'Int',d)
            if k==4: return f'({a} / {b})',f'div({pa},{pb})'
            if k==5: return f'({a} % {b})',f'rem({pa},{pb})'
            if k==6:
                c,pc=s.e(env,'Bool',d); return f'(if {c} {{ {a} }} else {{ {b} }})',f'({pa} if {pc} else {pb})'
            if k==7: l,pl=s.e(env,'L',d); return f'{l}.len()',f'len({pl})'
            if k==8: l,pl=s.e(env,'L',d); return f'({l}.get({a}) ?? {b})',f'(lambda l,i,o:(l[i] if 0<=i<len(l) else o()))({pl},{pa},lambda:{pb})'
            if k==9: l,pl=s.e(env,'L',d); return f'{l}[({a} % 3)]',f'idx({pl},rem({pa},3))'
            if k==10: p,pp=s.e(env,'P',d); return f'{p}.a',f'{pp}["a"]'
            if k==11:
                l,pl=s.e(env,'L',d); x=s.name('x'); y=s.name('y'); E={**env,x:('Int',False),y:('Int',False)}
                b,pb=s.e(E,'Int',min(d,1)); return f'{l}.fold({a}, fn({x}, {y}) {{ {b} }})',f'fold({pl},{pa},lambda {x},{y}:{pb})'
        if t=='Bool':
            k=r.randrange(5)
            if k<2:
                a,pa=s.e(env,'Int',d); b,pb=s.e(env,'Int',d); o=r.choice(['<','<=','==','!=','>','>=']); return f'({a} {o} {b})',f'({pa} {o} {pb})'
            a,pa=s.e(env,'Bool',d)
            if k==2: return f'(not {a})',f'(not {pa})'
            if k==3: b,pb=s.e(env,'Bool',d); o=r.choice(['and','or']); return f'({a} {o} {b})',f'({pa} {o} {pb})'
            q=r.choice(['L','P','M']); a,pa=s.e(env,q,d); b,pb=s.e(env,q,d); return f'({a} == {b})',f'({pa} == {pb})'
        if t=='Str':
            a,pa=s.e(env,'Str',d); q=r.choice(['Int','Bool','Str']); b,pb=s.e(env,q,d)
            k=r.randrange(4)
            if k<2 and '"' not in b: return f'"<{{{b}}}>"',f'("<"+st({pb})+">")'
            if k==2: return f'{a}.upper()',f'{pa}.upper()'
            c,pc=s.e(env,'Str',d); return f'({a} + {c})',f'({pa} + {pc})'
        if t=='L':
            k=r.randrange(5); a,pa=s.e(env,'L',d)
            if k==0: x=s.name('x'); E={**env,x:('Int',False)}; b,pb=s.e(E,'Int',min(d,1)); return f'{a}.map(fn({x}) {{ {b} }})',f'[({pb}) for {x} in {pa}]'
            if k==1: x=s.name('x'); E={**env,x:('Int',False)}; b,pb=s.e(E,'Bool',min(d,1)); return f'{a}.filter(fn({x}) {{ {b} }})',f'[{x} for {x} in {pa} if {pb}]'
            if k==2: return f'{a}.sorted()',f'sorted({pa})'
            if k==3: p,pp=s.e(env,'P',d); return f'{p}.l',f'{pp}["l"]'
            b,pb=s.e(env,'Int',d); c,pc=s.e(env,'Int',d); return f'[{b}, {c}]',f'[{pb}, {pc}]'
        if t=='P':
            a,pa=s.e(env,'Int',d); b,pb=s.e(env,'L',d); return f'P {{ a: {a}, l: {b} }}',f'dict(a={pa},l={pb})'
        return s.lit(t)
    def lit(s,t):
        r=s.r
        if t=='Int': v=r.choice([0,1,2,3,5,7,10,-1,-4,100,9223372036854775807]); return (f'({v})' if v<0 else str(v)),str(v)
        if t=='Bool': v=r.random()<.5; return str(v).lower(),str(v)
        if t=='Str': v=r.choice(['a','','bc','é']); return f'"{v}"',repr(v)
        if t=='L': v=[r.randrange(-3,9) for _ in range(r.randrange(1,5))]; return f'{v}',f'{v}'
        if t=='P': v=[r.randrange(9),r.randrange(9)]; return f'P {{ a: 1, l: {v} }}',f'dict(a=1,l={v})'
        if t=='M': a,b=r.randrange(9),r.randrange(9); return f'[{a}: {b}, {a+10}: 1]',f'{{{a}: {b}, {a+10}: 1}}'
    def body(s,env,ind,d,loop,ret):
        env=dict(env); A=[];B=[]; p='    '*ind
        for _ in range(s.r.randrange(2,5)):
            k=s.r.randrange(15)
            if k<4:
                t=s.r.choice(['Int','Bool','Str','L','P','M']); e,q=s.e(env,t,2); n=s.name('v'); m=s.r.random()<.75
                A.append(f'{p}{"var" if m else "let"} {n}{": Map[Int, Int]" if t=="M" else ""} = {e}'); B.append(f'{p}{n} = {q}'); env[n]=(t,m)
            elif k<6:
                t=s.r.choice(['Int','Str','L','P']); n=s.pick(env,t,True)
                if n: e,q=s.e(env,t,2); A.append(f'{p}{n} = {e}'); B.append(f'{p}{n} = {q}')
            elif k==6:
                n=s.pick(env,'L',True)
                if n: e,q=s.e(env,'Int',1); A.append(f'{p}{n}.push({e})'); B.append(f'{p}{n}.append({q})')
            elif k==7:
                n=s.pick(env,'P',True)
                if n:
                    e,q=s.e(env,'Int',1)
                    if s.r.random()<.5: A.append(f'{p}{n}.l.push({e})'); B.append(f'{p}{n}["l"].append({q})')
                    else: A.append(f'{p}{n}.a += {e}'); B.append(f'{p}{n}["a"] = chk({n}["a"] + {q})')
            elif k==8:
                n=s.pick(env,'M',True)
                if n: e,q=s.e(env,'Int',1); c,u=s.e(env,'Int',1); A.append(f'{p}{n}[{e}] = {c}'); B.append(f'{p}{n}[{q}] = {u}')
            elif k==9 and d>0:
                e,q=s.e(env,'Bool',2); a,b=s.body(env,ind+1,d-1,loop,ret); c,u=s.body(env,ind+1,d-1,loop,ret)
                A+= [f'{p}if {e} {{']+a+[f'{p}}} else {{']+c+[f'{p}}}']; B+=[f'{p}if {q}:']+b+[f'{p}else:']+u
            elif k==10 and d>0:
                i=s.name('i'); m=s.r.randrange(1,5); a,b=s.body({**env,i:('Int',False)},ind+1,d-1,True,ret)
                A+=[f'{p}for {i} in 0..{m} {{']+a+[f'{p}}}']; B+=[f'{p}for {i} in range(0,{m}):']+b
            elif k==11 and d>0:
                i=s.name('i'); e,q=s.e(env,'L',1); a,b=s.body({**env,i:('Int',False)},ind+1,d-1,True,ret)
                A+=[f'{p}for {i} in {e} {{']+a+[f'{p}}}']; B+=[f'{p}for {i} in list({q}):']+b
            elif k==12 and loop:
                w=s.r.choice(['break','continue']); e,q=s.e(env,'Bool',1); A.append(f'{p}if {e} {{ {w} }}'); B.append(f'{p}if {q}: {w}')
            elif k==13 and ret:
                e,q=s.e(env,'Bool',1); f,u=s.e(env,'Int',1); A.append(f'{p}if {e} {{ return {f} }}'); B.append(f'{p}if {q}: return {u}')
            else:
                t=s.r.choice(['Int','Str','Bool']); e,q=s.e(env,t,2); n=s.pick(env,'L'); 
                A.append(f'{p}print({e})'); B.append(f'{p}print(st({q}))')
                if n: A.append(f'{p}print({n})'); B.append(f'{p}print({n})')
        if not A: A,B=[f'{p}print(0)'],[f'{p}print(0)']
        return A,B
    def program(s):
        A=['struct P {','    a: Int','    l: List[Int]','}'];B=[]
        for _ in range(2):
            n=s.name('f'); x,y=s.name('q'),s.name('q'); env={x:('Int',False),y:('L',False)}
            a,b=s.body(env,1,2,False,True); e,q=s.e(env,'Int',2)
            A+=[f'fn {n}({x}: Int, {y}: List[Int]) -> Int {{']+a+[f'    {e}','}']; B+=[f'def {n}({x},{y}):']+b+[f'    return {q}']; s.fns.append(n)
        env={}
        a,b=s.body(env,0,3,False,False); A+=a;B+=b
        for n in s.fns:
            e,q=s.e({},'Int',1); l,u=s.e({},'L',1); A.append(f'print({n}({e}, {l}))'); B.append(f'print(st({n}({q},{u})))')
        return '\n'.join(A)+'\n','\n'.join(B)+'\n'
def fold(l,a,f):
    for x in l: a=f(a,x)
    return a
reed=os.path.abspath(sys.argv[1]); lo,hi=int(sys.argv[2]),int(sys.argv[3])
def one(seed):
    a,b=G(seed).program(); f=f'{work}/p{seed}.reed'; open(f,'w').write(a)
    r=subprocess.run([reed,'run',f],capture_output=True,text=True,timeout=60)
    return seed,a,b,r
bad=0; kinds={'ok':0,'panic':0,'nocompile':0}; seen={}
with ThreadPoolExecutor(8) as ex:
    for seed,a,b,r in ex.map(one,range(lo,hi)):
        if 'larger than 1 GB' in r.stderr: kinds['too large']=kinds.get('too large',0)+1; continue  # SoftReed stops here; Python would take all memory
        out=io.StringIO(); p=False
        try:
            with contextlib.redirect_stdout(out): exec(b,{'chk':chk,'div':div,'rem':rem,'idx':idx,'st':st,'fold':fold,'copy':copy})
        except Panic: p=True
        except RecursionError: continue
        if 'error:' in r.stderr and r.returncode==1:
            m=[l for l in r.stderr.splitlines() if l.startswith('error:')][0]; kinds['nocompile']+=1; k=m[:60]; seen.setdefault(k,[]).append(seed); os.remove(f'{work}/p{seed}.reed'); continue
        good=out.getvalue()==r.stdout and (r.returncode==101)==p
        kinds['panic' if p else 'ok']+=good
        if not good: bad+=1; print('DIFFERENT',seed,'python panic' if p else '', r.returncode, r.stderr[-200:]) if bad<8 else 0
        else: os.remove(f'{work}/p{seed}.reed')
print(kinds,'different',bad); print({k:(len(v),v[:2]) for k,v in seen.items()}, work); sys.exit(bool(bad or kinds['nocompile']))
