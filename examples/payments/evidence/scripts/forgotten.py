import re,socket,subprocess,sys,tempfile,time
reed=sys.argv[1]; s=tempfile.mkdtemp(); open(s+'/t.reed','w').write('''import std.server
import std.sqlite
fn main() -> Result[()] {
    let d = sqlite.open("a.db")?
    d.script("CREATE TABLE t (n INTEGER)")?
    server.serve(0, [
        server.get("/forget", fn(_) { server.text("{d.script("BEGIN IMMEDIATE; INSERT INTO t VALUES (1)").is_ok()}") }),
        server.get("/add", fn(_) { server.text("{d.execute("INSERT INTO t VALUES (2)", []).is_ok()}") })
    ])
}
''')
p=subprocess.Popen([reed,'run','--allow-serve','--allow-read=.','--allow-write=.','t.reed'],cwd=s,stderr=subprocess.PIPE,text=True); l=''
while 'listening' not in l: l=p.stderr.readline()
port=int(re.search(r":(\d+) ",l)[1])
def ask(x):
    k=socket.create_connection(('127.0.0.1',port),60); k.sendall(f"GET {x} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n".encode()); d=b''
    while c:=k.recv(999): d+=c
    return d.decode().split()[-1]
a=ask('/forget'); t=time.time(); r=[ask('/add') for _ in range(8)]; dt=time.time()-t; p.kill(); p.wait()
print('one request forgot a transaction; 8 later writes answered',r,f'in {dt:.1f} s; in the file afterwards:',subprocess.run([sys.executable,'-c',"import sqlite3;print(sqlite3.connect('a.db').execute('select count(*) from t').fetchone()[0],'rows')"],cwd=s,capture_output=True,text=True).stdout.strip())
