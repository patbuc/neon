'use strict';

const { execFile } = require('child_process');
const fs = require('fs');
const path = require('path');
const vscode = require('vscode');

const PARSE_ERROR_EXIT = 65;

let notified;

function notifyOnce(neonPath, key, message) {
  if (notified?.path === neonPath && notified.code === key) {
    return;
  }
  notified = { path: neonPath, code: key };
  vscode.window.showErrorMessage(message);
}

function runNeon(neonPath, args, input, token, cwd) {
  return new Promise((resolve) => {
    let sub;
    let cancelled = false;
    const child = execFile(neonPath, args, { maxBuffer: 64 * 1024 * 1024, cwd }, (error, stdout) => {
      sub?.dispose();
      if (error && typeof error.code !== 'number' && !error.signal) {
        resolve({ code: null, signal: null, cancelled, stdout: '', error });
      } else {
        resolve({ code: error ? error.code : 0, signal: error?.signal ?? null, cancelled, stdout, error: null });
      }
    });
    if (token) {
      sub = token.onCancellationRequested(() => {
        cancelled = true;
        child.kill();
      });
    }
    // A child that exits without reading all of stdin fails this write with EPIPE; its exit, reported above, decides the outcome.
    child.stdin.on('error', () => {});
    child.stdin.end(input);
  });
}

function notifySpawnError(neonPath, error) {
  const message =
    error.code === 'ENOENT'
      ? `Could not run "${neonPath}". Set the neon.path setting to the neon binary.`
      : error.code === 'ERR_CHILD_PROCESS_STDIO_MAXBUFFER'
        ? `The output of "${neonPath}" was too large to use.`
        : `Could not run "${neonPath}": ${error.message}`;
  notifyOnce(neonPath, error.code, message);
}

// Reports a failed run and returns true, or returns false when the exit is 0 or a parse error (65).
function notifyFailure(neonPath, { code, signal, cancelled, error }, verb) {
  if (error) {
    notifySpawnError(neonPath, error);
    return true;
  }
  if (signal) {
    if (!cancelled) {
      notifyOnce(neonPath, signal, `"${neonPath}" was killed by ${signal} while ${verb}.`);
    }
    return true;
  }
  if (code !== 0 && code !== PARSE_ERROR_EXIT) {
    notifyOnce(
      neonPath,
      code,
      `"${neonPath}" exited with code ${code} while ${verb}. Check the neon.path setting and the binary.`,
    );
    return true;
  }
  return false;
}

async function provideDocumentFormattingEdits(document, options, token) {
  const neonPath = vscode.workspace.getConfiguration('neon').get('path');
  const text = document.getText();
  const result = await runNeon(neonPath, ['fmt', '-'], text, token);
  if (notifyFailure(neonPath, result, 'formatting')) {
    return [];
  }
  const { code, stdout } = result;
  notified = undefined;
  if (code !== 0 || stdout === text) {
    return [];
  }
  const end = document.positionAt(text.length);
  return [vscode.TextEdit.replace(new vscode.Range(new vscode.Position(0, 0), end), stdout)];
}

function parseJsonArray(stdout) {
  const errors = JSON.parse(stdout);
  if (!Array.isArray(errors)) {
    throw new Error('expected a JSON array');
  }
  return errors;
}

function isNeonFile(document) {
  return document.languageId === 'neon' && document.uri.scheme === 'file';
}

function openDocumentFor(file) {
  return vscode.workspace.textDocuments.find((document) => {
    try {
      return isNeonFile(document) && fs.realpathSync(document.uri.fsPath) === file;
    } catch {
      return false;
    }
  });
}

// neon columns count Unicode characters; VS Code positions count UTF-16 units.
function diagnosticRange(lineText, line, column) {
  const chars = Array.from(lineText);
  const start = chars.slice(0, column - 1).join('').length;
  const end = start + (chars[column - 1]?.length ?? 1);
  return new vscode.Range(new vscode.Position(line - 1, start), new vscode.Position(line - 1, end));
}

// An error neon reports at line 0 or column 0 has no location, so it goes at the start of its file. A file
// that cannot be read keeps neon's column as it is.
function rangeOf(checked, checkedLines, line, column) {
  if (line < 1 || column < 1) {
    return new vscode.Range(new vscode.Position(0, 0), new vscode.Position(0, 0));
  }
  if (!checkedLines.has(checked)) {
    try {
      checkedLines.set(checked, fs.readFileSync(checked, 'utf8').split('\n'));
    } catch {
      checkedLines.set(checked, null);
    }
  }
  const lines = checkedLines.get(checked);
  if (lines === null) {
    return new vscode.Range(new vscode.Position(line - 1, column - 1), new vscode.Position(line - 1, column));
  }
  return diagnosticRange(lines[line - 1] ?? '', line, column);
}

const TOKEN_TYPES = ['function', 'parameter', 'variable', 'struct', 'enum', 'enumMember', 'namespace'];
const TOKEN_MODIFIERS = ['declaration', 'readonly', 'defaultLibrary'];
const legend = new vscode.SemanticTokensLegend(TOKEN_TYPES, TOKEN_MODIFIERS);

// Any failure throws CancellationError, so VS Code keeps the last good colors.
async function provideDocumentSemanticTokens(document, token) {
  const neonPath = vscode.workspace.getConfiguration('neon').get('path');
  const text = document.getText();
  const cwd = document.uri.scheme === 'file' ? path.dirname(document.uri.fsPath) : undefined;
  const { code, signal, cancelled, error, stdout } = await runNeon(
    neonPath,
    ['--semantic-tokens', '-'],
    text,
    token,
    cwd,
  );
  if (error || signal || cancelled || code !== 0) {
    throw new vscode.CancellationError();
  }
  let tokens;
  try {
    tokens = parseJsonArray(stdout);
  } catch {
    throw new vscode.CancellationError();
  }
  const lines = text.split('\n');
  const builder = new vscode.SemanticTokensBuilder(legend);
  for (const { line, column, length, type, modifiers } of tokens) {
    const typeIndex = TOKEN_TYPES.indexOf(type);
    if (typeIndex < 0) {
      throw new vscode.CancellationError();
    }
    const start = Array.from(lines[line - 1] ?? '').slice(0, column - 1).join('').length;
    let bits = 0;
    for (const name of modifiers) {
      const modifierIndex = TOKEN_MODIFIERS.indexOf(name);
      if (modifierIndex < 0) {
        throw new vscode.CancellationError();
      }
      bits |= 1 << modifierIndex;
    }
    builder.push(line - 1, start, length, typeIndex, bits);
  }
  return builder.build();
}

function createChecker(diagnostics) {
  const contributions = new Map();
  const latestCheck = new Map();
  let runs = 0;

  function setContributions(key, next) {
    const previous = contributions.get(key) ?? new Map();
    if (next.size > 0) {
      contributions.set(key, next);
    } else {
      contributions.delete(key);
    }
    for (const uriKey of new Set([...previous.keys(), ...next.keys()])) {
      const { uri } = next.get(uriKey) ?? previous.get(uriKey);
      const items = [];
      const seen = new Set();
      for (const byUri of contributions.values()) {
        for (const item of byUri.get(uriKey)?.items ?? []) {
          const id = JSON.stringify([item.range.start.line, item.range.start.character, item.code, item.message]);
          if (!seen.has(id)) {
            seen.add(id);
            items.push(item);
          }
        }
      }
      if (items.length > 0) {
        diagnostics.set(uri, items);
      } else {
        diagnostics.delete(uri);
      }
    }
  }

  function toDiagnostics(document, errors) {
    const byUri = new Map();
    const checkedLines = new Map();
    for (const { file, line, column, code, message } of errors) {
      const open = file === null ? document : openDocumentFor(file);
      const uri = open?.uri ?? vscode.Uri.file(file);
      const diagnostic = new vscode.Diagnostic(
        rangeOf(file ?? document.uri.fsPath, checkedLines, line, column),
        message,
        vscode.DiagnosticSeverity.Error,
      );
      diagnostic.source = 'neon';
      diagnostic.code = code;
      const entry = byUri.get(uri.toString()) ?? { uri, items: [] };
      entry.items.push(diagnostic);
      byUri.set(uri.toString(), entry);
    }
    return byUri;
  }

  async function check(document) {
    const key = document.uri.toString();
    const run = ++runs;
    latestCheck.set(key, run);
    const neonPath = vscode.workspace.getConfiguration('neon').get('path');
    const result = await runNeon(neonPath, ['--check', '--json', document.uri.fsPath]);
    if (latestCheck.get(key) !== run) {
      return;
    }
    latestCheck.delete(key);
    setContributions(key, new Map());
    if (notifyFailure(neonPath, result, 'checking')) {
      return;
    }
    const { stdout } = result;
    let errors;
    try {
      errors = parseJsonArray(stdout);
    } catch (e) {
      notifyOnce(neonPath, 'output', `Could not read the output of "${neonPath}" while checking: ${e.message}`);
      return;
    }
    notified = undefined;
    setContributions(key, toDiagnostics(document, errors));
  }

  function close(document) {
    const key = document.uri.toString();
    latestCheck.delete(key);
    setContributions(key, new Map());
  }

  return { check, close };
}

function activate(context) {
  const diagnostics = vscode.languages.createDiagnosticCollection('neon');
  const checker = createChecker(diagnostics);
  const ifNeonFile = (handler) => (document) => {
    if (isNeonFile(document)) {
      return handler(document);
    }
  };
  context.subscriptions.push(
    diagnostics,
    vscode.workspace.onDidOpenTextDocument(ifNeonFile(checker.check)),
    vscode.workspace.onDidSaveTextDocument(ifNeonFile(checker.check)),
    vscode.workspace.onDidCloseTextDocument(ifNeonFile(checker.close)),
  );
  vscode.workspace.textDocuments.forEach(ifNeonFile(checker.check));
  context.subscriptions.push(
    vscode.languages.registerDocumentFormattingEditProvider('neon', { provideDocumentFormattingEdits }),
    vscode.languages.registerDocumentSemanticTokensProvider('neon', { provideDocumentSemanticTokens }, legend),
  );
}

module.exports = { activate, provideDocumentFormattingEdits, provideDocumentSemanticTokens, legend };
