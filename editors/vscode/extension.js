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
  server = new Server(vscode.workspace.getConfiguration("softreed").get("path") || "reed");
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
  );
  start();
}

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
  const path = vscode.workspace.getConfiguration("softreed").get("path") || "reed";
  const task = new vscode.Task({ type: "process", id: "softreed" }, vscode.TaskScope.Workspace, "Run", "SoftReed", new vscode.ProcessExecution(path, ["run", d.uri.fsPath]));
  vscode.tasks.executeTask(task);
}

function deactivate() {
  const old = server;
  server = null;
  old?.process.kill();
}

module.exports = { activate, deactivate };
