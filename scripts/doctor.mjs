#!/usr/bin/env node
// Checks this computer has what LocalHeart needs to build, and says how to fix anything missing.
// Runs by itself before `npm run app`. Uses only Node built-ins.
import { execSync } from 'node:child_process';
import { existsSync } from 'node:fs';

const os = process.platform;
const ok = (m) => console.log(`  \x1b[32m✓\x1b[0m ${m}`);
const bad = [];
const fail = (m, fix) => { console.log(`  \x1b[31m✗\x1b[0m ${m}`); bad.push(fix); };
const run = (c) => { try { return execSync(c, { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim(); } catch { return null; } };
const setup = os === 'win32'
  ? 'powershell -ExecutionPolicy Bypass -File scripts\\setup.ps1'
  : './scripts/setup.sh';

console.log('\nChecking your computer…');

const node = Number(process.versions.node.split('.')[0]);
node >= 20 ? ok(`Node ${process.versions.node}`) : fail(`Node ${process.versions.node} is too old`, 'Install Node 20 or newer from https://nodejs.org');

const cargo = run('cargo --version');
cargo ? ok(cargo) : fail('Rust is missing', `Run ${setup}  (or install from https://rustup.rs)`);

if (os === 'darwin') {
  run('xcode-select -p') ? ok('Xcode command line tools') : fail('Xcode command line tools are missing', 'Run: xcode-select --install');
} else if (os === 'linux') {
  run('pkg-config --exists webkit2gtk-4.1 && echo y') ? ok('WebKitGTK') : fail('WebKitGTK is missing', `Run ${setup}`);
} else if (os === 'win32') {
  const vs = run('"%ProgramFiles(x86)%\\Microsoft Visual Studio\\Installer\\vswhere.exe" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath');
  vs ? ok('C++ build tools') : fail('C++ build tools are missing', `Run ${setup}`);
}

existsSync('node_modules/@tauri-apps/cli') ? ok('npm packages') : fail('npm packages are missing', 'Run: npm install');

if (bad.length) {
  console.log('\nTo fix:');
  [...new Set(bad)].forEach((f) => console.log(`  → ${f}`));
  console.log('');
  process.exit(1);
}
console.log('\nAll good.\n');
