import { createServer } from "node:http";
createServer((q, r) => {
  const m = /^\/items\/([^/]+)$/.exec(q.url);
  r.writeHead(m ? 200 : 404, { "content-type": "application/json" });
  r.end(JSON.stringify({ id: m?.[1], name: "Tea" }));
}).listen(8103, "127.0.0.1");
