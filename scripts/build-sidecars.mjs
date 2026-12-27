// Builds tt-hear and tt-mcp and puts them where `backend/tauri.sidecar.conf.json` expects them:
// backend/binaries/<name>-<target triple>[.exe].
// Usage: node scripts/build-sidecars.mjs [--target <triple>]
import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const NAMES = ['tt-hear', 'tt-mcp'];
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const { values } = parseArgs({ options: { target: { type: 'string' } } });

const read = (program, args) => execFileSync(program, args, { cwd: root, encoding: 'utf8' });

const triple = values.target ?? read('rustc', ['-vV']).match(/^host: (.+)$/m)[1].trim();
const targetArgs = values.target ? ['--target', values.target] : [];

const { target_directory } = JSON.parse(read('cargo', ['metadata', '--format-version', '1', '--no-deps']));
// A target folder of their own: in the app's one, cargo's build folder `release/build/tt-hear` sits where
// tauri-build 1.x (which takes `release/build` for the profile folder) replaces the sidecar, and it
// panics on macOS and Linux trying to delete that folder as a file.
const sidecarTarget = join(target_directory, 'sidecars');
const built = join(sidecarTarget, values.target ?? '', 'release');

// ort-sys 2.0.0-rc.12 puts DirectML.dll into build/{examples,deps}, which cargo does not create,
// and panics on the missing folder where symlinks are allowed (the CI runners).
if (triple.includes('windows')) {
  for (const folder of ['examples', 'deps']) mkdirSync(join(built, 'build', folder), { recursive: true });
}

const cargoArgs = ['build', '--release', '--target-dir', sidecarTarget, ...NAMES.flatMap((name) => ['-p', name])];
execFileSync('cargo', [...cargoArgs, ...targetArgs], { cwd: root, stdio: 'inherit' });

const binaries = join(root, 'backend', 'binaries');
const extension = triple.includes('windows') ? '.exe' : '';
mkdirSync(binaries, { recursive: true });
for (const name of NAMES) {
  const destination = join(binaries, `${name}-${triple}${extension}`);
  copyFileSync(join(built, `${name}${extension}`), destination);
  chmodSync(destination, 0o755);
  console.log(destination);
}
