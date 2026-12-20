// The Mac menu (Rust) and the app (TypeScript) must agree on every action id.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (f) => readFileSync(new URL(`../${f}`, import.meta.url), 'utf8');
const ids = (src, re) => [...src.match(re)[1].matchAll(/['"]([a-z-]+)['"]/g)].map((m) => m[1]).sort();

test('menu actions match', () => {
  const rust = ids(read('src-tauri/src/menu.rs'), /ACTIONS: &\[&str\] = &\[([\s\S]*?)\];/);
  const ts = ids(read('src/actions.ts'), /ACTIONS = \[([\s\S]*?)\] as const/);
  assert.ok(rust.length >= 5);
  assert.deepEqual(rust, ts);
  const menu = read('src-tauri/src/menu.rs');
  for (const id of [...menu.matchAll(/item\("([a-z-]+)"/g)].map((m) => m[1])) {
    assert.ok(rust.includes(id), `menu item ${id} is not in ACTIONS`);
  }
});
