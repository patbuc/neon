'use strict';

const { execFile } = require('child_process');
const fs = require('fs');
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

function runNeonFmt(neonPath, text, token) {
  return new Promise((resolve) => {
    let sub;
    let cancelled = false;
    const child = execFile(neonPath, ['fmt', '-'], { maxBuffer: 64 * 1024 * 1024 }, (error, stdout) => {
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
    child.stdin.end(text);
  });
}

function runNeonCheck(neonPath, file) {
  return new Promise((resolve) => {
    execFile(neonPath, ['--check', '--json', file], { maxBuffer: 64 * 1024 * 1024 }, (error, stdout) => {
      if (error && typeof error.code !== 'number' && !error.signal) {
        resolve({ code: null, signal: null, stdout: '', error });
      } else {
        resolve({ code: error ? error.code : 0, signal: error?.signal ?? null, stdout, error: null });
      }
    });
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

async function provideDocumentFormattingEdits(document, options, token) {
  const neonPath = vscode.workspace.getConfiguration('neon').get('path');
  const text = document.getText();
  const { code, signal, cancelled, stdout, error } = await runNeonFmt(neonPath, text, token);
  if (error) {
    notifySpawnError(neonPath, error);
    return [];
  }
  if (signal) {
    if (!cancelled) {
      notifyOnce(neonPath, signal, `"${neonPath}" was killed by ${signal} while formatting.`);
    }
    return [];
  }
  if (code !== 0 && code !== PARSE_ERROR_EXIT) {
    notifyOnce(
      neonPath,
      code,
      `"${neonPath}" exited with code ${code} while formatting. Check the neon.path setting and the binary.`,
    );
    return [];
  }
  notified = undefined;
  if (code !== 0 || stdout === text) {
    return [];
  }
  const end = document.positionAt(text.length);
  return [vscode.TextEdit.replace(new vscode.Range(new vscode.Position(0, 0), end), stdout)];
}

function parseCheckOutput(stdout) {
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
      const checked = file ?? document.uri.fsPath;
      if (!checkedLines.has(checked)) {
        checkedLines.set(checked, fs.readFileSync(checked, 'utf8').split('\n'));
      }
      const lineText = checkedLines.get(checked)[line - 1] ?? '';
      const diagnostic = new vscode.Diagnostic(
        diagnosticRange(lineText, line, column),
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
    const { code, signal, stdout, error } = await runNeonCheck(neonPath, document.uri.fsPath);
    if (latestCheck.get(key) !== run) {
      return;
    }
    setContributions(key, new Map());
    if (error) {
      notifySpawnError(neonPath, error);
      return;
    }
    if (signal) {
      notifyOnce(neonPath, signal, `"${neonPath}" was killed by ${signal} while checking.`);
      return;
    }
    if (code !== 0 && code !== PARSE_ERROR_EXIT) {
      notifyOnce(
        neonPath,
        code,
        `"${neonPath}" exited with code ${code} while checking. Check the neon.path setting and the binary.`,
      );
      return;
    }
    let errors;
    try {
      errors = parseCheckOutput(stdout);
    } catch (e) {
      notifyOnce(neonPath, 'output', `Could not read the output of "${neonPath}" while checking: ${e.message}`);
      return;
    }
    notified = undefined;
    setContributions(key, toDiagnostics(document, errors));
  }

  function close(document) {
    const key = document.uri.toString();
    latestCheck.set(key, ++runs);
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
  );
}

module.exports = { activate, provideDocumentFormattingEdits };
