// Connects VS Code to `reed lsp`. No packages: the protocol is small enough to speak directly.
"use strict";
const vscode = require("vscode");
const { spawn } = require("child_process");

const LANGUAGE = "softreed";
let server = null;
let marks;
let log;

class Server {
  constructor(path) {
    this.next = 1;
    this.waiting = new Map();
    this.input = Buffer.alloc(0);
    this.process = spawn(path, ["lsp"], { windowsHide: true });
    this.process.on("error", (e) => this.end(e.code === "ENOENT" ? `The program "${path}" was not found. Install SoftReed, or set softreed.path.` : e.message));
    this.process.on("exit", () => this.end(""));
    this.process.stdin.on("error", () => {});
    this.process.stdout.on("data", (d) => this.read(d));
    this.process.stderr.on("data", (d) => log.append(String(d)));
    this.ask("initialize", { processId: process.pid, rootUri: null, capabilities: {} });
  }
  end(problem) {
    if (server === this) server = null;
    for (const w of this.waiting.values()) w.done(null);
    this.waiting.clear();
    if (problem) {
      log.appendLine(problem);
      vscode.window.showWarningMessage(`SoftReed: ${problem}`);
    }
  }
  read(data) {
    this.input = Buffer.concat([this.input, data]);
    for (;;) {
      const head = this.input.indexOf("\r\n\r\n");
      if (head < 0) return;
      const length = Number(/content-length: *(\d+)/i.exec(this.input.toString("latin1", 0, head))?.[1] ?? 0);
      if (this.input.length < head + 4 + length) return;
      const message = JSON.parse(this.input.toString("utf8", head + 4, head + 4 + length));
      this.input = this.input.subarray(head + 4 + length);
      if (message.method === "textDocument/publishDiagnostics") show(message.params);
      else if (this.waiting.has(message.id)) {
        const w = this.waiting.get(message.id);
        this.waiting.delete(message.id);
        if (message.error && w.strict) w.fail(new Error(message.error.message));
        else w.done(message.result ?? null);
      }
    }
  }
  tell(method, params, id) {
    const body = Buffer.from(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    this.process.stdin.write(`Content-Length: ${body.length}\r\n\r\n`);
    this.process.stdin.write(body);
  }
  /// `strict`: VS Code shows why the server refused.
  ask(method, params, strict = false) {
    const id = this.next++;
    return new Promise((done, fail) => {
      this.waiting.set(id, { done, fail, strict });
      this.tell(method, params, id);
    });
  }
}

const range = (r) => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);

function show({ uri, diagnostics }) {
  marks.set(vscode.Uri.parse(uri), diagnostics.map((d) => {
    const m = new vscode.Diagnostic(range(d.range), d.message, d.severity === 1 ? vscode.DiagnosticSeverity.Error : vscode.DiagnosticSeverity.Warning);
    m.source = d.source;
    return m;
  }));
}

function start() {
  if (server || !vscode.workspace.isTrusted) return;
  server = new Server(program());
  for (const d of vscode.workspace.textDocuments) open(d);
}

function open(d) {
  if (d.languageId === LANGUAGE) server?.tell("textDocument/didOpen", { textDocument: { uri: d.uri.toString(), languageId: LANGUAGE, version: d.version, text: d.getText() } });
}

/// Asks about a document, or about one place in it.
async function ask(method, d, position) {
  return server ? server.ask(`textDocument/${method}`, { textDocument: { uri: d.uri.toString() }, position }) : null;
}

// Numbers of the protocol -> names in VS Code (its own numbers are one lower).
const item = (i) => {
  const c = new vscode.CompletionItem(i.label, i.kind - 1);
  c.detail = i.detail;
  return c;
};
const symbol = (s) => {
  const out = new vscode.DocumentSymbol(s.name, "", s.kind - 1, range(s.range), range(s.selectionRange));
  out.children = (s.children || []).map(symbol);
  return out;
};

function activate(context) {
  marks = vscode.languages.createDiagnosticCollection("softreed");
  log = vscode.window.createOutputChannel("SoftReed");
  const l = vscode.languages, w = vscode.workspace;
  context.subscriptions.push(
    marks, log,
    w.onDidOpenTextDocument(open),
    w.onDidChangeTextDocument((e) => {
      if (e.document.languageId === LANGUAGE && e.contentChanges.length) {
        server?.tell("textDocument/didChange", { textDocument: { uri: e.document.uri.toString(), version: e.document.version }, contentChanges: [{ text: e.document.getText() }] });
      }
    }),
    w.onDidCloseTextDocument((d) => { if (d.languageId === LANGUAGE) server?.tell("textDocument/didClose", { textDocument: { uri: d.uri.toString() } }); }),
    w.onDidGrantWorkspaceTrust(start),
    w.onDidChangeConfiguration((e) => { if (e.affectsConfiguration("softreed.path")) restart(); }),
    l.registerHoverProvider(LANGUAGE, { provideHover: async (d, p) => {
      const h = await ask("hover", d, p);
      return h && new vscode.Hover(new vscode.MarkdownString(h.contents.value), range(h.range));
    } }),
    l.registerDefinitionProvider(LANGUAGE, { provideDefinition: async (d, p) => {
      const x = await ask("definition", d, p);
      return x && new vscode.Location(vscode.Uri.parse(x.uri), range(x.range));
    } }),
    l.registerReferenceProvider(LANGUAGE, { provideReferences: async (d, p, context) => {
      const all = server ? await server.ask("textDocument/references", { textDocument: { uri: d.uri.toString() }, position: p, context }) : [];
      return (all || []).map((x) => new vscode.Location(vscode.Uri.parse(x.uri), range(x.range)));
    } }),
    l.registerRenameProvider(LANGUAGE, { provideRenameEdits: async (d, p, newName) => {
      const answer = server && await server.ask("textDocument/rename", { textDocument: { uri: d.uri.toString() }, position: p, newName }, true);
      const edit = new vscode.WorkspaceEdit();
      for (const [uri, changes] of Object.entries(answer?.changes || {})) {
        for (const c of changes) edit.replace(vscode.Uri.parse(uri), range(c.range), c.newText);
      }
      return edit;
    } }),
    l.registerCompletionItemProvider(LANGUAGE, { provideCompletionItems: async (d, p) => (await ask("completion", d, p) || []).map(item) }, "."),
    l.registerDocumentSymbolProvider(LANGUAGE, { provideDocumentSymbols: async (d) => (await ask("documentSymbol", d) || []).map(symbol) }),
    l.registerDocumentFormattingEditProvider(LANGUAGE, { provideDocumentFormattingEdits: async (d) => (await ask("formatting", d) || []).map((e) => vscode.TextEdit.replace(range(e.range), e.newText)) }),
    vscode.commands.registerCommand("softreed.restart", restart),
    vscode.commands.registerCommand("softreed.run", run),
    vscode.commands.registerCommand("softreed.debug", debug),
    vscode.debug.registerDebugAdapterDescriptorFactory("softreed", { createDebugAdapterDescriptor: () => new vscode.DebugAdapterExecutable(program(), ["dap"]) }),
    vscode.debug.registerDebugConfigurationProvider("softreed", { resolveDebugConfiguration: (folder, c) => {
      if (!vscode.workspace.isTrusted) return undefined;
      // F5 without a launch.json: the open file.
      if (!c.type && !c.request) return fileConfiguration();
      return c;
    } }),
  );
  tests(context);
  start();
  if (vscode.workspace.isTrusted) compare(context);
}

/// The program from the settings; without one, `reed` from the Path or from where the installers put it.
/// VS Code keeps the Path that it had when it started, so right after installing only the second way works.
function program() {
  const chosen = vscode.workspace.getConfiguration("softreed").get("path") || "reed";
  if (chosen !== "reed") return chosen;
  const path = require("path"), env = process.env, windows = process.platform === "win32";
  const name = windows ? "reed.exe" : "reed";
  const usual = windows
    ? [env.LOCALAPPDATA && path.join(env.LOCALAPPDATA, "Programs", "SoftReed")]
    : [env.HOME && path.join(env.HOME, ".local", "bin"), "/usr/local/bin", "/usr/bin"];
  const places = [...(env.PATH || "").split(path.delimiter), ...usual].filter((d) => d && path.isAbsolute(d));
  return places.map((d) => path.join(d, name)).find((f) => require("fs").existsSync(f)) ?? chosen;
}

/// The extension and the program come together. If only one of them is new, say so once.
function compare(context) {
  const path = program(), wanted = context.extension.packageJSON.softreed;
  const p = spawn(path, ["version"], { windowsHide: true });
  let out = "";
  p.on("error", () => {});
  p.stdout.on("data", (d) => { out += d; });
  p.on("close", async () => {
    const found = /^SoftReed (\S+)/.exec(out)?.[1];
    if (!found || found === wanted || context.globalState.get("told") === `${found} ${wanted}`) return;
    context.globalState.update("told", `${found} ${wanted}`);
    const fix = "Install the fitting extension";
    const text = `SoftReed: this extension belongs to ${wanted}, but the installed reed is ${found}. Something may not work.`;
    if (await vscode.window.showWarningMessage(text, fix) !== fix) return;
    const run = new vscode.Task({ type: "process", id: "softreed" }, vscode.TaskScope.Workspace, "Install the extension", "SoftReed", new vscode.ProcessExecution(path, ["vscode"]));
    vscode.tasks.executeTask(run);
  });
}

function fileConfiguration() {
  const d = vscode.window.activeTextEditor?.document;
  if (d?.languageId !== LANGUAGE) return undefined;
  const folder = vscode.workspace.getWorkspaceFolder(d.uri)?.uri.fsPath ?? require("path").dirname(d.uri.fsPath);
  return { type: "softreed", request: "launch", name: "Debug this file", program: d.uri.fsPath, cwd: folder };
}

async function debug() {
  const c = fileConfiguration();
  if (!c) return;
  await vscode.window.activeTextEditor.document.save();
  vscode.debug.startDebugging(undefined, c);
}

// ---- the test panel ----

function tests(context) {
  const all = vscode.tests.createTestController("softreed", "SoftReed");
  const w = vscode.workspace;
  // `test "name" {` stands at the start of a line: the formatter puts it there.
  const read = (uri, text) => {
    const found = [...text.matchAll(/^test\s+"((?:[^"\\]|\\.)*)"/gm)];
    if (!found.length) return all.items.delete(uri.toString());
    const file = all.createTestItem(uri.toString(), w.asRelativePath(uri), uri);
    const lines = text.split("\n").length;
    const seen = new Map();
    for (const m of found) {
      const line = text.slice(0, m.index).split("\n").length - 1;
      // Two tests may have the same name; `reed` runs both then.
      const name = m[1].replace(/\\(.)/g, (_, c) => ({ n: "\n", t: "\t", r: "\r" })[c] ?? c);
      if (seen.has(name)) continue;
      const item = all.createTestItem(name, name, uri);
      item.range = new vscode.Range(line, 0, Math.min(line, lines), 100);
      seen.set(name, item);
    }
    file.children.replace([...seen.values()]);
    all.items.add(file);
  };
  const load = async (uri) => {
    try { read(uri, new TextDecoder().decode(await w.fs.readFile(uri))); } catch { all.items.delete(uri.toString()); }
  };
  const skip = "**/{.reed,node_modules,target}/**";
  all.resolveHandler = async (item) => { if (!item) for (const uri of await w.findFiles("**/*.reed", skip, 2000)) await load(uri); };
  const watcher = w.createFileSystemWatcher("**/*.reed");
  watcher.onDidCreate(load); watcher.onDidChange(load);
  watcher.onDidDelete((uri) => all.items.delete(uri.toString()));
  context.subscriptions.push(all, watcher);
  if (w.workspaceFolders) all.resolveHandler();

  all.createRunProfile("Run", vscode.TestRunProfileKind.Run, async (request, token) => {
    const result = all.createTestRun(request);
    const without = new Set(request.exclude ?? []);
    const wanted = new Map(); // file -> its tests, or null for all of them
    const files = [];
    all.items.forEach((f) => files.push(f));
    for (const i of request.include ?? files) {
      if (i.parent) { if (wanted.get(i.parent) !== null) wanted.set(i.parent, [...(wanted.get(i.parent) ?? []), i]); }
      else wanted.set(i, null);
    }
    for (const [file, some] of wanted) {
      let items = some;
      if (!items) { items = []; file.children.forEach((c) => items.push(c)); }
      items = items.filter((i) => !without.has(i) && !without.has(file));
      if (!items.length || token.isCancellationRequested) continue;
      await runTests(result, file.uri, items, some !== null || without.size > 0, token);
    }
    result.end();
  }, true);
}

/// Runs the tests of one file and reads the lines that `reed test` prints.
function runTests(result, uri, items, chosen, token) {
  items.forEach((i) => result.started(i));
  const folder = vscode.workspace.getWorkspaceFolder(uri)?.uri.fsPath ?? require("path").dirname(uri.fsPath);
  const args = ["test", ...permissions(uri), ...(chosen ? items.map((i) => `--only=${i.id}`) : []), uri.fsPath];
  return new Promise((done) => {
    let out = "", problem = "";
    const p = spawn(program(), args, { cwd: folder, windowsHide: true });
    const stop = token.onCancellationRequested(() => p.kill());
    p.stdout.on("data", (d) => { out += d; });
    p.stderr.on("data", (d) => { problem += d; });
    p.on("error", (e) => { problem += e.message; });
    p.on("close", () => {
      stop.dispose();
      result.appendOutput((out + problem).replace(/\r?\n/g, "\r\n"), undefined);
      const lines = out.split(/\r?\n/);
      for (const i of items) {
        const name = i.id.split("\n")[0];
        const bad = lines.findIndex((l) => l.startsWith(`FAIL  ${name}  (`));
        if (bad >= 0) {
          const why = [];
          for (let n = bad + 1; n < lines.length && lines[n].startsWith("      "); n++) why.push(lines[n].slice(6));
          const message = new vscode.TestMessage(why.join("\n") || "failed");
          // The place inside of this file, if the message names one.
          const at = why.map((l) => /^\s+at .*?:(\d+):(\d+) in test "/.exec(l)).find(Boolean);
          message.location = new vscode.Location(uri, at ? new vscode.Position(at[1] - 1, at[2] - 1) : i.range);
          result.failed(i, message);
        } else if (lines.includes(`ok    ${name}`)) result.passed(i);
        else result.errored(i, new vscode.TestMessage(problem || "it did not run"));
      }
      done();
    });
  });
}

/// Tests get what the setting names, and nothing else by itself.
const permissions = (uri) => (vscode.workspace.getConfiguration("softreed", uri).get("testPermissions") || []).filter((p) => /^--allow-/.test(p));

function restart() {
  const old = server;
  server = null;
  old?.process.kill();
  marks.clear();
  start();
}

async function run() {
  const d = vscode.window.activeTextEditor?.document;
  if (!d || d.languageId !== LANGUAGE || !vscode.workspace.isTrusted) return;
  await d.save();
  // A task passes the arguments as they are; no shell reads the file name.
  const path = program();
  const task = new vscode.Task({ type: "process", id: "softreed" }, vscode.TaskScope.Workspace, "Run", "SoftReed", new vscode.ProcessExecution(path, ["run", d.uri.fsPath]));
  vscode.tasks.executeTask(task);
}

function deactivate() {
  const old = server;
  server = null;
  old?.process.kill();
}

module.exports = { activate, deactivate };
