// The extension for VS Code against the real `reed`, with a VS Code that is only pretended:
//   node tests/editor/extension.js path/to/reed
// It checks what the extension does, not how VS Code shows it.
"use strict";
const assert = require("assert"), fs = require("fs"), os = require("os"), path = require("path"), Module = require("module");
const reed = path.resolve(process.argv[2]);
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "reed-editor-"));
const said = [], marks = new Map(), given = {}, sent = [];
let settings = { path: "reed" }, tasks = [];
class Plain { constructor(...a) { this.a = a; } }
// Answers every call with itself, for the parts that this test does not look at.
const any = new Proxy(function () {}, { get: (_, k) => (k === "then" ? undefined : k === Symbol.iterator ? [][k].bind([]) : any), apply: () => any, set: () => true });
const nothing = () => any;
const file = path.join(dir, "shop.reed");
const text = 'fn twice(n: Int) -> Int { n * 2 }\nlet a: Int = "x"\nprint(twice(4))\n\ntest "good" { assert_eq(twice(2), 4) }\ntest "bad" { assert_eq(twice(2), 5) }\n';
const uri = (f) => ({ fsPath: f, scheme: "file", toString: () => require("url").pathToFileURL(f).href });
const document = { uri: uri(file), languageId: "softreed", version: 1, getText: () => text, save: async () => true, lineCount: 7 };
const provider = (name) => (_, p) => { given[name] = p; return nothing(); };
const vscode = new Proxy({
  Range: class { constructor(a, b, c, d) { Object.assign(this, { start: { line: a, character: b }, end: { line: c, character: d } }); } },
  Diagnostic: class { constructor(range, message, severity) { Object.assign(this, { range, message, severity }); } },
  DiagnosticSeverity: { Error: 0, Warning: 1 }, TaskScope: { Workspace: 2 },
  Uri: { parse: (s) => uri(require("url").fileURLToPath(s)) },
  ProcessExecution: class { constructor(program, args) { Object.assign(this, { program, args }); } },
  Task: class { constructor(...a) { this.execution = a[4]; } },
  tasks: { executeTask: (t) => tasks.push(t.execution) },
  window: {
    createOutputChannel: () => ({ append() {}, appendLine() {}, dispose() {} }), activeTextEditor: { document },
    showWarningMessage: async (m) => { said.push(m); }, onDidChangeActiveTextEditor: nothing,
  },
  workspace: new Proxy({
    isTrusted: true, textDocuments: [document], getConfiguration: () => ({ get: (k) => settings[k] }), getWorkspaceFolder: () => ({ uri: uri(dir) }), findFiles: async () => [],
  }, { get: (o, k) => o[k] ?? nothing }),
  languages: new Proxy({ createDiagnosticCollection: () => ({ set: (u, l) => marks.set(u.fsPath, l), clear: () => marks.clear(), dispose() {} }) }, { get: (o, k) => o[k] ?? provider(k) }),
  commands: { registerCommand: (n, f) => { given[n] = f; return nothing(); }, executeCommand: async () => {} },
  debug: { registerDebugAdapterDescriptorFactory: (_, f) => { given.debug = f; return nothing(); }, registerDebugConfigurationProvider: nothing, startDebugging: async () => true },
  DebugAdapterExecutable: class { constructor(program, args) { Object.assign(this, { program, args }); } },
}, { get: (o, k) => o[k] ?? (typeof k === "string" && /^[A-Z]/.test(k) ? Plain : k === "tests" ? any : undefined) });
const load = Module._load;
Module._load = (name, ...a) => (name === "vscode" ? vscode : load(name, ...a));
const until = async (what, f) => { for (let i = 0; i < 200; i++) { const x = await f(); if (x) return x; await new Promise((r) => setTimeout(r, 50)); } throw new Error("waited in vain for " + what); };
(async () => {
  fs.writeFileSync(file, text);
  // Installed where the installers put it, but not in the Path that VS Code still has.
  const windows = process.platform === "win32", home = path.join(dir, "home");
  const place = windows ? path.join(home, "Programs", "SoftReed") : path.join(home, ".local", "bin");
  fs.mkdirSync(place, { recursive: true });
  const installed = path.join(place, windows ? "reed.exe" : "reed");
  fs.copyFileSync(reed, installed); fs.chmodSync(installed, 0o755);
  process.env.HOME = process.env.LOCALAPPDATA = home; process.env.PATH = "";
  const extension = require("../../editors/vscode/extension.js");
  const packageJSON = require("../../editors/vscode/package.json"), told = new Map();
  const context = () => ({ subscriptions: [], extension: { packageJSON }, globalState: { get: (k) => told.get(k), update: (k, v) => told.set(k, v) } });
  extension.activate(context());
  assert.equal(given.debug.createDebugAdapterDescriptor().program, installed); console.log("ok    finds reed without the Path");
  const wrong = await until("errors", () => [...marks.values()].find((l) => l.length));
  assert.match(wrong[0].message, /expected Int, found Str/); assert.equal(wrong[0].range.start.line, 1); console.log("ok    shows an error at its place");
  const hover = await given.registerHoverProvider.provideHover(document, { line: 2, character: 7 });
  assert.match(hover.a[0].a[0], /fn twice\(n: Int\) -> Int/); console.log("ok    hover");
  const at = await given.registerDefinitionProvider.provideDefinition(document, { line: 2, character: 7 });
  assert.equal(at.a[1].start.line, 0); console.log("ok    go to definition");
  await given["softreed.run"](); assert.deepEqual(tasks.pop().args, ["run", file]); console.log("ok    run button");
  await new Promise((r) => setTimeout(r, 500)); assert.deepEqual(said, []); console.log("ok    says nothing if both fit");
  extension.deactivate();
  packageJSON.softreed = "9.9.9"; extension.activate(context());
  await until("the warning", () => said.find((m) => m.includes("belongs to 9.9.9"))); console.log("ok    warns if extension and program do not fit");
  extension.deactivate();
  settings = { path: path.join(dir, "missing") }; said.length = 0; extension.activate(context());
  await until("the message", () => said.find((m) => m.includes("was not found"))); console.log("ok    explains a missing program");
  extension.deactivate(); fs.rmSync(dir, { recursive: true, force: true }); process.exit(0);
})().catch((e) => { console.error("FAIL ", e); process.exit(1); });
