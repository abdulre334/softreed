import subprocess,re,socket,threading,sys,tempfile
reed=sys.argv[1]
for body in ('server.text("{crypto.hash_password("abc abc").is_ok()}")','server.text("x")'):
  for n,seq in ((1,1),(40,0),(40,1)):
    s=tempfile.mkdtemp(); open(s+'/t.reed','w').write('import std.server\nimport std.crypto\nserver.serve(0, [server.get("/", fn(_) { '+body+' })])?\n')
    p=subprocess.Popen([reed,'run','--allow-serve','t.reed'],cwd=s,stderr=subprocess.PIPE,text=True); l=''
    while 'listening' not in l: l=p.stderr.readline()
    port=int(re.search(r":(\d+) ",l)[1])
    def ask(): k=socket.create_connection(('127.0.0.1',port),30); k.sendall(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"); k.recv(999); k.close()
    if seq: [ask() for _ in range(n)]
    else:
        ts=[threading.Thread(target=ask) for _ in range(n)]; [t.start() for t in ts]; [t.join() for t in ts]
    print(body[:20],n,'seq' if seq else 'par',int(re.search(r"VmHWM:\s+(\d+)",open(f'/proc/{p.pid}/status').read())[1])//1024,'MB'); p.kill()
