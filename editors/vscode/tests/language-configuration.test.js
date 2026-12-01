'use strict';

const { test } = require('node:test');
const assert = require('node:assert');
const config = require('../language-configuration.json');

const rule = config.onEnterRules[0];
const beforeText = new RegExp(rule.beforeText);

test('continues a whole-line // comment with // on Enter', () => {
  assert.match('    // note', beforeText);
  assert.deepStrictEqual(rule.action, { indent: 'none', appendText: '// ' });
});

test('does not continue a trailing comment after code on Enter', () => {
  assert.doesNotMatch('val x = 1 // note', beforeText);
});
