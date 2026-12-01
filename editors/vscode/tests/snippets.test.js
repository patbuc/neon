'use strict';

const { test } = require('node:test');
const assert = require('node:assert');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { spawnSync } = require('child_process');

const vscodeDir = path.join(__dirname, '..');
const repoRoot = path.join(vscodeDir, '..', '..');
const neonBin = process.env.NEON_BIN || path.join(repoRoot, 'target', 'debug', 'neon');
const snippets = require('../snippets/neon.json');

const prefixes = ['fn', 'struct', 'impl', 'enum', 'match', 'for', 'while', 'try', 'use'];

// Source that a snippet's placeholder defaults refer to.
const context = {
  impl: 'struct Name {\n    val x\n}\n',
  match: 'val value = 1\n',
  for: 'val items = [1]\n',
  while: 'val condition = false\n',
};

function expand(snippet) {
  const body = Array.isArray(snippet.body) ? snippet.body.join('\n') : snippet.body;
  return body
    .replace(/\$\{\d+:([^}]*)\}/g, '$1')
    .replace(/\$\d+/g, '')
    .replace(/\t/g, '    ');
}

function byPrefix(prefix) {
  return Object.values(snippets).find((s) => s.prefix === prefix);
}

function withSource(prefix, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'neon-snippets-'));
  try {
    fs.writeFileSync(path.join(dir, 'path.n'), 'pub val x = 1\n');
    const text = expand(byPrefix(prefix)) + '\n';
    const file = path.join(dir, 'main.n');
    fs.writeFileSync(file, (context[prefix] || '') + text);
    fn(file, text);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

test('defines a snippet for each prefix', () => {
  for (const prefix of prefixes) {
    assert.ok(byPrefix(prefix), `missing snippet for ${prefix}`);
  }
});

test('expanded snippets pass neon --check', () => {
  for (const prefix of prefixes) {
    withSource(prefix, (file) => {
      const r = spawnSync(neonBin, ['--check', file], { encoding: 'utf8' });
      assert.strictEqual(r.status, 0, `${prefix}: ${r.stdout}${r.stderr}`);
    });
  }
});

test('expanded snippets are left unchanged by neon fmt', () => {
  for (const prefix of prefixes) {
    withSource(prefix, (file, text) => {
      const r = spawnSync(neonBin, ['fmt', '-'], { input: text, encoding: 'utf8' });
      assert.strictEqual(r.status, 0, `${prefix}: ${r.stderr}`);
      assert.strictEqual(r.stdout, text, `${prefix} changes under fmt`);
    });
  }
});
