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
      reply = call("start", [m.name, m.text, m.stdin || "", String(modules.length / 2), ...modules, ...saved], clock);
    } else if (m.kind === "event") {
      reply = call("event", [String(m.handler), m.value], clock);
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
const REED_TAGS = new Set("a button div form h1 h2 input label main nav option p progress section select span strong table tbody td textarea th thead tr".split(" "));
const REED_ATTRS = new Set("aria-current checked class href inputmode max role title type value".split(" "));

function reedCreate(node, send) {
  if (typeof node === "string") return document.createTextNode(node);
  if (!REED_TAGS.has(node.t)) return document.createTextNode("");
  const el = document.createElement(node.t);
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
    if (k === "value" && "value" in el && el.tagName !== "OPTION" && el.tagName !== "PROGRESS") {
      // While somebody types, an answer to an older key press must not undo newer ones.
      if (el.value !== (v || "") && (fresh || document.activeElement !== el || !send.behind())) el.value = v || "";
    } else if (k === "checked") el.checked = v === "true";
    else if (k === "href") {
      if (/^(https?:|mailto:)/i.test(v || "")) {
        el.setAttribute("href", v);
        el.setAttribute("target", "_blank");
        el.setAttribute("rel", "noopener noreferrer");
      } else el.removeAttribute("href");
    } else if (k === "title" && el.tagName === "MAIN") send.title(v || "");
    else if (old.a[k] !== v) { if (v === undefined) el.removeAttribute(k); else el.setAttribute(k, v); }
  }
  el.reed = node;
  if (node.on.click !== undefined) el.onclick = () => send(el, "click", ""); else el.onclick = null;
  if (node.on.input !== undefined) el.oninput = () => send(el, "input", el.value); else el.oninput = null;
  if (node.on.toggle !== undefined) el.onchange = () => send(el, "toggle", String(el.checked)); else el.onchange = null;
  if (node.t === "form") el.onsubmit = (e) => { e.preventDefault(); if (el.reed.on.submit !== undefined) send(el, "submit", ""); };
}

// ---- one running program ----
// opts: wasm (bytes), name, text, modules, stdin, place (element), keep (storage prefix),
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
    send.title = (t) => this.o.onTitle && this.o.onTitle(t);
    this.send = send;
    this.post({ kind: "start", wasm: opts.wasm, name: opts.name, text: opts.text, modules: opts.modules, stdin: opts.stdin, storage: this.saved() });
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
      if (!this.root) { this.root = reedCreate(r.tree, this.send); this.o.place.replaceChildren(this.root); }
      else if (this.root.nodeType === 1 && typeof r.tree === "object" && this.root.reed.t === r.tree.t) reedUpdate(this.root, r.tree, this.send, false);
      else { const now = reedCreate(r.tree, this.send); this.root.replaceWith(now); this.root = now; }
    }
    if (r.problem) { this.stop(); this.o.onProblem(r.problem, false); if (this.o.onDone) this.o.onDone(false); return; }
    if (r.kind === "start" && this.o.onDone) this.o.onDone(!!r.tree);
    if (r.kind === "start" && !r.tree) return this.stop();
    this.next();
  }
  stop() {
    clearTimeout(this.timer);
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
