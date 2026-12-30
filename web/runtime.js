// The page side of a SoftReed app. This file is JavaScript on purpose: WebAssembly cannot
// touch a page by itself. It contains no app logic. It draws the screen that the SoftReed
// program describes and reports clicks and typing back.
"use strict";

// ---- worker: runs the program away from the page, so an endless loop cannot freeze it ----
function reedWorker() {
  let api;
  const enc = new TextEncoder(), dec = new TextDecoder();
  function call(name, parts, ...args) {
    const chunks = [];
    let size = 0;
    for (const p of parts) {
      const text = enc.encode(p), head = enc.encode(text.length + ":");
      chunks.push(head, text);
      size += head.length + text.length;
    }
    let at = api.input(size) >>> 0;
    const memory = new Uint8Array(api.memory.buffer);
    for (const c of chunks) { memory.set(c, at); at += c.length; }
    const read = (n) => dec.decode(new Uint8Array(api.memory.buffer, api.output() >>> 0, n >>> 0));
    try {
      return JSON.parse(read(api[name](...args)));
    } catch (e) {
      // The program ran out of memory, or SoftReed itself has a bug.
      let note = "";
      try { note = JSON.parse(read(api.output_len())).problem || ""; } catch (_) { /* nothing readable */ }
      return { problem: note || "the program needed too much memory and was stopped\n", dead: true };
    }
  }
  onmessage = async (e) => {
    const m = e.data;
    if (m.wasm) api = (await WebAssembly.instantiate(m.wasm, {})).instance.exports;
    const clock = Date.now();
    let reply;
    if (m.kind === "start") {
      const modules = Object.entries(m.modules || {}).flat(), saved = Object.entries(m.storage || {}).flat();
      reply = call("start", [m.name, m.text, m.stdin || "", m.path || "/", m.seed || "1", String(modules.length / 2), ...modules, ...saved], clock);
    } else if (m.kind === "event") {
      reply = call("event", ["event", String(m.handler), m.value], clock);
    } else if (m.kind === "path") {
      reply = call("event", ["path", m.path], clock);
    } else if (m.kind === "part") {
      reply = call("event", ["part", String(m.id), m.text], clock);
    } else if (m.kind === "done") {
      reply = call("event", ["done", String(m.id), String(m.status), m.text], clock);
    } else {
      reply = call("format", [m.text]);
    }
    reply.kind = m.kind;
    reply.seq = m.seq;
    postMessage(reply);
  };
}

// ---- drawing ----
// Only these can appear, whatever a program says. Nothing is ever parsed as HTML.
const REED_TAGS = new Set("a button canvas div footer form h1 h2 header img input label li main nav option p polyline progress section select span strong svg table tbody td textarea th thead tr ul".split(" "));
const REED_ATTRS = new Set("accept alt arrows aria-current aria-label checked class cursor href inputmode max page-title points preserveAspectRatio role src type value viewBox".split(" "));

const REED_SVG = new Set(["svg", "polyline"]);

function reedCreate(node, send) {
  if (typeof node === "string") return document.createTextNode(node);
  if (!REED_TAGS.has(node.t)) return document.createTextNode("");
  const el = REED_SVG.has(node.t) ? document.createElementNS("http://www.w3.org/2000/svg", node.t) : document.createElement(node.t);
  el.reed = { a: {}, on: {}, c: [] };
  reedUpdate(el, node, send, true);
  return el;
}

function reedUpdate(el, node, send, fresh) {
  const old = el.reed;
  // Children first: a <select> can only take a value that it has an option for.
  const n = node.c.length;
  for (let i = 0; i < n; i++) {
    const was = old.c[i], now = node.c[i], dom = el.childNodes[i];
    if (was === undefined) el.appendChild(reedCreate(now, send));
    else if (typeof was === "string" && typeof now === "string") { if (was !== now) dom.data = now; }
    else if (typeof was === "object" && typeof now === "object" && was.t === now.t && was.a.type === now.a.type) reedUpdate(dom, now, send, fresh);
    else el.replaceChild(reedCreate(now, send), dom);
  }
  while (el.childNodes.length > n) el.removeChild(el.lastChild);
  for (const k of new Set([...Object.keys(old.a), ...Object.keys(node.a)])) {
    if (!REED_ATTRS.has(k)) continue;
    const v = node.a[k];
    // A page cannot choose files for people.
    if (k === "value" && el.type === "file") continue;
    if (k === "value" && "value" in el && el.tagName !== "OPTION" && el.tagName !== "PROGRESS") {
      // While somebody types, an answer to an older key press must not undo newer ones.
      if (el.value !== (v || "") && (fresh || document.activeElement !== el || !send.behind())) el.value = v || "";
    } else if (k === "cursor") {
      if (fresh) queueMicrotask(() => { const f = el.matches("input,textarea,select,button") ? el : el.querySelector("input,textarea,select,button"); if (f) f.focus(); });
    } else if (k === "arrows") el.onkeydown = v === undefined ? null : (e) => reedArrows(el, e, send);
    else if (k === "checked") el.checked = v === "true";
    else if (k === "href") {
      if (/^(https?:|mailto:)/i.test(v || "")) {
        el.setAttribute("href", v);
        el.setAttribute("target", "_blank");
        el.setAttribute("rel", "noopener noreferrer");
      } else if (/^#\//.test(v || "")) {
        // Another address of this app.
        el.setAttribute("href", v);
        el.removeAttribute("target");
      } else if (/^(?!\/\/)[^:\\\s]+$/.test(v || "")) {
        // Another page of this site. No `:`, so it can only be a place, never a program.
        el.setAttribute("href", v);
        el.removeAttribute("target");
      } else el.removeAttribute("href");
    } else if (k === "src") {
      // Only pictures that were built into the page.
      const data = send.asset(v || "");
      if (data) el.setAttribute("src", data); else { el.removeAttribute("src"); console.warn("there is no picture " + v + " in the folder assets"); }
    } else if (k === "page-title") send.title(v || "");
    else if (old.a[k] !== v) { if (v === undefined) el.removeAttribute(k); else el.setAttribute(k, v); }
  }
  if (node.t === "canvas" && ["draw", "width", "height"].some((k) => fresh || old.a[k] !== node.a[k])) reedDraw(el, node.a);
  el.reed = node;
  if (node.on.click !== undefined) el.onclick = () => send(el, "click", ""); else el.onclick = null;
  if (node.on.input !== undefined) el.oninput = () => send(el, "input", el.value); else el.oninput = null;
  if (node.on.toggle !== undefined) el.onchange = () => send(el, "toggle", String(el.checked));
  else if (node.on.file !== undefined) el.onchange = () => reedFile(el, send);
  else el.onchange = null;
  send.keys(el, node.on.key !== undefined);
  if (node.t === "canvas") reedPoints(el, node.on.point !== undefined ? send : null);
  if (node.t === "form") el.onsubmit = (e) => { e.preventDefault(); if (el.reed.on.submit !== undefined) send(el, "submit", ""); };
}

// `.with_arrows()`: up and down go through the field and the links; Enter in the field opens the
// first link. This happens here, because it must not wait for the program.
function reedArrows(el, e, send) {
  if (e.isComposing || e.ctrlKey || e.metaKey || e.altKey) return;
  const at = document.activeElement, field = el.querySelector("input,textarea"), links = [...el.querySelectorAll("a[href]")];
  if (at && at !== field && !links.includes(at)) return;
  const i = links.indexOf(at);
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    const to = e.key === "ArrowDown" ? links[i + 1] : i > 0 ? links[i - 1] : field;
    if (to) { to.focus(); to.scrollIntoView({ block: "nearest" }); }
  } else if (e.key === "Enter" && at === field && at !== null) {
    e.preventDefault();
    // The answer to the last letter may still be on its way.
    send.settled(() => { const first = el.querySelector("a[href]"); if (first) first.click(); });
  } else if (i >= 0 && field && e.key.length === 1 && e.key !== " ") field.focus(); // the letter goes there
}

// `web.canvas`: one shape for each line, a letter, whole numbers, and the rest is the color.
const REED_SHAPES = { r: 4, l: 5, c: 3 };
function reedDraw(el, a) {
  const size = (v) => Math.min(4096, Math.max(1, Number(v) || 1)), w = size(a.width), h = size(a.height);
  // Sharp on screens with more pixels, within what browsers can hold.
  const scale = Math.min(window.devicePixelRatio || 1, 2, 8192 / Math.max(w, h));
  el.width = Math.round(w * scale); el.height = Math.round(h * scale);
  el.style.width = w + "px"; el.style.aspectRatio = w + " / " + h;
  const g = el.getContext("2d");
  if (!g) return;
  g.setTransform(el.width / w, 0, 0, el.height / h, 0, 0);
  g.lineCap = "round";
  for (const line of (a.draw || "").split("\n")) {
    const parts = line.split(" "), kind = parts[0], count = Object.hasOwn(REED_SHAPES, kind) ? REED_SHAPES[kind] : 0;
    if (!count) continue;
    const n = parts.slice(1, count + 1).map(Number);
    // A color that the browser does not know leaves black.
    g.fillStyle = g.strokeStyle = "#000";
    g.fillStyle = g.strokeStyle = parts.slice(count + 1).join(" ");
    if (kind === "r") g.fillRect(...n);
    else if (kind === "c") { if (n[2] > 0) { g.beginPath(); g.arc(n[0], n[1], n[2], 0, 2 * Math.PI); g.fill(); } }
    else if (n[4] > 0) { g.lineWidth = n[4]; g.beginPath(); g.moveTo(n[0], n[1]); g.lineTo(n[2], n[3]); g.stroke(); }
  }
}

// Places on a drawing, counted in its own pixels whatever its size on the screen.
function reedPoints(el, send) {
  const at = (e, first) => {
    const box = el.getBoundingClientRect(), a = el.reed.a;
    const place = (v, size) => Math.max(0, Math.min(Number(size) - 1, Math.floor(v * size)));
    send(el, "point", [place((e.clientX - box.left) / box.width, a.width), place((e.clientY - box.top) / box.height, a.height), first ? 1 : 0].join(" "));
  };
  el.style.touchAction = send ? "none" : "";
  el.onpointerdown = send && ((e) => { if (e.button === 0) { el.setPointerCapture(e.pointerId); at(e, true); } });
  // When the program is slower than the hand, places in between are left out.
  el.onpointermove = send && ((e) => { if (el.hasPointerCapture(e.pointerId) && !send.behind()) at(e, false); });
}

async function reedFile(el, send) {
  const f = el.files[0];
  if (!f) return;
  const name = f.name.replace(/\n/g, " ");
  let answer;
  if (f.size > 20 << 20) answer = "0" + name + "\nthis file is larger than 20 MB";
  else {
    try { answer = "1" + name + "\n" + new TextDecoder("utf-8", { fatal: true }).decode(await f.arrayBuffer()); }
    catch (e) { answer = "0" + name + "\n" + (e instanceof TypeError ? "this file is not text (UTF-8)" : "this file cannot be read"); }
  }
  el.value = ""; // so that the same file can be chosen again
  if (el.isConnected) send(el, "file", answer);
}

function reedSave(name, text) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain;charset=utf-8" })), a = document.createElement("a");
  a.href = url;
  // Only a name, never a path or a hidden file.
  a.download = name.replace(/[\\/:*?"<>|\x00-\x1f]/g, "-").replace(/^\.+/, "") || "file.txt";
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

// Only while the browser still remembers a click or key: a page must not fill the clipboard by itself.
async function reedCopy(text) {
  if (navigator.userActivation && !navigator.userActivation.isActive) return false;
  try { await navigator.clipboard.writeText(text); return true; }
  catch (_) { /* no such right here, for example inside a frame: the old way */ }
  const was = document.activeElement, area = document.createElement("textarea");
  area.value = text; area.style.position = "fixed"; area.style.opacity = "0";
  document.body.append(area); area.select();
  let done = false;
  try { done = document.execCommand("copy"); } catch (_) { /* refused */ }
  area.remove(); if (was) was.focus({ preventScroll: true });
  return done;
}

// ---- one running program ----
// opts: wasm (bytes), name, text, modules, stdin, place (element), keep (storage prefix),
//       assets {path: data address}, net (allowed hosts), routes (use the address of the page),
//       onOutput(text), onProblem(text, fromWarning), onDone(isApp), onTitle(text), onSlow(isSlow)
class Reed {
  constructor(opts) {
    this.o = opts;
    this.queue = [];
    this.busy = false;
    this.sent = 0;
    this.answered = 0;
    this.root = null;
    const code = new Blob(["(" + reedWorker + ")()"], { type: "text/javascript" });
    const url = URL.createObjectURL(code);
    this.worker = new Worker(url);
    URL.revokeObjectURL(url);
    this.worker.onmessage = (e) => this.answer(e.data);
    this.worker.onerror = (e) => { this.stop(); this.o.onProblem("cannot start SoftReed in this browser: " + e.message + "\n"); };
    const send = (el, event, value) => this.post({ kind: "event", el, event, value });
    send.behind = () => this.answered < this.sent;
    send.settled = (f) => { if (send.behind()) this.then = f; else f(); };
    send.title = (t) => this.o.onTitle && this.o.onTitle(t);
    send.asset = (p) => Object.hasOwn(this.o.assets || {}, p) ? this.o.assets[p] : "";
    this.send = send;
    this.timers = new Set();
    this.leave = new AbortController();
    this.keys();
    if (opts.routes) addEventListener("hashchange", () => { this.moved = true; this.post({ kind: "path", path: reedPath() }); }, { signal: this.leave.signal });
    this.post({ kind: "start", wasm: opts.wasm, name: opts.name, text: opts.text, modules: opts.modules, stdin: opts.stdin, path: opts.routes ? reedPath() : "/", seed: reedSeed(), storage: this.saved() });
  }
  keys() {
    const parts = new Set(), down = new Map(), on = { signal: this.leave.signal };
    this.send.keys = (el, wants) => { if (wants) parts.add(el); else parts.delete(el); };
    const tell = (text) => { for (const el of parts) if (el.isConnected) this.send(el, "key", text); else parts.delete(el); };
    const typing = (el) => el instanceof HTMLElement && (el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName));
    const release = (code) => { const name = down.get(code); if (down.delete(code)) tell("0" + name); };
    addEventListener("keydown", (e) => {
      // Shortcuts belong to the browser.
      if (!parts.size || e.ctrlKey || e.metaKey || e.altKey || e.isComposing || typing(e.target)) return;
      if ((e.key === " " || e.key === "Enter") && e.target instanceof HTMLElement && ["BUTTON", "A"].includes(e.target.tagName)) return;
      if (e.key === " " || e.key.startsWith("Arrow")) e.preventDefault(); // or the page scrolls
      if (e.repeat || down.has(e.code)) return;
      down.set(e.code, e.key);
      tell("1" + e.key);
    }, on);
    addEventListener("keyup", (e) => release(e.code), on);
    // Keys let go in another window are never heard of.
    addEventListener("blur", () => { for (const code of [...down.keys()]) release(code); }, on);
  }
  // One message at a time. A waiting message remembers its element and event, not the number
  // of the handler, because the numbers change with every new screen.
  post(m) {
    if (!this.worker) return;
    m.seq = ++this.sent;
    // Of several waiting changes to one field only the last matters.
    const last = this.queue[this.queue.length - 1];
    if (m.event === "input" && last && last.el === m.el && last.event === "input") this.queue.pop();
    this.queue.push(m);
    this.next();
  }
  next() {
    if (this.busy || !this.worker) return;
    const m = this.queue.shift();
    if (!m) return;
    const { el, event, ...message } = m;
    if (el) {
      message.handler = el.isConnected ? el.reed.on[event] : undefined;
      if (message.handler === undefined) { this.answered = m.seq; return this.next(); } // the element is gone
    }
    this.busy = true;
    this.timer = setTimeout(() => this.o.onSlow && this.o.onSlow(true), 3000);
    this.worker.postMessage(message);
  }
  answer(r) {
    clearTimeout(this.timer);
    if (this.o.onSlow) this.o.onSlow(false);
    this.busy = false;
    this.answered = r.seq;
    for (const [k, v] of Object.entries(r.save || {})) this.keep(k, v);
    if (r.out) this.o.onOutput(r.out);
    if (r.warnings) this.o.onProblem(r.warnings, true);
    if (r.tree) {
      if (!this.root) {
        // Somebody may have begun to type into the field that stood here before.
        const was = this.o.carry ? this.o.place.querySelector("input") : null, text = was ? was.value : "", here = !!was && document.activeElement === was;
        this.root = reedCreate(r.tree, this.send); this.o.place.replaceChildren(this.root);
        const field = this.o.carry && this.o.place.querySelector("input");
        if (field && here) field.focus();
        if (field && text) { field.value = text; field.dispatchEvent(new Event("input", { bubbles: true })); }
      }
      else if (this.root.nodeType === 1 && typeof r.tree === "object" && this.root.reed.t === r.tree.t) reedUpdate(this.root, r.tree, this.send, false);
      else { const now = reedCreate(r.tree, this.send); this.root.replaceWith(now); this.root = now; }
    }
    if (r.tree && this.moved) { this.moved = false; scrollTo(0, 0); }
    for (const j of r.jobs || []) this.work(j);
    if (r.problem) { this.stop(); this.o.onProblem(r.problem, false); if (this.o.onDone) this.o.onDone(false); return; }
    if (r.kind === "start" && this.o.onDone) this.o.onDone(!!r.tree);
    if (r.kind === "start" && !r.tree) return this.stop();
    this.next();
    if (this.then && this.answered === this.sent) { const f = this.then; this.then = null; f(); }
  }
  // What a step asks for: requests, timers, addresses.
  work(j) {
    const done = (status, text) => this.post({ kind: "done", id: j.id, status, text });
    if (j.do === "wait") {
      const t = setTimeout(() => { this.timers.delete(t); done(1, ""); }, j.ms);
      this.timers.add(t);
    } else if (j.do === "go") {
      if (this.o.routes) location.hash = j.path;
    } else if (j.do === "back") history.back();
    else if (j.do === "copy") reedCopy(j.text).then((ok) => done(ok ? 1 : 0, ""));
    else if (j.do === "ask") done(1, (new URLSearchParams(location.search).get(j.name) || "").slice(0, 2000));
    else if (j.do === "save") reedSave(j.name, j.text);
    else if (j.do === "fetch") reedFetch(j, this.o.net || [], this.leave.signal).then((a) => done(a.status, a.text));
    else if (j.do === "stream") {
      // Pieces that come faster than the program can draw are joined.
      let text = "", timer = 0;
      const flush = () => { clearTimeout(timer); timer = 0; if (text) this.post({ kind: "part", id: j.id, text }); text = ""; };
      const part = (t) => { text += t; if (!timer) timer = setTimeout(flush, 40); };
      const how = { url: j.url, method: "POST", headers: { "content-type": "application/json" }, body: j.body };
      reedFetch(how, this.o.net || [], this.leave.signal, part).then((a) => { flush(); done(a.status, a.text); });
    }
  }
  stop() {
    clearTimeout(this.timer);
    this.leave.abort();
    this.timers.forEach(clearTimeout);
    if (this.worker) this.worker.terminate();
    this.worker = null;
    this.queue = [];
  }
  saved() {
    const out = {};
    try {
      for (let i = 0; i < localStorage.length; i++) {
        const k = localStorage.key(i);
        if (k.startsWith(this.o.keep)) out[k.slice(this.o.keep.length)] = localStorage.getItem(k);
      }
    } catch (_) { /* storage is switched off: the app starts empty */ }
    return out;
  }
  keep(k, v) {
    try { localStorage.setItem(this.o.keep + k, v); }
    catch (_) { this.o.onProblem("the browser refused to save this (storage is full or switched off)\n", true); }
  }
}

function reedBytes(base64) {
  const s = atob(base64), out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}
const reedText = (base64) => new TextDecoder().decode(reedBytes(base64));

// The address behind `#`. A static file has no server that could answer real paths.
function reedPath() {
  const p = location.hash.slice(1) || "/";
  try { return decodeURIComponent(p); } catch (_) { return p; } // a lone % is just a %
}
function reedSeed() {
  return String(crypto.getRandomValues(new BigUint64Array(1))[0] | 1n);
}

// With `part` a good answer is handed over piece by piece.
async function reedFetch(j, net, signal, part) {
  const no = (text) => ({ status: 0, text });
  let url;
  try { url = new URL(j.url, location.href); } catch (_) { return no(`"${j.url}" is not a web address`); }
  if (url.protocol !== "https:" && url.protocol !== "http:") return no("a page opened as a file has no server of its own; use a full address");
  const own = url.origin === location.origin;
  // The browser enforces the same list; this check gives the better message.
  if (!net.some((n) => n === "*" || n === "self" && own || n === url.hostname || n === url.host)) {
    return no(`this app is not allowed to connect to "${url.hostname}"; build it with --allow-net=${own ? "self" : url.hostname}`);
  }
  try {
    const limit = AbortSignal.any([signal, AbortSignal.timeout(part ? 600000 : 30000)]);
    const body = j.method === "GET" || j.method === "HEAD" ? undefined : j.body;
    const a = await fetch(url, { method: j.method, headers: j.headers, body, signal: limit });
    if (part && a.ok && a.body) {
      const decode = new TextDecoder(), from = a.body.getReader();
      for (;;) {
        const { done, value } = await from.read();
        const t = decode.decode(value, { stream: !done });
        if (t) part(t);
        if (done) return { status: a.status, text: "" };
      }
    }
    return { status: a.status, text: await a.text() };
  } catch (e) {
    return no(e.name === "TimeoutError" ? `${url.hostname} did not answer in time` : `cannot reach ${url.hostname}, or it does not allow this page to ask`);
  }
}

function reedStyle(css) {
  if (!css) return;
  const s = document.createElement("style");
  s.textContent = css;
  document.head.append(s);
}

// `assets/icon.svg` or `assets/icon.png` becomes the icon of the browser tab.
function reedIcon(assets) {
  const data = assets && (assets["assets/icon.svg"] || assets["assets/icon.png"]);
  if (!data) return;
  const l = document.createElement("link");
  l.rel = "icon";
  l.href = data;
  document.head.append(l);
}

// A message of the compiler: the kind and the sentence stand out, the frame around the code
// steps back. `place` may turn `main.reed:3:5` into a link.
function reedProblem(text, place) {
  const out = document.createDocumentFragment();
  const add = (t, kind) => {
    if (!kind) { out.append(t); return; }
    const el = document.createElement(kind === "b" ? "b" : "span");
    if (kind !== "b") el.className = kind;
    el.append(t);
    out.append(el);
  };
  // A message without the usual frame, for example about memory, is one sentence.
  const framed = /^(error|panic|warning):/m.test(text);
  text.split("\n").forEach((line, i) => {
    if (i) out.append("\n");
    let m;
    if (!framed) { if (line) add(line, "bad"); return; }
    if ((m = /^(error|panic|warning)(:.*)$/.exec(line))) { add(m[1], m[1] === "warning" ? "mild" : "bad"); add(m[2], "b"); }
    else if ((m = /^(\s*(?:-->|at) )(\S+:\d+:\d+)(.*)$/.exec(line))) { add(m[1], "dim"); if (place) out.append(place(m[2])); else add(m[2]); add(m[3], "dim"); }
    else if ((m = /^(\s*\d* \|)( *\^+)$/.exec(line))) { add(m[1], "dim"); add(m[2], "bad"); }
    else if ((m = /^(\s*\d* \|)(.*)$/.exec(line))) { add(m[1], "dim"); add(m[2]); }
    else if ((m = /^(\s*= help:)(.*)$/.exec(line))) { add(m[1], "dim"); add(m[2]); }
    else add(line);
  });
  return out;
}
