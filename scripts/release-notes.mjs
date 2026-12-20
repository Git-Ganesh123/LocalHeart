#!/usr/bin/env node
// node scripts/release-notes.mjs          print this version's GitHub release notes
// node scripts/release-notes.mjs --check  fail if versions differ or notes are missing
import { readFileSync } from 'node:fs';
import { checkRelease, notesFor } from './notes.mjs';

const root = new URL('..', import.meta.url);
const read = (f) => readFileSync(new URL(f, root), 'utf8');

const md = read('CHANGELOG.md');
const versions = {
  'package.json': JSON.parse(read('package.json')).version,
  'tauri.conf.json': JSON.parse(read('src-tauri/tauri.conf.json')).version,
  'Cargo.toml': read('src-tauri/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)?.[1] ?? '?',
};

const problems = checkRelease(md, versions);
if (problems.length) {
  for (const p of problems) console.error(`✗ ${p}`);
  process.exit(1);
}
if (process.argv.includes('--check')) {
  console.log(`✓ ${versions['package.json']} is ready to release`);
} else {
  const v = versions['package.json'];
  console.log(`${notesFor(md, v)}

---
Download the file for your computer below. First time opening it? See https://git-ganesh123.github.io/LocalHeart/#first-open
All changes: https://github.com/Git-Ganesh123/localheart/blob/main/CHANGELOG.md`);
}
