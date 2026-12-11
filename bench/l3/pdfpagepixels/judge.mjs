import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import assert from 'node:assert/strict';

function load(source) {
  return new Function(stripTypeScriptTypes(source) + '\nreturn { painted, trimBackdrop };')();
}

const source = readFileSync(process.argv[2], 'utf8');
const oracle = load(source);
const IEEE = new DataView(new ArrayBuffer(8));
function bits(value) {
  IEEE.setFloat64(0, value);
  return IEEE.getBigUint64(0).toString(16).padStart(16, '0');
}

function observe(code, c) {
  const calls = [];
  const cropImage = {};
  const size = { width: c.width, height: c.height };
  const image = {
    isEmpty() { calls.push(['isEmpty']); return c.empty; },
    resize(opts) {
      calls.push(['resize', opts]);
      return {
        getSize() { calls.push(['resize.getSize']); return size; },
        toBitmap() { calls.push(['resize.toBitmap']); return c.pixels; },
      };
    },
    getScaleFactors() {
      calls.push(['getScaleFactors']);
      return c.scale === undefined ? [] : [c.scale, 4];
    },
    getSize(scale) { calls.push(['getSize', scale]); return size; },
    toBitmap(opts) { calls.push(['toBitmap', opts]); return c.pixels; },
    crop(rect) { calls.push(['crop', rect]); return cropImage; },
  };
  if (c.op === 'p') {
    const result = code.painted(image);
    assert.deepEqual(calls, c.empty ? [['isEmpty']] : [
      ['isEmpty'], ['resize', { width: 40, height: 50 }], ['resize.getSize'], ['resize.toBitmap'],
    ]);
    return result ? '1' : '0';
  }
  const result = code.trimBackdrop(image);
  const scale = c.scale || 1;
  assert.deepEqual(calls.slice(0, 3), [
    ['getScaleFactors'], ['getSize', scale], ['toBitmap', { scaleFactor: scale }],
  ]);
  if (result === image) {
    assert.equal(calls.length, 3);
    return 'keep';
  }
  assert.equal(result, cropImage);
  assert.equal(calls.length, 4);
  const [method, { x, y, width, height }] = calls[3];
  assert.equal(method, 'crop');
  return 'crop ' + [x, y, width, height].map(bits).join(' ');
}

function bitmap(width, height, background) {
  return Buffer.alloc(width * height * 4, background);
}

function rectangle(pixels, width, bounds, value, channel) {
  const [left, top, right, bottom] = bounds;
  for (let y = top; y <= bottom; y++) {
    for (let x = left; x <= right; x++) pixels[(y * width + x) * 4 + channel] = value;
  }
}

function p(label, changed, delta, channel = 0) {
  const pixels = bitmap(40, 50, 100);
  for (let n = 1; n <= changed; n++) pixels[n * 4 + channel] += delta;
  return { op: 'p', label, width: 40, height: 50, empty: false, pixels };
}

function t(label, width, height, area, scale, value = 125, channel = 2) {
  const pixels = bitmap(width, height, 100);
  if (area) rectangle(pixels, width, area, value, channel);
  return { op: 't', label, width, height, scale, pixels };
}

const crop = (x, y, width, height) => 'crop ' + [x, y, width, height].map(bits).join(' ');
const fullFrame = t('full-frame', 32, 32, [0, 0, 31, 31], 1);
fullFrame.pixels[2] = 100;
const fixed = [
  [p('fifty-nine', 59, 25), '0'],
  [p('sixty', 60, 25), '1'],
  [p('threshold-24', 60, 24), '0'],
  [p('alpha-only', 60, 100, 3), '0'],
  [p('dark-on-light-paint', 60, -25, 1), '1'],
  [{ ...p('empty-image', 60, 25), empty: true }, '0'],
  [{ ...p('zero-dimension', 60, 25), width: 0 }, '0'],
  [{ ...p('short-after-sixty', 60, 25), pixels: p('', 60, 25).pixels.subarray(0, 7999) }, '0'],
  [{ ...p('oversupply-paint', 59, 25), pixels: Buffer.concat([p('', 59, 25).pixels, Buffer.alloc(4, 250)]) }, '0'],
  [t('dip-upper-edge', 32, 32, [3, 5, 20, 24], 2), crop(1, 2, 10, 11)],
  [t('off-lines', 32, 32, [2, 2, 3, 3], 1), 'keep'],
  [t('row-only', 32, 32, [2, 8, 3, 8], 1), 'keep'],
  [fullFrame, 'keep'],
  [t('size-fifteen', 15, 16, [3, 3, 12, 12], 1), 'keep'],
  [t('size-sixteen', 16, 16, [3, 3, 12, 12], 1), crop(3, 3, 10, 10)],
  [t('dark-on-light-trim', 32, 32, [3, 5, 20, 24], 1.25, 75), crop(2, 4, 15, 16)],
  [t('absent-scale', 32, 32, [3, 5, 20, 24], undefined), crop(3, 5, 18, 20)],
  [t('zero-scale', 32, 32, [3, 5, 20, 24], 0), crop(3, 5, 18, 20)],
  [t('negative-zero-scale', 32, 32, [3, 5, 20, 24], -0), crop(3, 5, 18, 20)],
  [t('nan-scale', 32, 32, [3, 5, 20, 24], NaN), crop(3, 5, 18, 20)],
  [t('trim-threshold-24', 32, 32, [3, 5, 20, 24], 2, 124), 'keep'],
  [t('trim-alpha-only', 32, 32, [3, 5, 20, 24], 2, 250, 3), 'keep'],
  [{ ...t('trim-short', 32, 32, null, 1), pixels: Buffer.alloc(4095) }, 'keep'],
  [{ ...t('trim-oversupply', 32, 32, null, 1), pixels: Buffer.alloc(4100, 100) }, 'keep'],
];
for (const [c, expected] of fixed) assert.equal(observe(oracle, c), expected, c.label);

function mutate(name, pattern, replacement, expectedEdits) {
  let edits = 0;
  const changed = source.replace(pattern, (...args) => {
    edits++;
    return typeof replacement === 'function' ? replacement(...args) : replacement;
  });
  assert.equal(edits, expectedEdits, name);
  const mutant = load(changed);
  const witnesses = fixed.filter(([c, expected]) => observe(mutant, c) !== expected);
  assert(witnesses.length, `surviving mutant ${name}`);
  console.error(`JS mutant ${name}: killed by ${witnesses[0][0].label}`);
}

mutate('whole-image-bounds',
  /  for \(const y of rows\) \{[\s\S]*?(?=  if \(right < left)/g,
  `  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) if (isPage(x, y)) {
      left = Math.min(left, x); right = Math.max(right, x);
      top = Math.min(top, y); bottom = Math.max(bottom, y);
    }
  }
`, 1);
mutate('inclusive-color-threshold', /> 24/g, '>= 24', 6);
mutate('alpha-comparison', /pixels\[(index|offset) \+ 2\] - pixels\[2\]\) > 24/g,
  (_match, offset) => `pixels[${offset} + 2] - pixels[2]) > 24 || Math.abs(pixels[${offset} + 3] - pixels[3]) > 24`, 2);
mutate('truncate-upper-edge', /Math\.ceil/g, 'Math.trunc', 2);

let state = 235;
function next(max) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % max;
}

function seededPaint(index) {
  const width = next(47);
  const height = next(51);
  const base = 40 + next(170);
  const pixels = bitmap(width, height, base);
  const changed = Math.ceil(width * height * 0.03) + next(5) - 2;
  const channel = next(4);
  const delta = (23 + next(5)) * (next(2) ? 1 : -1);
  for (let n = 1; n <= changed && n < width * height; n++) pixels[n * 4 + channel] += delta;
  const bytes = index % 11 === 0 ? pixels.subarray(0, Math.max(0, pixels.length - 1))
    : index % 11 === 1 ? Buffer.concat([pixels, Buffer.from([255, 1, 255])]) : pixels;
  return { op: 'p', label: 'seeded', width, height, empty: index % 17 === 0, pixels: bytes };
}

function seededTrim(index) {
  const width = next(24) + 12;
  const height = next(23) + 12;
  const left = next(width);
  const top = next(height);
  const c = t('seeded', width, height, [left, top, left + next(width - left), top + next(height - top)],
    [undefined, 0, 0.75, 1, 1.25, 1.5, 2, 3][next(8)], [74, 75, 76, 124, 125, 126][next(6)], next(4));
  if (index % 11 === 0) c.pixels = c.pixels.subarray(0, c.pixels.length - 1);
  if (index % 11 === 1) c.pixels = Buffer.concat([c.pixels, Buffer.alloc(8, 250)]);
  return c;
}

function write(c) {
  const hex = c.pixels.length ? c.pixels.toString('hex') : '-';
  const input = c.op === 'p' ? `p ${+c.empty} ${c.width} ${c.height} ${hex}`
    : `t ${c.width} ${c.height} ${+(c.scale !== undefined)} ${bits(c.scale ?? 0)} ${hex}`;
  return `${c.label}\t${input}\t${observe(oracle, c)}\n`;
}

process.stdout.write(fixed.map(([c]) => write(c)).join(''));
for (let start = 0; start < 10_000; start += 100) {
  let output = '';
  for (let n = start; n < start + 100; n++) output += write(seededPaint(n)) + write(seededTrim(n));
  if (!process.stdout.write(output)) await new Promise(resolve => process.stdout.once('drain', resolve));
}
