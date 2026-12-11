import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const commit = 'fc7754176';
const path = 'src/renderer/board-lair-capture.ts';
const sha256 = 'f81d4600e43bae4eff4d8d65c707e45a6632590c8efcc611fa19cf25ca29bdea';
const [copy, seed, count] = process.argv.slice(2);
const source = copy ? readFileSync(join(copy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(process.env.HOME, 'Projects/lair'),
    'show', `${commit}:${path}`]);
const actual = createHash('sha256').update(source).digest('hex');
if (actual !== sha256) throw Error(`Whole-file SHA-256 mismatch for ${path}: ${actual}`);
const lines = source.toString('utf8').split('\n');
const cut = (first, last) => lines.slice(first - 1, last).join('\n');
const extracted = [
  cut(12, 12), cut(137, 141),
  'function capture(document, window, region, image, out, context) {',
  cut(187, 192), cut(385, 386), cut(391, 392),
  'return area;', '}',
].join('\n');

const zero = Array(14).fill(0);
const bytes = new DataView(new ArrayBuffer(8));
function wire(tag, numbers) {
  return [tag, ...numbers.map(value => {
    bytes.setFloat64(0, value);
    return bytes.getBigUint64(0).toString(16).padStart(16, '0');
  })].join(' ');
}

function oracle(code) {
  const capture = new Function(stripTypeScriptTypes(code) + "\nreturn capture;")();
  return ([width, height, dpr, present, x, y, w, h, naturalWidth]) => {
    const image = { naturalWidth };
    let draws = 0;
    let draw;
    const context = { drawImage(...args) {
      if (++draws !== 1 || args.length !== 9 || args[0] !== image) throw Error('Unexpected drawImage call');
      draw = args.slice(1);
    } };
    const writes = [];
    const out = {};
    for (const key of ['width', 'height']) {
      let value;
      Object.defineProperty(out, key, {
        get: () => value,
        set: next => { writes.push(key); value = next; },
      });
    }
    const document = { documentElement: { clientWidth: width, clientHeight: height } };
    try {
      const area = capture(document, { devicePixelRatio: dpr },
        present ? { x, y, w, h } : undefined, image, out, context);
      if (draws !== 1 || writes.join(',') !== 'width,height') throw Error('Unexpected canvas trace');
      return wire('draw', [area.x, area.y, area.w, area.h, out.width, out.height, ...draw]);
    } catch (error) {
      if (error.message !== 'lair-capture-size') throw error;
      if (draws || writes.length) throw Error('Invalid viewport reached the canvas');
      return wire(error.message, zero);
    }
  };
}

const crop = (width, height, dpr, natural, x, y, w, h) => [width, height, dpr, 1, x, y, w, h, natural];
const full = (width, height, dpr, natural) => [width, height, dpr, 0, 0, 0, 0, 0, natural];
const fixed = [
  ['outside-clamp', crop(100, 80, 1, 100, 101, -1, 22, 0)],
  ['remaining-after-shift', crop(10, 10, 1, 10, 2.5, 3.5, 10, 9)],
  ['exact-right-bottom', crop(100, 80, 1, 100, 100, 80, 8, 8)],
  ['one-pixel', crop(1, 1, 1, 1, 12, 17, -3, 0)],
  ['empty-region', crop(100, 80, 1, 100, 0, 0, 0, 0)],
  ['absent-region', full(100, 80, 1, 100)],
  ['zero-width', full(0, 80, 2, 150)],
  ['zero-height', crop(100, 0, 2, 150, 5, 4, 3, 2)],
  ['zero-dpr', full(100, 80, 0, 100)],
  ['fractional-dpr', crop(100, 80, 1.25, 123, 3, 5, 3, 2)],
  ['half-output', crop(10, 10, 1, 10, 0, 0, 2.5, 3.5)],
  ['below-half-output', crop(10, 10, 1, 10, 0, 0, 2.4999999999999996, 3.4999999999999996)],
  ['side-cap', full(20_000, 10_000, 4, 16000)],
  ['large-dpr-cap', full(10_000, 20, 4, 16000)],
  ['minimum-output', crop(20_000, 1, 1, 16000, 1, 0, 1, 1)],
  ['sub-half-scale', crop(60_000, 1, 1, 16000, 1, 0, 1, 1)],
  ['zero-natural-width', crop(100, 80, 2, 0, 4, 6, 10, 8)],
  ['source-ratio', crop(100, 80, 2, 150, 4, 6, 10, 8)],
  ['negative-zero-origin', crop(100, 80, 1, 100, -0, -0, 5, 5)],
];

const evaluate = oracle(extracted);
const input = row => row.map(value => Object.is(value, -0) ? '-0' : String(value)).join(' ');
const mutantSpecs = [
  ['source-uses-output-scale', /image\.naturalWidth \/ width \|\| scale/, 'scale', 'source-ratio'],
  ['clamp-against-full-width', /width - x\)\)/, 'width))', 'remaining-after-shift'],
  ['floor-half-pixel-output', /Math\.round\(area\.w \* scale\)/, 'Math.floor(area.w * scale)', 'half-output'],
  ['drop-16000-side-cap', /Math\.min\(window\.devicePixelRatio \|\| 1, MAX_SIDE \/ Math\.max\(width, height\)\)/,
    '(window.devicePixelRatio || 1)', 'side-cap'],
  ['zero-natural-width-no-fallback', /image\.naturalWidth \/ width \|\| scale/, 'image.naturalWidth / width', 'zero-natural-width'],
  ['drop-one-pixel-floor', /Math\.max\(1, Math\.round\(area\.w \* scale\)\)/, 'Math.round(area.w * scale)', 'sub-half-scale'],
];

const mutants = mutantSpecs.map(([name, from, to, witness]) => {
  const matches = [...extracted.matchAll(new RegExp(from.source, 'g'))];
  if (matches.length !== 1) throw Error(`${name}: expected one source match, got ${matches.length}`);
  const row = fixed.find(([label]) => label === witness)[1];
  const changed = oracle(extracted.replace(from, to))(row);
  if (changed === evaluate(row)) throw Error(`${name} survived ${witness}`);
  return [name, witness];
});

for (const [name, tag, observations] of [
  ['outside-clamp', 'draw', [99, 0, 1, 1, 1, 1, 99, 0, 1, 1, 0, 0, 1, 1]],
  ['remaining-after-shift', 'draw', [2.5, 3.5, 7.5, 6.5, 8, 7, 2.5, 3.5, 7.5, 6.5, 0, 0, 8, 7]],
  ['source-ratio', 'draw', [4, 6, 10, 8, 20, 16, 6, 9, 15, 12, 0, 0, 20, 16]],
  ['zero-width', 'lair-capture-size', zero],
]) {
  if (evaluate(fixed.find(([label]) => label === name)[1]) !== wire(tag, observations)) {
    throw Error(`Pinned witness changed: ${name}`);
  }
}

let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return state;
}
function random(limit) {
  return Math.floor(next() / 0x100000000 * limit);
}

const generated = Array.from({ length: Number(count) }, (_, index) => {
  const kind = index % 5;
  let width = 1 + random(4096);
  let height = 1 + random(2160);
  if (kind === 1) width += 16_000 + random(40_000);
  if (kind === 2) height += 16_000 + random(40_000);
  if (kind === 3) {
    if (random(2)) width = 0;
    else height = 0;
  }
  if (kind === 4) {
    if (random(2)) width = 1;
    else height = 1;
  }
  const ratios = [0, 0.25, 0.75, 1, 1.125, 1.25, 1.5, 2, 3, 4];
  const dpr = ratios[random(ratios.length)];
  const scale = width && height ? Math.min(dpr || 1, 16000 / Math.max(width, height)) : 1;
  const raster = index % 13 === 0 ? 0 : Math.max(1, Math.round(width * scale) + random(15) - 7);
  const coordinate = edge => (random(edge * 12 + 25) - edge * 2 - 10) / 8;
  const extent = edge => (random(edge * 16 + 25) - 16) / 8;
  const row = random(4) ? crop(width, height, dpr, raster, coordinate(width), coordinate(height),
    extent(width), extent(height)) : full(width, height, dpr, raster);
  return [`seed-${index}`, row];
});
const cases = [...fixed, ...generated].map(([label, row]) => ({
  label, input: input(row), expected: evaluate(row),
}));
process.stdout.write(JSON.stringify({ cases, fixed: fixed.length, mutants }));
