'use strict';

const { test } = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const vsctm = require('vscode-textmate');
const oniguruma = require('vscode-oniguruma');

const vscodeDir = path.join(__dirname, '..');
const pkg = require('../package.json');
const contribution = pkg.contributes.grammars.find((g) => g.injectTo);
const hostScope = contribution.injectTo[0];

// Fixture: microsoft/vscode tag 1.95.0, extensions/markdown-basics/syntaxes/markdown.tmLanguage.json.
const hostGrammar = readGrammar('tests/fixtures/markdown.tmLanguage.json');

function loadOnigLib() {
  const wasmPath = path.join(path.dirname(require.resolve('vscode-oniguruma')), 'onig.wasm');
  const wasmBin = fs.readFileSync(wasmPath).buffer;
  return oniguruma.loadWASM(wasmBin).then(() => ({
    createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
    createOnigString: (s) => new oniguruma.OnigString(s),
  }));
}

function readGrammar(relPath) {
  const file = path.join(vscodeDir, relPath);
  return vsctm.parseRawGrammar(fs.readFileSync(file, 'utf8'), file);
}

async function tokenize(source) {
  const grammars = {
    [hostScope]: hostGrammar,
    [contribution.scopeName]: readGrammar(contribution.path),
    'source.neon': readGrammar('syntaxes/neon.tmLanguage.json'),
  };
  const registry = new vsctm.Registry({
    onigLib: loadOnigLib(),
    loadGrammar: async (scopeName) => grammars[scopeName] || null,
    getInjections: (scopeName) => (scopeName === hostScope ? [contribution.scopeName] : undefined),
  });
  const grammar = await registry.loadGrammar(hostScope);
  let ruleStack = vsctm.INITIAL;
  return source.split('\n').map((line) => {
    const result = grammar.tokenizeLine(line, ruleStack);
    ruleStack = result.ruleStack;
    return result.tokens.map((t) => ({ text: line.slice(t.startIndex, t.endIndex), scopes: t.scopes }));
  });
}

function scopesOf(lines, lineIndex, text) {
  const token = lines[lineIndex].find((t) => t.text.includes(text));
  assert.ok(token, `no token containing ${text} on line ${lineIndex}`);
  return token.scopes;
}

test('gives a keyword inside a ```neon fence the Neon keyword scope', async () => {
  const lines = await tokenize('text\n```neon\nval x = 1\n```\n');
  const scopes = scopesOf(lines, 2, 'val');
  assert.ok(scopes.includes('storage.type.neon'), scopes.join(' '));
  assert.ok(scopes.includes('meta.embedded.block.neon'), scopes.join(' '));
});

test('leaves a ```js fence without Neon scopes', async () => {
  const lines = await tokenize('```js\nval x = 1\n```\n');
  for (const line of lines) {
    for (const t of line) {
      assert.ok(!t.scopes.some((s) => s.endsWith('.neon')), `${t.text}: ${t.scopes.join(' ')}`);
    }
  }
});

test('leaves the Markdown after the closing fence without Neon scopes', async () => {
  const lines = await tokenize('```neon\nval x = 1\n```\nval y = 2\n');
  for (const t of lines[3]) {
    assert.ok(!t.scopes.some((s) => s.endsWith('.neon')), `${t.text}: ${t.scopes.join(' ')}`);
  }
});

test('leaves a ```neon line inside another fence as plain fence text', async () => {
  const lines = await tokenize('```text\n```neon\nval x = 1\n```\nafter\n');
  for (const line of lines.slice(0, 4)) {
    for (const t of line) {
      assert.ok(!t.scopes.some((s) => s.endsWith('.neon')), `${t.text}: ${t.scopes.join(' ')}`);
    }
  }
  const scopes = scopesOf(lines, 4, 'after');
  assert.ok(!scopes.includes('markup.fenced_code.block.markdown'), scopes.join(' '));
});
