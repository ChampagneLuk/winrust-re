// Draws the icons of art.js and packs them: `node scripts/icons/make.mjs [sheet folder]`. No npm packages: Node and the Edge
// that Windows ships, headless (it renders the art's blur and clip filters), rasterise every size on a transparent canvas.
//   assets/icons/svg/<id>.svg, <id>-small.svg  the art, small = the 16-24 px version (the board's `sm`)
//   <program's folder>/app.ico                 our exes' icons, all sizes
//   assets/icons/<id>.ico                      what our UI draws itself (common/src/glass.rs includes them)
// With a folder argument it also writes contact sheets there, drawn from the packed frames.
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath, pathToFileURL } from 'node:url';

const require = createRequire(import.meta.url);
const { set, art } = require('./art.js');
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

const SMALL = 24; // the board: `const sm = px <= 24`
const APP_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]; // exe: 16 24 32 48 64 128 256, window: 16 20 24 32 40 48
const UI_SIZES = [16, 24, 32, 48, 64, 96]; // drawn by our UI: at most about 56 dip

// the program each icon is the exe icon of
const APPS = {
  app: '.', reshell: 'ReShell', topbar: 'plugins/topbar', explorer: 'plugins/rust-explorer', settings: 'plugins/rust-settings',
  search: 'plugins/rust-search', term: 'plugins/rust-term', photo: 'plugins/photoview', video: 'plugins/videoview',
  tm: 'plugins/rtaskmgr-win32', du: 'plugins/rs-du', dmap: 'plugins/winrust-disk', rsshell: 'plugins/rs-shell',
  purge: 'plugins/purge', debloat: 'plugins/debloat', calc: 'plugins/rs-calc', notepad: 'plugins/rs-notepad',
  regedit: 'plugins/rs-regedit', events: 'plugins/rs-events', devices: 'plugins/rs-devices', dm: 'plugins/rs-diskmgmt',
  compmgmt: 'plugins/rs-mmc',
};

// the icons embedded in an exe for drawing: every one named in common/src/glass.rs
const UI = [...fs.readFileSync(path.join(root, 'common/src/glass.rs'), 'utf8').matchAll(/assets\/icons\/(\w+)\.ico/g)].map((m) => m[1]);

const edge = [process.env['ProgramFiles(x86)'], process.env.ProgramFiles]
  .map((p) => path.join(p ?? '', 'Microsoft/Edge/Application/msedge.exe'))
  .find((p) => fs.existsSync(p));
if (!edge) throw new Error('Microsoft Edge not found');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'icons-'));

/** Runs a page in headless Edge; `flags` say what to take from it. */
function browse(html, flags) {
  const page = path.join(tmp, 'page.html');
  fs.writeFileSync(page, html);
  return execFileSync(edge, ['--headless=new', '--disable-gpu', `--user-data-dir=${path.join(tmp, 'profile')}`, '--no-first-run',
    '--virtual-time-budget=60000', ...flags, pathToFileURL(page).href], { encoding: 'utf8', maxBuffer: 1 << 29, stdio: ['ignore', 'pipe', 'ignore'] });
}

/** RGBA pixels to PNG. The canvas's own encoder packs for speed: choosing the filter per row and deflating hard makes these
 * pictures a third smaller, and they are all carried inside our exes. */
function encodePng(px, side) {
  const line = side * 4;
  const rows = (filters) => {
    const out = Buffer.alloc((line + 1) * side);
    for (let y = 0; y < side; y++) {
      let best;
      for (const f of filters) {
        const row = Buffer.alloc(line);
        let sum = 0;
        for (let x = 0; x < line; x++) {
          const i = y * line + x;
          const a = x >= 4 ? px[i - 4] : 0, b = y ? px[i - line] : 0, c = y && x >= 4 ? px[i - line - 4] : 0;
          const pa = Math.abs(b - c), pb = Math.abs(a - c), pc = Math.abs(a + b - 2 * c);
          const guess = f === 0 ? 0 : f === 1 ? a : f === 2 ? b : f === 3 ? (a + b) >> 1 : pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
          row[x] = px[i] - guess;
          sum += row[x] < 128 ? row[x] : 256 - row[x];
        }
        if (!best || sum < best.sum) best = { sum, f, row };
      }
      out[y * (line + 1)] = best.f;
      best.row.copy(out, y * (line + 1) + 1);
    }
    return zlib.deflateSync(out, { level: 9 });
  };
  const data = [[0, 1, 2, 3, 4], [0], [1], [2], [4]].map(rows).reduce((a, b) => (b.length < a.length ? b : a));
  const chunk = (type, body) => {
    const head = Buffer.alloc(8), tail = Buffer.alloc(4);
    head.writeUInt32BE(body.length);
    head.write(type, 4, 'latin1');
    tail.writeUInt32BE(zlib.crc32(Buffer.concat([head.subarray(4), body])));
    return Buffer.concat([head, body, tail]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(side, 0);
  ihdr.writeUInt32BE(side, 4);
  ihdr.set([8, 6], 8); // 8 bits per channel, RGBA
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', ihdr), chunk('IDAT', data), chunk('IEND', Buffer.alloc(0))]);
}

/** [{key, svg, px}] to {key: PNG buffer}. */
function rasterise(jobs) {
  const html = `<!doctype html><meta charset="utf-8"><pre id="out"></pre><script>
(async () => {
  const out = {};
  for (const j of ${JSON.stringify(jobs)}) {
    const img = new Image();
    img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(j.svg.replace('<svg ', '<svg width="' + j.px + '" height="' + j.px + '" '));
    await img.decode();
    const c = document.createElement('canvas');
    c.width = c.height = j.px;
    const g = c.getContext('2d', { willReadFrequently: true });
    g.drawImage(img, 0, 0, j.px, j.px);
    const d = g.getImageData(0, 0, j.px, j.px).data;
    let s = '';
    for (let i = 0; i < d.length; i += 32768) s += String.fromCharCode.apply(null, d.subarray(i, i + 32768));
    out[j.key] = btoa(s);
  }
  document.getElementById('out').textContent = '@@' + JSON.stringify(out) + '@@';
})();
</script>`;
  const m = browse(html, ['--dump-dom']).match(/@@(\{.*\})@@/s);
  if (!m) throw new Error('Edge gave no pictures');
  const raw = JSON.parse(m[1]);
  return Object.fromEntries(jobs.map((j) => [j.key, encodePng(Buffer.from(raw[j.key], 'base64'), j.px)]));
}

/** An .ico of PNG frames. */
function ico(frames) {
  const head = Buffer.alloc(6 + 16 * frames.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(frames.length, 4);
  let offset = head.length;
  frames.forEach(([px, png], i) => {
    const e = 6 + 16 * i;
    head.writeUInt8(px % 256, e);
    head.writeUInt8(px % 256, e + 1);
    head.writeUInt16LE(1, e + 4);
    head.writeUInt16LE(32, e + 6);
    head.writeUInt32LE(png.length, e + 8);
    head.writeUInt32LE(offset, e + 12);
    offset += png.length;
  });
  return Buffer.concat([head, ...frames.map(([, png]) => png)]);
}

const A = art();
const ids = set().map(([id]) => id);
const svgDir = path.join(root, 'assets/icons/svg');
fs.mkdirSync(svgDir, { recursive: true });
const svg = {};
for (const id of ids) {
  svg[id] = [A[id](false), A[id](true)];
  fs.writeFileSync(path.join(svgDir, `${id}.svg`), svg[id][0]);
  fs.writeFileSync(path.join(svgDir, `${id}-small.svg`), svg[id][1]);
}

const all = [...new Set([...APP_SIZES, ...UI_SIZES])];
const png = rasterise(ids.flatMap((id) => all.map((px) => ({ key: `${id}@${px}`, px, svg: svg[id][px <= SMALL ? 1 : 0] }))));
const pack = (id, sizes) => ico(sizes.map((px) => [px, png[`${id}@${px}`]]));

for (const [id, dir] of Object.entries(APPS)) fs.writeFileSync(path.join(root, dir, 'app.ico'), pack(id, APP_SIZES));
for (const f of fs.readdirSync(path.join(root, 'assets/icons'))) if (f.endsWith('.ico')) fs.rmSync(path.join(root, 'assets/icons', f));
for (const id of UI) fs.writeFileSync(path.join(root, 'assets/icons', `${id}.ico`), pack(id, UI_SIZES));
const bytes = UI.reduce((n, id) => n + fs.statSync(path.join(root, 'assets/icons', `${id}.ico`)).size, 0);
console.log(`${ids.length} drawings, ${Object.keys(APPS).length} app.ico, ${UI.length} embedded icons (${Math.round(bytes / 1024)} KB)`);

// contact sheets: every drawing at 256 / 48 / 32 / 24 / 16 on the board's two backgrounds, one sheet per background and half
const sheetDir = process.argv[2];
if (sheetDir) {
  fs.mkdirSync(sheetDir, { recursive: true });
  const names = Object.fromEntries(set().map(([id, name]) => [id, name]));
  const halves = { programs: ids.slice(0, 27), system: ids.slice(27) };
  for (const [half, list] of Object.entries(halves)) {
    for (const [mode, bg, ink] of [['dark', '#17181d', '#eceef4'], ['light', '#f3f3f3', '#1b1d23']]) {
      const cells = list.map((id) => `<div class="c"><div class="r">${[256, 48, 32, 24, 16]
        .map((px) => `<img width="${px}" height="${px}" src="data:image/png;base64,${png[`${id}@${px}`].toString('base64')}">`)
        .join('')}</div><span>${names[id]} (${id})</span></div>`).join('');
      const cols = 4, rows = Math.ceil(list.length / cols), w = cols * 460 + 24, h = rows * 292 + 24;
      browse(`<!doctype html><meta charset="utf-8"><style>body{margin:0;padding:12px;width:${w - 24}px;background:${bg};color:${ink};font:13px Segoe UI;display:grid;grid-template-columns:repeat(${cols},460px);grid-auto-rows:292px}.c{display:flex;flex-direction:column;align-items:center;gap:8px}.r{display:flex;align-items:flex-end;gap:12px;height:260px}img{display:block}</style>${cells}`,
        [`--screenshot=${path.join(sheetDir, `sheet-${half}-${mode}.png`)}`, `--window-size=${w},${h}`, '--hide-scrollbars', '--force-device-scale-factor=1']);
    }
  }
  console.log(`contact sheets in ${sheetDir}`);
}
fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
