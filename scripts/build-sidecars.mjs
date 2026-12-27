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
const built = join(target_directory, values.target ?? '', 'release');

// ort-sys 2.0.0-rc.12 puts DirectML.dll into build/{examples,deps}, which cargo does not create,
// and panics on the missing folder where symlinks are allowed (the CI runners).
if (triple.includes('windows')) {
  for (const folder of ['examples', 'deps']) mkdirSync(join(built, 'build', folder), { recursive: true });
}

execFileSync('cargo', ['build', '--release', ...NAMES.flatMap((name) => ['-p', name]), ...targetArgs], {
  cwd: root,
  stdio: 'inherit',
});

const binaries = join(root, 'backend', 'binaries');
const extension = triple.includes('windows') ? '.exe' : '';
mkdirSync(binaries, { recursive: true });
for (const name of NAMES) {
  const destination = join(binaries, `${name}-${triple}${extension}`);
  copyFileSync(join(built, `${name}${extension}`), destination);
  chmodSync(destination, 0o755);
  console.log(destination);
}
