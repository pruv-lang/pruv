import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { maskByteOffset } from './adapter.mjs';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/desktop/browser/capture.ts';
const sha = 'ebb1641fbcd66b525b834e1709f06ec3b9a2d0572ecf1ff8b115d2c356c95c08';
const [copy, runner, seed, count] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, path)) : execFileSync('git', [
  '-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${pin}:${path}`
]);
assert.equal(createHash('sha256').update(blob).digest('hex'), sha);
const source = blob.toString('utf8').split('\n').slice(112, 131).join('\n');
assert.match(source, /^function maskPixels\(/);
const left = '(y * width + left) * 4';
const right = '(y * width + right) * 4';
assert.equal(source.split(left).length, 2);
assert.equal(source.split(right).length, 2);
const adapted = source.replace(left, 'offset(y, width, left)').replace(right, 'offset(y, width, right)');
const compile = source => new Function('nativeImage', 'captureUnavailable', 'offset',
  stripTypeScriptTypes(source) + '\nreturn maskPixels;');

function trace(factory, fixture, offset) {
  const { width, height, rects, cssWidth = width, cssHeight = height,
    factors = [1, 2, 1.5], short = 0 } = fixture;
  const events = [];
  const bitmap = Buffer.alloc(width * height * 4 - short);
  for (let i = 0; i < bitmap.length; i++) {
    bitmap[i] = (Math.floor(i / (width * 4)) * 19 + i % (width * 4) * 7) % 253 + 1;
  }
  bitmap.fill = function (value, start, end) {
    events.push(['fill', value, start, end]);
    return Buffer.prototype.fill.call(this, value, start, end);
  };
  const image = {
    getScaleFactors() { return factors; },
    getSize(scale) { events.push(['getSize', scale]); return { width, height }; },
    toBitmap(options) { events.push(['toBitmap', options]); return bitmap; },
  };
  const nativeImage = {
    createFromBitmap(bytes, options) {
      events.push(['createFromBitmap', options]);
      return { options, bytes: Buffer.from(bytes) };
    },
  };
  const mask = factory(nativeImage, () => new Error('capture unavailable'), offset);
  try {
    return { events, result: mask(image, rects, cssWidth, cssHeight) };
  } catch (error) {
    return { events, error: { name: error.name, message: error.message } };
  }
}

const rect = (left, top, right, bottom) => ({ left, top, right, bottom });
const cases = [
  { width: 9, height: 4, rects: [rect(3, 2, 6, 3)] },
  { width: 7, height: 1, rects: [rect(2, 0, 7, 1)] },
  { width: 9, height: 4, rects: [rect(-3, -2, 5, 3), rect(4, 1, 11, 5), rect(20, 0, 25, 2), rect(2, 10, 5, 14)] },
  { width: 12, height: 6, cssWidth: 8, cssHeight: 4, rects: [rect(2.4, 1.8, 4.6, 2.1)] },
  { width: 7, height: 2, short: 1, rects: [rect(1, 1, 2, 2)] },
  { width: 7, height: 2, cssWidth: 40, cssHeight: 2, rects: [rect(1, 1, 2, 2)] },
  { width: 4, height: 2, factors: [], rects: [] },
];
const fixed = cases.length;
const original = compile(source);
const patched = compile(adapted);

// Keep witness outcomes concrete as well as comparing all three substituted lanes.
assert.deepEqual(trace(original, cases[0]).events.filter(e => e[0] === 'fill'), [
  ['fill', 255, 44, 64], ['fill', 255, 80, 100], ['fill', 255, 116, 136],
]);
assert.deepEqual(trace(original, cases[1]).events[2], ['fill', 255, 4, 28]);
assert.deepEqual(trace(original, cases[3]).events[2], ['fill', 255, 56, 84]);
for (const fixture of cases.slice(4)) assert.equal(trace(original, fixture).error.message, 'capture unavailable');

const mutants = [
  ['height-pitch', source.replaceAll('y * width', 'y * height')],
  ['three-byte-pixel', source.replace(left, left.replace('* 4', '* 3')).replace(right, right.replace('* 4', '* 3'))],
  ['end-one-pixel-early', source.replace(right, '(y * width + right - 1) * 4')],
];
for (const [name, mutant] of mutants) {
  const changed = compile(mutant);
  assert(cases.slice(0, fixed).some(c => !same(trace(original, c), trace(changed, c))), name);
  console.error(`mutant killed: ${name}`);
}

function same(a, b) {
  try { assert.deepEqual(a, b); return true; }
  catch (error) { if (error.code === 'ERR_ASSERTION') return false; throw error; }
}

let state = Number(seed) >>> 0;
const random = limit => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * limit);
};
for (let i = 0; i < Number(count); i++) {
  const width = 2 + random(15);
  const height = 1 + random(10);
  const scale = [1, 1.25, 1.5, 2][random(4)];
  const cssWidth = width / scale;
  const cssHeight = height / scale;
  const left = (random(5 * width) - width) / (4 * scale);
  const top = (random(5 * height) - height) / (4 * scale);
  const shapes = [rect(left, top, left + random(4 * width) / (4 * scale), top + random(4 * height) / (4 * scale))];
  if (i % 3 === 0) shapes.push(rect(0, 0, cssWidth, cssHeight));
  cases.push({ width, height, cssWidth, cssHeight, rects: shapes });
}

const inputs = [];
const expect = cases.map((fixture, i) => {
  const expected = trace(original, fixture);
  const observed = trace(patched, fixture, (y, width, edge) =>
    maskByteOffset((...args) => {
      inputs.push(args);
      return (y * width + edge) * 4;
    }, y, width, edge));
  assert.deepEqual(observed, expected, `JS host trace ${i}`);
  return expected;
});
const hostCalls = inputs.length;
const maxSafe = Number.MAX_SAFE_INTEGER;
const safeWide = [1, maxSafe, 1];
const rejected = [
  [-1, 4, 1], [2, 4, -1], [1, 4.5, 3], [NaN, 4, 3], [Infinity, 4, 3],
  [1, 2 ** 53, 0], [maxSafe, maxSafe, 0], [2, maxSafe, 1], [-0, 4, -0],
];
for (const tuple of rejected) {
  const [y, width, edge] = tuple;
  assert(Object.is(maskByteOffset(() => assert.fail('fallback called core'), ...tuple),
    (y * width + edge) * 4), String(tuple));
}
let wideCalls = 0;
assert.equal(maskByteOffset(() => { wideCalls++; return 1n << 55n; }, ...safeWide), 2 ** 55);
assert.equal(wideCalls, 1);
inputs.push(safeWide, [1n, (1n << 62n) - 1n, 0n], [0n, (1n << 64n) - 1n, 0n]);
const payload = inputs.map(tuple => tuple.join(' ')).join('\n') + '\n';

if (runner) {
  for (const lane of ['hand', 'port']) {
    const results = execFileSync(runner, [lane], { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 })
      .trimEnd().split('\n');
    assert.equal(results.length, inputs.length);
    let cursor = 0;
    for (const [i, fixture] of cases.entries()) {
      assert.deepEqual(trace(patched, fixture, (y, width, edge) =>
        maskByteOffset((...args) => {
          assert.deepEqual(args, inputs[cursor], `endpoint ${cursor}`);
          return BigInt(results[cursor++]);
        }, y, width, edge)), expect[i], `${lane} host trace ${i}`);
    }
    assert.equal(cursor, hostCalls);
    for (; cursor < inputs.length; cursor++) {
      const [y, width, edge] = inputs[cursor].map(BigInt);
      assert.equal(BigInt(results[cursor]), (y * width + edge) * 4n, `${lane} wide tuple ${cursor}`);
    }
  }
}
console.error(`AKG ${copy ? 'copy' : 'git'} ${sha}; seed ${seed}; ${fixed} fixed + ${count} seeded host cases; ${hostCalls} endpoints; ${rejected.length} fallback and 3 wide tuples; lanes ${runner ? 'JS, hand, port' : 'JS'}`);
process.stdout.write(payload);
