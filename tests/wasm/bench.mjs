// WASMOUT speed table: splitText and shrinkPixels through the generated wasm glue vs the native Node-API bridge
// vs the TS reference ports (median of runs, ms per call). Build as for check.mjs first.
// Usage: node tests/wasm/bench.mjs [wasm out dir]
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const out = path.resolve(process.argv[2] ?? path.join(root, 'bridge/wasm/out'));
const load = async (name) => {
  const m = await import(pathToFileURL(path.join(out, `${name}.mjs`)).href);
  await m.init(readFileSync(path.join(out, `${name}.wasm`)));
  return m;
};
const st = await load('split_text');
const sh = await load('image_shrink');
const native = await import(pathToFileURL(path.join(root, 'bridge/node/index.mjs')).href);
const { splitText: ts } = await import(pathToFileURL(path.join(root, 'bench/l0/split_text.mjs')).href);
const { shrinkDecoded } = await import(pathToFileURL(path.join(root, 'bench/l0/image_shrink.mjs')).href);

function wasmSplitText(text, max) {
  const b = st.split_bounds(text, max);
  const r = [];
  for (let i = 0; i < b.length; i += 2) r.push(text.slice(Number(b[i]), Number(b[i + 1])));
  return r;
}
function median(f, runs) {
  f();
  const t = [];
  for (let i = 0; i < runs; i++) { const s = performance.now(); f(); t.push(performance.now() - s); }
  t.sort((a, b) => a - b);
  return runs % 2 ? t[runs >> 1] : (t[runs / 2 - 1] + t[runs / 2]) / 2;
}
const readme = readFileSync(path.join(root, 'README.md'), 'utf8').repeat(20);
const rows = [];
for (const [label, text, runs] of [['splitText README x20', readme, 50], ['splitText README x1000', readme.repeat(50), 9]]) {
  const r = { case: `${label} (${(text.length / 1e6).toFixed(2)} M units, max 4000)` };
  r.wasm = median(() => wasmSplitText(text, 4000), runs);
  r.native = median(() => native.splitText(text, 4000), runs);
  r.ts = median(() => ts(text, 4000), runs);
  rows.push(r);
}
const W = 4000, H = 3000, img = new Uint8Array(W * H * 4);
for (let i = 0; i < img.length; i++) img[i] = (Math.imul(i, 2654435761) >>> 24) & 255;
const r = { case: 'shrinkPixels 4000x3000 orientation 6' };
r.wasm = median(() => sh.shrink_pixels(img, W, H, 6), 7);
r.native = median(() => native.shrinkPixels(img, W, H, 6), 7);
r.ts = median(() => shrinkDecoded({ data: img, width: W, height: H }, 6), 7);
rows.push(r);
console.log('| case | wasm ms | native ms | TS ms | wasm / native | wasm / TS |');
console.log('|---|---:|---:|---:|---:|---:|');
for (const x of rows) {
  console.log(`| ${x.case} | ${x.wasm.toFixed(2)} | ${x.native.toFixed(2)} | ${x.ts.toFixed(2)} | ${(x.wasm / x.native).toFixed(2)} | ${(x.wasm / x.ts).toFixed(2)} |`);
}
