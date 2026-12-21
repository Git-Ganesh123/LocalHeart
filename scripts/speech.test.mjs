import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Sentences, spoken } from './speech.mjs';

const all = (md) => new Sentences().push(md, true).join(' ');

test('says words, not Markdown', () => {
  assert.equal(spoken('## **Black holes** 🕳️'), 'Black holes');
  assert.equal(spoken('- See [the guide](https://a.b/c) and `run`'), 'See the guide and run');
  assert.equal(spoken('It is *really* big, 2 * 3 * 4 and snake_case_name'), 'It is really big, 2 * 3 * 4 and snake_case_name');
  assert.equal(spoken('Go to https://example.com/a/b?c=1 now'), 'Go to example.com now');
  assert.equal(spoken('| Planet | Size |'), 'Planet, Size');
  assert.equal(spoken('|---|:--:|'), '');
  assert.equal(spoken('---'), '');
  assert.equal(spoken('👍'), '');
  assert.equal(spoken('Costs $5, 10% off'), 'Costs $5, 10% off');
});

test('splits into sentences, not at numbers or names', () => {
  const s = new Sentences();
  assert.deepEqual(s.push('Pi is about 3.14 and Dr. Lee '), []);
  assert.deepEqual(s.push('Pi is about 3.14 and Dr. Lee likes it. Next'), ['Pi is about 3.14 and Dr. Lee likes it.']);
  assert.deepEqual(s.push('Pi is about 3.14 and Dr. Lee likes it. Next one', true), ['Next one.']);
  assert.equal(all('1. Mix flour\n2. Add eggs'), '1. Mix flour. 2. Add eggs.');
  assert.equal(all('植物は光で育ちます。水も必要です。'), '植物は光で育ちます。 水も必要です。');
});

test('skips code, finished or not', () => {
  assert.equal(all('Try this:\n```js\nlet a = 1. ;\n```\nIt works.'), 'Try this: It works.');
  assert.equal(all('Try this:\n```js\nlet a = 1;'), 'Try this:');
  const s = new Sentences();
  assert.deepEqual(s.push('Here is the code you want:\n```py\nprint("Hi there. You")\n'), ['Here is the code you want:']);
  assert.deepEqual(s.push('Here is the code you want:\n```py\nprint("Hi there. You")\n```\nDone now.', true), ['Done now.']);
});

test('growing one letter at a time says the same as all at once', () => {
  const md = '\n\n# Plants\n\nPlants **make** food! How? With light, e.g. sun.\n\n```\nx. y. z.\n```\n\n- Leaves catch 3.5 rays.\n- Roots drink.\n\n| a | b |\n|---|---|\n| c | d |\n\nThe end 🌱';
  const s = new Sentences();
  const out = [];
  for (let i = 1; i <= md.length; i++) out.push(...s.push(md.slice(0, i)));
  out.push(...s.push(md, true));
  assert.equal(out.join(' '), all(md));
  assert.ok(!/[*#|`]/.test(all(md)));
  assert.ok(!all(md).includes('x. y'));
});

test('nothing to say', () => {
  assert.deepEqual(new Sentences().push('', true), []);
  assert.deepEqual(new Sentences().push('  \n🌱\n', true), []);
});
