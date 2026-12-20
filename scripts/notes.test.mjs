import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { checkRelease, notesFor, parseNotes } from './notes.mjs';

const md = `# What's new
<!-- ## 9.9.9 · 2030-01-01
- hidden -->

## 0.2.0 · 2026-12-22
- **New thing.** It does
  two lines.
- Small fix.

## v0.1.0
* First.
`;

test('parses versions, dates and items', () => {
  const r = parseNotes(md);
  assert.deepEqual(r.map((x) => x.version), ['0.2.0', '0.1.0']);
  assert.equal(r[0].date, '2026-12-22');
  assert.equal(r[1].date, '');
  assert.deepEqual(r[0].items, ['**New thing.** It does two lines.', 'Small fix.']);
  assert.deepEqual(r[1].items, ['First.']);
});

test('notesFor gives markdown, or null when missing', () => {
  assert.equal(notesFor(md, 'v0.1.0'), '- First.');
  assert.equal(notesFor(md, '0.3.0'), null);
  assert.equal(notesFor(md, '9.9.9'), null);
});

test('checkRelease catches missing notes and mismatched versions', () => {
  assert.deepEqual(checkRelease(md, { a: '0.2.0', b: '0.2.0' }), []);
  assert.equal(checkRelease(md, { a: '0.2.0', b: '0.1.9' }).length, 1);
  assert.match(checkRelease(md, { a: '0.3.0' })[0], /no notes for 0.3.0/);
  assert.match(checkRelease(md, { a: '0.1.0' })[0], /newest section/);
});

test('the real CHANGELOG.md is well formed', () => {
  const real = readFileSync(new URL('../CHANGELOG.md', import.meta.url), 'utf8');
  const r = parseNotes(real);
  assert.ok(r.length >= 8);
  for (const x of r) {
    assert.match(x.date, /^\d{4}-\d{2}-\d{2}$/, `${x.version} needs a date`);
    assert.ok(x.items.length, `${x.version} needs notes`);
  }
});
