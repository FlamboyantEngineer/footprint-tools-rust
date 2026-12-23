#!/usr/bin/env node
// Makes the pictures of the README in docs/images from the tools' own output:
//
//   scripts/build-web.sh && python3 scripts/package.py --pictures
//
// Needs Node 20 or later and Playwright with Chromium. The previewer is drawn in software, so no
// graphics card is needed.
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const web = join(root, 'dist/web');
const images = join(root, 'docs/images');
if (!process.env.FOOTPRINT_RELEASE_DIR) throw Error('Run python scripts/package.py --pictures');
const fptool = join(process.env.FOOTPRINT_RELEASE_DIR, process.platform === 'win32' ? 'fptool.exe' : 'fptool');

// Playwright from this repository, or installed globally.
const require = createRequire(import.meta.url);
const { chromium } = (() => {
  try {
    return require('playwright');
  } catch {
    const shell = process.platform === 'win32';
    return require(join(execFileSync('npm', ['root', '-g'], { shell }).toString().trim(), 'playwright'));
  }
})();

const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const server = createServer((request, response) => {
  const name = new URL(request.url, 'http://localhost').pathname.slice(1) || 'index.html';
  if (!readdirSync(web).includes(name)) return response.writeHead(404).end();
  response.writeHead(200, { 'content-type': types[extname(name)] ?? 'text/plain' });
  response.end(readFileSync(join(web, name)));
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const address = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({
  args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
});

/** The previewer's window with a spec open, as a PNG, or the part of it in `clip`. */
async function previewer(spec, { width, height, clip }) {
  const page = await browser.newPage({ viewport: { width, height } });
  page.on('pageerror', (error) => console.error(spec, error.message));
  await page.goto(`${address}/index.html?spec=${encodeURIComponent(spec)}`);
  await page.waitForSelector('#loading', { state: 'detached', timeout: 120_000 });
  await page.waitForTimeout(4000);
  const shot = await page.screenshot({ clip });
  await page.close();
  return shot;
}

/** Writes an HTML page's body as a WebP picture. */
async function picture(name, width, html) {
  const page = await browser.newPage({ viewport: { width, height: 200 }, deviceScaleFactor: 2 });
  await page.setContent(`<!DOCTYPE html><style>
    * { box-sizing: border-box; margin: 0; }
    body { background: #0a0a0a; color: #e5e5e5; font: 15px/1.4 "Liberation Sans", Arial, sans-serif; }
    small { color: #a3a3a3; font-size: 13px; }
    svg, img { display: block; }
  </style>${html}`);
  const png = await page.locator('body').screenshot();
  const webp = await page.evaluate(async (data) => {
    const image = new Image();
    image.src = data;
    await image.decode();
    const canvas = document.createElement('canvas');
    [canvas.width, canvas.height] = [image.width, image.height];
    canvas.getContext('2d').drawImage(image, 0, 0);
    return canvas.toDataURL('image/webp', 0.86).split(',')[1];
  }, `data:image/png;base64,${png.toString('base64')}`);
  await page.close();
  const file = join(images, `${name}.webp`);
  writeFileSync(file, Buffer.from(webp, 'base64'));
  console.log(`${file}: ${Math.round(statSync(file).size / 1024)} KB`);
}

/** The footprint drawing and the report that fptool writes for some arguments. */
function generate(...args) {
  const out = mkdtempSync(join(tmpdir(), 'fp-pictures-'));
  try {
    execFileSync(fptool, ['generate', ...args, '--pick', 'nom', '--format', 'svg,json', '--out', out], {
      cwd: root,
    });
    const files = readdirSync(out).sort();
    const read = (end) => files.filter((f) => f.endsWith(end)).map((f) => readFileSync(join(out, f), 'utf8'));
    return { svg: read('.svg'), json: read('.json').map((t) => JSON.parse(t)[0]) };
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
}

/** An SVG drawing at `scale` pixels per millimetre, without the empty strip below it. */
function scaled(svg, scale) {
  const [, x, y, w, h] = svg.match(/viewBox="(\S+) (\S+) (\S+) (\S+)"/).map(Number);
  return svg
    .replace(/viewBox="[^"]*"/, `viewBox="${x} ${y} ${w} ${h - 1.2}"`)
    .replace(/width="\d+" height="\d+"/, `width="${w * scale}" height="${(h - 1.2) * scale}"`);
}

const pictures = {
  async packages() {
    const parts = [
      ['SOIC-8, marked', 'SOIC-8', 'gull wing, two rows'],
      ['LQFP-48-7x7-0.5', 'LQFP-48', 'gull wing, four sides'],
      ['QFN-32, odd pinout', 'QFN-32', 'missing and joined pins'],
      ['BGA 12x12, depopulated', 'BGA-126', 'balls left out'],
      ['SOT-223', 'SOT-223', 'wide tab'],
      ['Resistor 1206', 'Resistor 1206', 'with its resistance code'],
      ['Capacitor 0603', 'Capacitor 0603', 'chip'],
      ['DPAK, custom pads', 'DPAK', 'custom pads'],
    ];
    // The 3D view is the right half of what the side panel leaves.
    const [width, height, side] = [1660, 700, 377];
    const half = (width - side) / 2;
    const clip = { x: width - half + 12, y: 120, width: half - 24, height: 560 };
    let cells = '';
    for (const [spec, title, note] of parts) {
      const shot = await previewer(spec, { width, height, clip });
      cells += `<figure><img width="${clip.width}" src="data:image/png;base64,${shot.toString('base64')}">
        <figcaption>${title}<br><small>${note}</small></figcaption></figure>`;
    }
    await picture('packages', 1280, `<style>
      body { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; padding: 12px; }
      figure { background: #171717; border-radius: 8px; overflow: hidden; }
      img { width: 100%; }
      figcaption { padding: 8px 14px 12px; }
    </style>${cells}`);
  },
  async 'land-pattern'() {
    const { svg } = generate('examples/specs/qfn-odd.toml');
    // The vias repeat the number of the pad they are in.
    const seen = new Set();
    const drawing = svg[0].replace(/<text [^>]*>([^<]*)<\/text>/g, (text, number) =>
      seen.has(number) ? '' : (seen.add(number), text),
    );
    const layers = [
      ['#c83434', 'Copper lands, with their numbers'],
      ['#cc7a7a', 'Solder paste, in windows on the exposed pad'],
      ['#3a7bd5', 'Solder mask opening (dashed)'],
      ['#000', 'Thermal vias'],
      ['#f2f2f2', 'Silkscreen, with the pin 1 dot and corner'],
      ['#c8a85a', 'Fabrication: the largest body'],
      ['#ff4fd8', 'Courtyard'],
    ];
    const legend = layers
      .map(([color, text]) => `<li><i style="background:${color}"></i>${text}</li>`)
      .join('');
    await picture('land-pattern', 860, `<style>
      body { display: flex; align-items: center; gap: 28px; padding: 12px; background: #001023; }
      h1 { font-size: 17px; }
      ul { list-style: none; padding: 0; margin-top: 14px; }
      li { display: flex; align-items: center; gap: 10px; margin: 7px 0; }
      i { width: 16px; height: 16px; border: 1px solid #555; border-radius: 3px; flex: none; }
    </style>${scaled(drawing, 58)}
    <div><h1>QFN-32</h1><small>pins 8 and 9 left out, 15 and 16 joined</small><ul>${legend}</ul></div>`);
  },
  async density() {
    const made = generate('--jedec', 'MS-012-AA', '--density', 'all');
    const levels = [
      ['M', 'A, most material', 'hand soldering, low density'],
      ['N', 'B, nominal', 'the default'],
      ['L', 'C, least material', 'high density'],
    ];
    const cells = levels.map(([suffix, title, note]) => {
      const at = made.json.findIndex((j) => j.ipc_name.endsWith(suffix));
      const land = made.json[at].lands[0].size.map((v) => `${Number(v.toFixed(3))}`).join(' x ');
      return `<figure>${scaled(made.svg[at], 36)}
        <figcaption>${title}<br><small>${note}<br>lands ${land} mm</small></figcaption></figure>`;
    });
    await picture('density', 1130, `<style>
      body { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; padding: 12px; align-items: stretch; }
      figure { background: #001023; border-radius: 8px; overflow: hidden; display: flex;
        flex-direction: column; align-items: center; }
      svg { margin: auto; }
      figcaption { width: 100%; background: #171717; padding: 8px 14px 12px; }
    </style>${cells.join('')}`);
  },
  async previewer() {
    const shot = await previewer('QFN-32, odd pinout', { width: 1800, height: 1064 });
    await picture('previewer', 900, `<img width="900" src="data:image/png;base64,${shot.toString('base64')}">`);
  },
};

mkdirSync(images, { recursive: true });
const only = process.argv.slice(2);
for (const [name, make] of Object.entries(pictures)) {
  if (only.length === 0 || only.includes(name)) await make();
}
await browser.close();
server.close();
