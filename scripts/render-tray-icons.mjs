// Renders the tray icons to 128px PNGs: node scripts/render-tray-icons.mjs
// Needs Chrome or Edge; set CHROME to override the lookup.
import { execFileSync, execSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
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

// Each icon is one whole picture: the outline and colour say what transcription does, the symbol says
// whether time is tracked. Slot rules: backend/icons/tray/README.md.
const symbols = {
  tracking: (ink) => `<path d="M256 108A148 148 0 1 1 108 256" fill="none" stroke="${ink}" stroke-width="80" stroke-linecap="round"/>`
    + `<circle cx="256" cy="256" r="52" fill="${ink}"/>`,
  paused: (ink) => `<path d="M184 144V368M328 144V368" fill="none" stroke="${ink}" stroke-width="88" stroke-linecap="round"/>`,
};
const scaled = (svg, k) => `<g transform="translate(${256 * (1 - k)} ${256 * (1 - k)}) scale(${k})">${svg}</g>`;
const shapes = {
  '': (symbol, tracking) => `<rect width="512" height="512" rx="112" fill="${tracking === 'paused' ? '#6b7280' : '#2563eb'}"/>`
    + symbol('#fff'),
  '-listening': (symbol) => `<circle cx="256" cy="256" r="254" fill="#dc2626"/>` + scaled(symbol('#fff'), 0.82),
  '-problem': (symbol) => `<path d="M256 24L488 256L256 488L24 256Z" fill="#f59e0b" stroke="#f59e0b" stroke-width="44" stroke-linejoin="round"/>`
    + scaled(symbol('#451a03'), 0.7),
};
const icons = Object.entries(shapes).flatMap(([suffix, shape]) => Object.entries(symbols).map(([tracking, symbol]) =>
  [tracking + suffix, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">${shape(symbol, tracking)}</svg>`]));

const work = mkdtempSync(join(tmpdir(), 'tray-icons-'));
try {
  for (const [name, source] of icons) {
    const page = join(work, `${name}.html`);
    const shot = join(work, `${name}.png`);
    const svg = source.replace('<svg ', '<svg width="1024" height="1024" ');
    writeFileSync(page, `<body style="margin:0;background:transparent">${svg}`);
    execFileSync(chrome, ['--headless', '--disable-gpu', `--screenshot=${shot}`, '--window-size=1024,1024',
      '--default-background-color=00000000', pathToFileURL(page).href], { stdio: 'ignore' });
    execSync(`npx tauri icon "${shot}" -o "${join(work, name)}"`, { stdio: 'ignore' });
    copyFileSync(join(work, name, '128x128.png'), `backend/icons/tray/${name}.png`);
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
