'use strict';

const { test, beforeEach } = require('node:test');
const assert = require('node:assert');
const path = require('path');
const fs = require('fs');
const os = require('os');
const Module = require('module');

const vscodeDir = path.join(__dirname, '..');
const repoRoot = path.join(vscodeDir, '..', '..');
const neonBin = process.env.NEON_BIN || path.join(repoRoot, 'target', 'debug', 'neon');

let neonPath = neonBin;
let errors = [];

class Position {
  constructor(line, character) {
    this.line = line;
    this.character = character;
  }
}

class Range {
  constructor(start, end) {
    this.start = start;
    this.end = end;
  }
}

class Diagnostic {
  constructor(range, message, severity) {
    this.range = range;
    this.message = message;
    this.severity = severity;
  }
}

const Uri = {
  file: (fsPath) => ({ scheme: 'file', fsPath, toString: () => `file://${fsPath}` }),
};

let handlers = {};
let collections = [];

function handlerRegistrar(name) {
  return (fn) => {
    handlers[name] = fn;
    return { dispose() {} };
  };
}

function createDiagnosticCollection(name) {
  const entries = new Map();
  const collection = {
    name,
    entries,
    set: (uri, diagnostics) => entries.set(uri.toString(), diagnostics),
    delete: (uri) => entries.delete(uri.toString()),
    dispose() {},
  };
  collections.push(collection);
  return collection;
}

class SemanticTokensLegend {
  constructor(tokenTypes, tokenModifiers) {
    this.tokenTypes = tokenTypes;
    this.tokenModifiers = tokenModifiers;
  }
}

class SemanticTokensBuilder {
  constructor(legend) {
    this.legend = legend;
    this.tokens = [];
  }
  push(line, character, length, tokenType, tokenModifiers) {
    this.tokens.push({ line, character, length, tokenType, tokenModifiers });
  }
  build() {
    return { tokens: this.tokens };
  }
}

class CancellationError extends Error {}

const fakeVscode = {
  workspace: {
    getConfiguration: () => ({ get: () => neonPath }),
    onDidOpenTextDocument: handlerRegistrar('open'),
    onDidSaveTextDocument: handlerRegistrar('save'),
    onDidCloseTextDocument: handlerRegistrar('close'),
    textDocuments: [],
  },
  window: { showErrorMessage: (message) => errors.push(message) },
  languages: {
    registerDocumentFormattingEditProvider: () => ({ dispose() {} }),
    registerDocumentSemanticTokensProvider: () => ({ dispose() {} }),
    createDiagnosticCollection,
  },
  TextEdit: { replace: (range, newText) => ({ range, newText }) },
  Range,
  Position,
  Diagnostic,
  DiagnosticSeverity: { Error: 0 },
  Uri,
  SemanticTokensLegend,
  SemanticTokensBuilder,
  CancellationError,
};

const originalLoad = Module._load;
Module._load = function (request, ...rest) {
  return request === 'vscode' ? fakeVscode : originalLoad.call(this, request, ...rest);
};
const { activate, provideDocumentFormattingEdits, provideDocumentSemanticTokens, legend } = require('../extension.js');

function documentOf(text, uri = { scheme: 'untitled', fsPath: 'Untitled-1' }) {
  return {
    uri,
    getText: () => text,
    positionAt: (offset) => {
      const lines = text.slice(0, offset).split('\n');
      return new Position(lines.length - 1, lines[lines.length - 1].length);
    },
  };
}

beforeEach(() => {
  neonPath = neonBin;
  errors = [];
  handlers = {};
  collections = [];
  fakeVscode.workspace.textDocuments = [];
});

test('formats an unsaved buffer to the output of `neon fmt -`', async () => {
  const edits = await provideDocumentFormattingEdits(documentOf('print(  1+2 )\n'));
  assert.strictEqual(edits.length, 1);
  assert.strictEqual(edits[0].newText, 'print(1 + 2)\n');
  assert.deepStrictEqual(edits[0].range.start, new Position(0, 0));
  assert.deepStrictEqual(edits[0].range.end, new Position(1, 0));
});

test('stays silent on exit 65', async () => {
  const edits = await provideDocumentFormattingEdits(documentOf('print(\n'));
  assert.deepStrictEqual(edits, []);
  assert.deepStrictEqual(errors, []);
});

test('shows a notification when the binary exits with a code other than 65', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = path.join(dir, 'neon');
    fs.writeFileSync(neonPath, '#!/bin/sh\nexit 2\n', { mode: 0o755 });
    const edits = await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.deepStrictEqual(edits, []);
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /exited with code 2/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('leaves an already-formatted document unchanged', async () => {
  const edits = await provideDocumentFormattingEdits(documentOf('print(1 + 2)\n'));
  assert.deepStrictEqual(edits, []);
});

test('shows one error notification naming the `neon.path` setting when the binary is not found', async () => {
  neonPath = path.join(repoRoot, 'target', 'does-not-exist', 'neon');
  const edits = await provideDocumentFormattingEdits(documentOf('print(1)\n'));
  assert.deepStrictEqual(edits, []);
  assert.strictEqual(errors.length, 1);
  assert.match(errors[0], /neon\.path/);
  assert.ok(errors[0].includes(neonPath));
});

test('shows an error notification when the binary fails to start', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = path.join(dir, 'neon');
    fs.writeFileSync(neonPath, '', { mode: 0o644 });
    const edits = await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.deepStrictEqual(edits, []);
    assert.strictEqual(errors.length, 1);
    assert.ok(errors[0].includes(neonPath));
    assert.match(errors[0], /EACCES/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('survives a binary that exits without reading a large buffer', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = path.join(dir, 'neon');
    fs.writeFileSync(neonPath, '#!/bin/sh\nexit 65\n', { mode: 0o755 });
    const edits = await provideDocumentFormattingEdits(documentOf('print(1)\n'.repeat(500000)));
    assert.deepStrictEqual(edits, []);
    assert.deepStrictEqual(errors, []);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('does not run a `neon` found in the document\'s directory', async () => {
  const docDir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  const binDir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  const originalPath = process.env.PATH;
  try {
    fs.writeFileSync(path.join(docDir, 'neon'), '#!/bin/sh\necho hijacked\n', { mode: 0o755 });
    fs.symlinkSync(neonBin, path.join(binDir, 'neon'));
    const uri = { scheme: 'file', fsPath: path.join(docDir, 'main.n') };
    neonPath = 'neon';
    process.env.PATH = '.' + path.delimiter + binDir;
    const edits = await provideDocumentFormattingEdits(documentOf('print(  1+2 )\n', uri));
    process.env.PATH = originalPath;
    assert.deepStrictEqual(errors, []);
    assert.strictEqual(edits.length, 1);
    assert.strictEqual(edits[0].newText, 'print(1 + 2)\n');
  } finally {
    process.env.PATH = originalPath;
    fs.rmSync(docDir, { recursive: true, force: true });
    fs.rmSync(binDir, { recursive: true, force: true });
  }
});

test('ignores a `neon.path` set in workspace settings', () => {
  const pkg = require('../package.json');
  assert.strictEqual(pkg.contributes.configuration.properties['neon.path'].scope, 'machine');
});

test('enables format on save for Neon files by default', () => {
  const pkg = require('../package.json');
  assert.strictEqual(pkg.contributes.configurationDefaults['[neon]']['editor.formatOnSave'], true);
});

test('shows the missing-binary notification once per `neon.path` value', async () => {
  neonPath = path.join(repoRoot, 'target', 'missing-once-a', 'neon');
  await provideDocumentFormattingEdits(documentOf('print(1)\n'));
  await provideDocumentFormattingEdits(documentOf('print(1)\n'));
  assert.strictEqual(errors.length, 1);
  neonPath = path.join(repoRoot, 'target', 'missing-once-b', 'neon');
  await provideDocumentFormattingEdits(documentOf('print(1)\n'));
  assert.strictEqual(errors.length, 2);
});

test('reports a binary that goes missing again after a successful run', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = path.join(dir, 'neon');
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 1);
    fs.symlinkSync(neonBin, neonPath);
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 1);
    fs.rmSync(neonPath);
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 2);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('reports a different failure for the same `neon.path` value', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = path.join(dir, 'neon');
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    fs.writeFileSync(neonPath, '', { mode: 0o644 });
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 2);
    assert.match(errors[1], /EACCES/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

async function formatThenCancel() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    const marker = path.join(dir, 'started');
    neonPath = stubNeon(dir, 'neon', `touch '${marker}'\nexec sleep 30`);
    let listener;
    let disposed = false;
    const token = {
      onCancellationRequested: (fn) => {
        listener = fn;
        return { dispose: () => (disposed = true) };
      },
    };
    const pending = provideDocumentFormattingEdits(documentOf('print(1)\n'), {}, token);
    await until(() => fs.existsSync(marker));
    const cancelled = Date.now();
    listener();
    const edits = await pending;
    return { edits, elapsed: Date.now() - cancelled, disposed };
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

test('returns no edits within 5 s when the request is cancelled after the formatter stub has started', async () => {
  const { edits, elapsed } = await formatThenCancel();
  assert.deepStrictEqual(edits, []);
  assert.ok(elapsed < 5000);
});

test('disposes the cancellation listener and shows no error after that cancel', async () => {
  const { disposed } = await formatThenCancel();
  assert.ok(disposed);
  assert.deepStrictEqual(errors, []);
});

function stubNeon(dir, name, script) {
  const stub = path.join(dir, name);
  fs.writeFileSync(stub, `#!/bin/sh\n${script}\n`, { mode: 0o755 });
  return stub;
}

test('reports an output over the buffer limit as too large', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = stubNeon(dir, 'neon', "head -c 70000000 /dev/zero | tr '\\0' x");
    const edits = await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.deepStrictEqual(edits, []);
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /too large/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('shows the foreign-exit notification once per `neon.path` value and exit code', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = stubNeon(dir, 'neon-a', 'exit 2');
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /exited with code 2/);
    stubNeon(dir, 'neon-a', 'exit 3');
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 2);
    assert.match(errors[1], /exited with code 3/);
    neonPath = stubNeon(dir, 'neon-b', 'exit 3');
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 3);
    assert.match(errors[2], /exited with code 3/);
    neonPath = path.join(dir, 'neon-c');
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 4);
    stubNeon(dir, 'neon-c', 'exit 2');
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(errors.length, 5);
    assert.match(errors[4], /exited with code 2/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('reports a formatter that dies from a signal', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = stubNeon(dir, 'neon', 'kill -SEGV $$');
    const edits = await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.deepStrictEqual(edits, []);
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /SIGSEGV/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

function neonDocument(file) {
  return { languageId: 'neon', uri: Uri.file(file) };
}

async function until(condition) {
  const deadline = Date.now() + 5000;
  while (!condition()) {
    assert.ok(Date.now() < deadline, 'timed out');
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}


function activateExtension() {
  activate({ subscriptions: [] });
  return collections[collections.length - 1].entries;
}

function writeProject(files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  for (const [name, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true });
    fs.writeFileSync(path.join(dir, name), text);
  }
  return dir;
}

test('shows an error diagnostic at the reported line and column on save', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\nprint(x)\n' });
  try {
    const entries = activateExtension();
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    const diagnostics = entries.get(document.uri.toString());
    assert.strictEqual(diagnostics.length, 1);
    assert.strictEqual(diagnostics[0].severity, 0);
    assert.deepStrictEqual(diagnostics[0].range.start, new Position(1, 6));
    assert.deepStrictEqual(diagnostics[0].range.end, new Position(1, 7));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('shows the error code and message on the diagnostic', async () => {
  const dir = writeProject({ 'main.n': 'print(x)\n' });
  try {
    const entries = activateExtension();
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.open(document);
    const [diagnostic] = entries.get(document.uri.toString());
    assert.strictEqual(diagnostic.source, 'neon');
    assert.strictEqual(diagnostic.code, 'E0013');
    assert.match(diagnostic.message, /Undefined variable 'x'/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('puts an imported module\'s error on that module\'s file', async () => {
  const dir = writeProject({ 'main.n': 'use "sub/m"\n', 'sub/m.n': 'print(y)\n' });
  try {
    const entries = activateExtension();
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    assert.strictEqual(entries.has(document.uri.toString()), false);
    const module = entries.get(Uri.file(fs.realpathSync(path.join(dir, 'sub', 'm.n'))).toString());
    assert.strictEqual(module.length, 1);
    assert.strictEqual(module[0].code, 'E0013');
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('clears the diagnostics when a later save compiles cleanly', async () => {
  const dir = writeProject({ 'main.n': 'print(x)\n' });
  try {
    const entries = activateExtension();
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    assert.strictEqual(entries.size, 1);
    fs.writeFileSync(path.join(dir, 'main.n'), 'print(1)\n');
    await handlers.save(document);
    assert.strictEqual(entries.size, 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('clears a file\'s diagnostics when it is closed', async () => {
  const dir = writeProject({ 'main.n': 'use "m"\n', 'm.n': 'print(y)\n' });
  try {
    const entries = activateExtension();
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.open(document);
    assert.strictEqual(entries.size, 1);
    handlers.close(document);
    assert.strictEqual(entries.size, 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('shows no diagnostics and one error notification when the binary is not found', async () => {
  const dir = writeProject({ 'main.n': 'print(x)\n' });
  try {
    const entries = activateExtension();
    neonPath = path.join(dir, 'missing', 'neon');
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    await provideDocumentFormattingEdits(documentOf('print(1)\n'));
    assert.strictEqual(entries.size, 0);
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /neon\.path/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('keeps a module\'s own diagnostics when another document\'s check stops reporting them', async () => {
  const dir = writeProject({ 'a.n': 'use "m"\n', 'm.n': 'print(y)\n' });
  try {
    const entries = activateExtension();
    const a = neonDocument(path.join(dir, 'a.n'));
    const m = neonDocument(path.join(dir, 'm.n'));
    await handlers.open(m);
    await handlers.open(a);
    assert.strictEqual(entries.get(m.uri.toString()).length, 1);
    fs.writeFileSync(path.join(dir, 'a.n'), 'print(1)\n');
    await handlers.save(a);
    assert.strictEqual(entries.get(m.uri.toString()).length, 1);
    assert.strictEqual(entries.get(m.uri.toString())[0].code, 'E0013');
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('keeps a module\'s diagnostics when the importing document closes', async () => {
  const dir = writeProject({ 'a.n': 'use "m"\n', 'm.n': 'print(y)\n' });
  try {
    const entries = activateExtension();
    const a = neonDocument(path.join(dir, 'a.n'));
    const m = neonDocument(path.join(dir, 'm.n'));
    await handlers.open(a);
    await handlers.open(m);
    handlers.close(a);
    assert.strictEqual(entries.get(m.uri.toString()).length, 1);
    handlers.close(m);
    assert.strictEqual(entries.size, 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('removes a document\'s earlier diagnostics when a later check fails', async () => {
  const dir = writeProject({ 'main.n': 'print(x)\n' });
  try {
    const entries = activateExtension();
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    assert.strictEqual(entries.size, 1);
    neonPath = path.join(dir, 'missing', 'neon');
    await handlers.save(document);
    assert.strictEqual(entries.size, 0);
    assert.strictEqual(errors.length, 1);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

const STALE_ERROR = '[{"file":null,"line":1,"column":1,"code":"E0001","message":"stale"}]';

test('ignores an older check that finishes after a newer one', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    const marker = path.join(dir, 'started');
    neonPath = stubNeon(
      dir,
      'neon',
      `if [ ! -e '${marker}' ]; then touch '${marker}'; sleep 0.5; echo '${STALE_ERROR}'; exit 65; fi\necho '[]'`,
    );
    const document = neonDocument(path.join(dir, 'main.n'));
    const older = handlers.save(document);
    await until(() => fs.existsSync(marker));
    await handlers.save(document);
    await older;
    assert.strictEqual(entries.size, 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('ignores a check that finishes after its document is closed and reopened', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    const marker = path.join(dir, 'started');
    neonPath = stubNeon(
      dir,
      'neon',
      `if [ ! -e '${marker}' ]; then touch '${marker}'; sleep 0.5; echo '${STALE_ERROR}'; exit 65; fi\necho '[]'`,
    );
    const document = neonDocument(path.join(dir, 'main.n'));
    const inFlight = handlers.open(document);
    await until(() => fs.existsSync(marker));
    handlers.close(document);
    await handlers.open(document);
    await inFlight;
    assert.strictEqual(entries.size, 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('checks the Neon documents already open at activation', async () => {
  const dir = writeProject({ 'main.n': 'print(x)\n' });
  try {
    const document = neonDocument(path.join(dir, 'main.n'));
    fakeVscode.workspace.textDocuments = [document];
    const entries = activateExtension();
    await until(() => entries.has(document.uri.toString()));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('does not check a document that is not a file', async () => {
  const dir = writeProject({ 'main.n': 'print(x)\n' });
  try {
    const log = path.join(dir, 'log');
    neonPath = stubNeon(dir, 'neon', `echo "$@" >> '${log}'\necho '[]'`);
    const untitled = {
      languageId: 'neon',
      uri: { scheme: 'untitled', fsPath: 'Untitled-1', toString: () => 'untitled:Untitled-1' },
    };
    fakeVscode.workspace.textDocuments = [untitled];
    activateExtension();
    handlers.open(untitled);
    handlers.save(untitled);
    await handlers.open(neonDocument(path.join(dir, 'main.n')));
    const calls = fs.readFileSync(log, 'utf8').trim().split('\n');
    assert.deepStrictEqual(calls, [`--check --json ${path.join(dir, 'main.n')}`]);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('puts a module\'s error on the open document that reaches it through a symlink', async () => {
  const dir = writeProject({ 'real/a.n': 'use "m"\n', 'real/m.n': 'print(y)\n' });
  try {
    fs.symlinkSync(path.join(dir, 'real'), path.join(dir, 'link'));
    const entries = activateExtension();
    const a = neonDocument(path.join(dir, 'link', 'a.n'));
    const m = neonDocument(path.join(dir, 'link', 'm.n'));
    fakeVscode.workspace.textDocuments = [a, m];
    await handlers.open(a);
    assert.strictEqual(entries.get(m.uri.toString()).length, 1);
    assert.strictEqual(entries.has(Uri.file(path.join(dir, 'real', 'm.n')).toString()), false);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('converts neon columns to UTF-16 units in the document\'s own file', async () => {
  const dir = writeProject({ 'main.n': 'print("😀" + x)\n' });
  try {
    const entries = activateExtension();
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    const [diagnostic] = entries.get(document.uri.toString());
    assert.deepStrictEqual(diagnostic.range.start, new Position(0, 13));
    assert.deepStrictEqual(diagnostic.range.end, new Position(0, 14));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('converts neon columns to UTF-16 units in an unopened module read from disk', async () => {
  const dir = writeProject({ 'main.n': 'use "m"\n', 'm.n': 'print("😀" + y)\n' });
  try {
    const entries = activateExtension();
    await handlers.save(neonDocument(path.join(dir, 'main.n')));
    const [diagnostic] = entries.get(Uri.file(fs.realpathSync(path.join(dir, 'm.n'))).toString());
    assert.deepStrictEqual(diagnostic.range.start, new Position(0, 13));
    assert.deepStrictEqual(diagnostic.range.end, new Position(0, 14));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('covers a whole astral character in the one-character range', async () => {
  const dir = writeProject({ 'main.n': 'a😀b\n' });
  try {
    const entries = activateExtension();
    neonPath = stubNeon(
      dir,
      'neon',
      `echo '[{"file":null,"line":1,"column":2,"code":"E0001","message":"bad"}]'\nexit 65`,
    );
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    const [diagnostic] = entries.get(document.uri.toString());
    assert.deepStrictEqual(diagnostic.range.start, new Position(0, 1));
    assert.deepStrictEqual(diagnostic.range.end, new Position(0, 3));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('ignores a check that finishes after its document is closed', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    const marker = path.join(dir, 'started');
    neonPath = stubNeon(dir, 'neon', `touch '${marker}'; sleep 0.5; echo '${STALE_ERROR}'; exit 65`);
    const document = neonDocument(path.join(dir, 'main.n'));
    const inFlight = handlers.open(document);
    await until(() => fs.existsSync(marker));
    handlers.close(document);
    await inFlight;
    assert.strictEqual(entries.size, 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('places a module\'s error from the file on disk, not its unsaved buffer', async () => {
  const dir = writeProject({ 'main.n': 'use "m"\n', 'm.n': 'print(1)\nprint(1)\nprint("😀" + y)\n' });
  try {
    const entries = activateExtension();
    const buffer = ['print(1)'];
    const m = {
      ...neonDocument(path.join(dir, 'm.n')),
      lineAt: (line) => {
        assert.ok(line < buffer.length, 'line past the buffer end');
        return { text: buffer[line] };
      },
    };
    fakeVscode.workspace.textDocuments = [m];
    await handlers.save(neonDocument(path.join(dir, 'main.n')));
    const [diagnostic] = entries.get(m.uri.toString());
    assert.deepStrictEqual(diagnostic.range.start, new Position(2, 13));
    assert.deepStrictEqual(diagnostic.range.end, new Position(2, 14));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('places an error without a location at the start of its file', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    neonPath = stubNeon(
      dir,
      'neon',
      `echo '[{"file":null,"line":0,"column":0,"code":"E0001","message":"bad"}]'\nexit 65`,
    );
    const document = neonDocument(path.join(dir, 'main.n'));
    await handlers.save(document);
    const [diagnostic] = entries.get(document.uri.toString());
    assert.deepStrictEqual(diagnostic.range.start, new Position(0, 0));
    assert.deepStrictEqual(diagnostic.range.end, new Position(0, 0));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('places an error in a file that cannot be read without converting its column', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    const gone = path.join(dir, 'gone.n');
    neonPath = stubNeon(
      dir,
      'neon',
      `echo '[{"file":"${gone}","line":3,"column":5,"code":"E0001","message":"bad"}]'\nexit 65`,
    );
    await handlers.save(neonDocument(path.join(dir, 'main.n')));
    const [diagnostic] = entries.get(Uri.file(gone).toString());
    assert.deepStrictEqual(diagnostic.range.start, new Position(2, 4));
    assert.deepStrictEqual(diagnostic.range.end, new Position(2, 5));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('reports a checker that dies from a signal', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    neonPath = stubNeon(dir, 'neon', 'kill -SEGV $$');
    await handlers.save(neonDocument(path.join(dir, 'main.n')));
    assert.strictEqual(entries.size, 0);
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /SIGSEGV.*checking/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('reports a checker that exits with a foreign code', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    neonPath = stubNeon(dir, 'neon', 'exit 2');
    await handlers.save(neonDocument(path.join(dir, 'main.n')));
    assert.strictEqual(entries.size, 0);
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /exited with code 2 while checking/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('reports check output that is not a JSON array', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    const entries = activateExtension();
    neonPath = stubNeon(dir, 'neon', `echo '{}'`);
    await handlers.save(neonDocument(path.join(dir, 'main.n')));
    assert.strictEqual(entries.size, 0);
    assert.strictEqual(errors.length, 1);
    assert.match(errors[0], /Could not read the output.*expected a JSON array/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('shows a check failure again after a clean check', async () => {
  const dir = writeProject({ 'main.n': 'print(1)\n' });
  try {
    activateExtension();
    const mode = path.join(dir, 'mode');
    neonPath = stubNeon(dir, 'neon', `code=$(cat '${mode}')\n[ "$code" = 0 ] && echo '[]'\nexit $code`);
    const document = neonDocument(path.join(dir, 'main.n'));
    for (const code of ['2', '2', '0', '2']) {
      fs.writeFileSync(mode, code);
      await handlers.save(document);
    }
    assert.strictEqual(errors.length, 2);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('declares a legend with #604\'s token types and modifiers', () => {
  assert.deepStrictEqual(legend.tokenTypes, [
    'function',
    'parameter',
    'variable',
    'struct',
    'enum',
    'enumMember',
    'namespace',
  ]);
  assert.deepStrictEqual(legend.tokenModifiers, ['declaration', 'readonly', 'defaultLibrary']);
});

test('colors an unsaved buffer from `neon --semantic-tokens -`', async () => {
  const { tokens } = await provideDocumentSemanticTokens(documentOf('val x = 1\nprint(x)\n'));
  const variable = legend.tokenTypes.indexOf('variable');
  const fn = legend.tokenTypes.indexOf('function');
  assert.deepStrictEqual(tokens[0], { line: 0, character: 4, length: 1, tokenType: variable, tokenModifiers: 0b011 });
  assert.deepStrictEqual(tokens[1], { line: 1, character: 0, length: 5, tokenType: fn, tokenModifiers: 0b100 });
  assert.deepStrictEqual(errors, []);
});

test('places a token after an emoji on the same line at the right UTF-16 column', async () => {
  const { tokens } = await provideDocumentSemanticTokens(documentOf('val s = 1\nprint("😀" + s)\n'));
  const t = tokens.find((token) => token.line === 1 && token.length === 1);
  assert.strictEqual(t?.character, 13);
});

async function assertKeepsColors(document) {
  await assert.rejects(provideDocumentSemanticTokens(document), CancellationError);
}

test('keeps the previous colors when `neon` exits non-zero', async () => {
  await assertKeepsColors(documentOf('print(\n'));
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    neonPath = stubNeon(dir, 'neon', "echo '[]'; exit 2");
    await assertKeepsColors(documentOf('print(1)\n'));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  assert.deepStrictEqual(errors, []);
});

test('resolves imports from the file\'s directory', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-ext-'));
  try {
    fs.writeFileSync(path.join(dir, 'utils.n'), 'fn double(n) {\n    return n * 2\n}\n');
    const file = path.join(dir, 'main.n');
    const document = documentOf('use "utils" as u\nprint(u.double(2))\n', { scheme: 'file', fsPath: file });
    const { tokens } = await provideDocumentSemanticTokens(document);
    assert.ok(tokens.length > 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  assert.deepStrictEqual(errors, []);
});

test('shows no semantic colors and no extra notification when the binary is not found', async () => {
  neonPath = path.join(repoRoot, 'target', 'does-not-exist', 'neon');
  await assertKeepsColors(documentOf('print(1)\n'));
  assert.deepStrictEqual(errors, []);
});

test('enables semantic highlighting for Neon files by default', () => {
  const pkg = require('../package.json');
  assert.strictEqual(pkg.contributes.configurationDefaults['[neon]']['editor.semanticHighlighting.enabled'], true);
});

test('lists semantic highlighting in the extension README', () => {
  const readme = fs.readFileSync(path.join(vscodeDir, 'README.md'), 'utf8');
  assert.match(readme, /Semantic highlighting/);
  assert.match(readme, /neon --semantic-tokens/);
});
