// Renders the tray icon layers to 128px PNGs: node scripts/render-tray-icons.mjs
// Needs Chrome or Edge; set CHROME to override the lookup.
import { execFileSync, execSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const chrome = [
  process.env.CHROME,
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
].find((path) => path && existsSync(path));
if (!chrome) throw new Error('No Chrome found; set CHROME to its path');

// The tracking base is the app mark itself, so the two cannot drift apart.
const layers = {
  tracking: 'public/favicon.svg',
  paused: 'backend/icons/tray/paused.svg',
  'badge-listening': 'backend/icons/tray/badge-listening.svg',
  'badge-attention': 'backend/icons/tray/badge-attention.svg',
};

const work = mkdtempSync(join(tmpdir(), 'tray-icons-'));
try {
  for (const [name, source] of Object.entries(layers)) {
    const page = join(work, `${name}.html`);
    const shot = join(work, `${name}.png`);
    const svg = readFileSync(source, 'utf8').replace('<svg ', '<svg width="1024" height="1024" ');
    writeFileSync(page, `<body style="margin:0;background:transparent">${svg}`);
    execFileSync(chrome, ['--headless', '--disable-gpu', `--screenshot=${shot}`, '--window-size=1024,1024',
      '--default-background-color=00000000', pathToFileURL(page).href], { stdio: 'ignore' });
    execSync(`npx tauri icon "${shot}" -o "${join(work, name)}"`, { stdio: 'ignore' });
    copyFileSync(join(work, name, '128x128.png'), `backend/icons/tray/${name}.png`);
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
