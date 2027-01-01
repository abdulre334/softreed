import subprocess,tempfile,sys
code='''import std.sqlite
import std.time
let d = sqlite.open("a.db")?
d.script("CREATE TABLE t (a)")?
let b = time.now_ms()
for i in 0..2000 { _ = d.execute("INSERT INTO t VALUES (?)", [sqlite.int(i)])? }
print((time.now_ms() - b).to_float() / 2000.0)
'''
for n,r in (("0.1.0 before","/tmp/old010/reed"),("now","/tmp/bin9/reed")):
    x=[]
    for _ in range(5):
        d=tempfile.mkdtemp(dir="/home/claude"); open(d+"/t.reed","w").write(code); x.append(float(subprocess.run([r,"run","--allow-read=.","--allow-write=.","t.reed"],cwd=d,capture_output=True,text=True).stdout)); subprocess.run(["rm","-r",d])
    print(n,"ms per commit, middle of 5:",sorted(x)[2],x)
