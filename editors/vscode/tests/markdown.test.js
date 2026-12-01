'use strict';

const { test } = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const vsctm = require('vscode-textmate');
const { loadOnigLib } = require('./onig');

const vscodeDir = path.join(__dirname, '..');
const pkg = require('../package.json');
const contribution = pkg.contributes.grammars.find((g) => g.injectTo);
const hostScope = contribution.injectTo[0];

// Fixture: microsoft/vscode tag 1.95.0, extensions/markdown-basics/syntaxes/markdown.tmLanguage.json.
const hostGrammar = readGrammar('tests/fixtures/markdown.tmLanguage.json');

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

async function assertNeonFence(source, label) {
  const lines = await tokenize(source);
  const scopes = scopesOf(lines, 1, 'val');
  assert.ok(scopes.includes('storage.type.neon'), `${label}: ${scopes.join(' ')}`);
}

test('highlights a ~~~neon fence', async () => {
  await assertNeonFence('~~~neon\nval x = 1\n~~~\n', '~~~');
});

test('highlights an uppercase NEON tag', async () => {
  await assertNeonFence('```NEON\nval x = 1\n```\n', 'NEON');
});

test('highlights a fence with info-string attributes', async () => {
  await assertNeonFence('```neon title="x"\nval x = 1\n```\n', 'attributes');
});

test('maps the embedded content scope to the neon language', () => {
  const grammar = JSON.parse(fs.readFileSync(path.join(vscodeDir, contribution.path), 'utf8'));
  const block = grammar.repository['neon-code-block'].patterns[0];
  assert.ok(block.contentName, 'no contentName in the fence grammar');
  assert.strictEqual(contribution.embeddedLanguages[block.contentName], 'neon');
});
