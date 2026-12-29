// Build vela-host.exe (release) and place it where Tauri expects the sidecar:
//   src-tauri/binaries/vela-host-<target-triple>.exe   (bundled next to Vela.exe)
//   target/debug/vela-host.exe                         (dev runs from target/debug)
// Run: npm run build:host

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const targetTriple = process.env.TAURI_ENV_TARGET_TRIPLE || 'x86_64-pc-windows-msvc';
const exeName = 'vela-host.exe';

function findCargo() {
  const home = process.env.CARGO_HOME || (process.env.USERPROFILE ? join(process.env.USERPROFILE, '.cargo') : '');
  const candidates = [
    process.env.CARGO,
    home ? join(home, 'bin', process.platform === 'win32' ? 'cargo.exe' : 'cargo') : null,
    'cargo',
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (candidate === 'cargo' || existsSync(candidate)) return candidate;
  }
  return 'cargo';
}

const cargo = findCargo();
console.log(`[build-host] cargo: ${cargo}`);
execFileSync(cargo, ['build', '--release', '-p', 'vela-host'], {
  cwd: root,
  stdio: 'inherit',
  env: { ...process.env, CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR || join(root, 'target') },
});

const built = join(root, 'target', 'release', exeName);
if (!existsSync(built)) {
  console.error(`[build-host] expected ${built} after the build`);
  process.exit(1);
}

const sidecarDir = join(root, 'src-tauri', 'binaries');
mkdirSync(sidecarDir, { recursive: true });
const sidecar = join(sidecarDir, `vela-host-${targetTriple}.exe`);
copyFileSync(built, sidecar);
console.log(`[build-host] sidecar: ${sidecar}`);

// Dev runs use target/debug/vela.exe and look for a sibling vela-host.exe.
const debugDir = join(root, 'target', 'debug');
if (existsSync(debugDir)) {
  copyFileSync(built, join(debugDir, exeName));
  console.log(`[build-host] dev copy: ${join(debugDir, exeName)}`);
}
