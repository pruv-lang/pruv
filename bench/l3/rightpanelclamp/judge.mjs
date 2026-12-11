import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const revision = 'bdec96293d22c7dbe69f647d5186e995d2643cc8';
const sourcePath = 'src/renderer/right-split.ts';
const expectedSha = '190f5af8d32282d328bfda87f9883cd5f5c877d32e3196cd6faaa25a37e9eef2';
const [mode, root, seed, generated] = process.argv.slice(2);
assert.ok(mode === 'git' || mode === 'copy', 'expected Git or copy source');
const blob = mode === 'git'
  ? execFileSync('git', ['-C', root, 'show', `${revision}:${sourcePath}`])
  : readFileSync(join(root, sourcePath));
const sha256 = createHash('sha256').update(blob).digest('hex');
assert.equal(sha256, expectedSha, `${mode} source SHA-256`);

const lines = blob.toString('utf8').split(/\r?\n/);
const constants = [9, 11, 12].map(index => lines[index]).join('\n');
const declaration = lines.slice(66, 74).join('\n');
assert.ok(declaration.startsWith('function clampWidth(width: number): number {'));
const js = declaration.replace('width: number): number', 'width)');
const clamp = new Function('width', 'area', 'ariaSyncing', `
  ${constants}
  const workspaceWidth = area;
  const window = { innerWidth: area };
  const document = {
    getElementById: () => ({ getBoundingClientRect: () => ({ width: area }) }),
  };
  ${js}
  return clampWidth(width);
`);

const bits = Buffer.allocUnsafe(8);
function encode(value) {
  bits.writeDoubleBE(value);
  return bits.toString('hex');
}

function fromBits(raw) {
  bits.writeBigUInt64BE(raw);
  return bits.readDoubleBE();
}

function adjacentPositive(value, step) {
  assert.ok(value > 0 && Number.isFinite(value));
  bits.writeDoubleBE(value);
  return fromBits(bits.readBigUInt64BE() + BigInt(step));
}

const cases = [];
function judge(name, width, area, expected) {
  assert.ok(Number.isFinite(width) && Number.isFinite(area) && area >= 0, name);
  const live = clamp(width, area, false);
  assert.equal(clamp(width, area, true), live, `${name}: cached geometry`);
  if (expected !== undefined) assert.equal(live, expected, name);
  cases.push([name, encode(width), encode(area), encode(live)]);
}

judge('zero-area', 1000, 0, 320);
judge('fractional-center-cap', 1000, 700.25, 340.25);
judge('floor-ratio-cap', 2000, 1301, 910);
judge('positive-half', 400.5, 1200, 401);
judge('positive-half-prev', adjacentPositive(400.5, -1), 1200, 400);
judge('positive-half-next', adjacentPositive(400.5, 1), 1200, 401);
judge('lower-bound-adjacent', adjacentPositive(320, -1), 1200, 320);
judge('negative-half', -400.5, 1200, 320);
judge('negative-huge', -Number.MAX_VALUE, 1200, 320);
judge('equal-upper-caps', 2000, 1200, 840);
judge('center-cap-at-min', 1000, 680, 320);
judge('center-cap-just-above-min', 1000, adjacentPositive(680, 1));
judge('zero-request', 0, 1200, 320);
judge('signed-zeros', -0, -0, 320);
judge('positive-subnormal', Number.MIN_VALUE, Number.MIN_VALUE, 320);
judge('bounds-max-safe-request', Number.MAX_SAFE_INTEGER, 1301, 910);
judge('max-safe-width-and-area', Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER, 6305039478318693);
judge('max-finite-width-and-area', Number.MAX_VALUE, Number.MAX_VALUE);
judge('largest-positive-half-tie', 4503599627370495.5, Number.MAX_VALUE, 4503599627370496);
const fixed = cases.length;

let state = Number(seed) >>> 0;
assert.notEqual(state, 0, 'xorshift32 needs a nonzero seed');
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

function randomFinite() {
  const raw = (BigInt(next()) << 32n) | BigInt(next());
  // Fold exponent 2047 into finite exponent 2046; retain every other encoding.
  return fromBits((raw & 0x7ff0000000000000n) === 0x7ff0000000000000n
    ? raw ^ 0x0010000000000000n
    : raw);
}

for (let i = 0; i < Number(generated); i++) {
  let width, area;
  switch (i % 5) {
    case 0:
      width = (next() % 20001 - 5000) / 8;
      area = (next() % 32001) / 8;
      break;
    case 1:
      width = adjacentPositive(320.5 + next() % 1600, next() % 3 - 1);
      area = 680 + (next() % 25601) / 8;
      break;
    case 2:
      width = Number.MAX_SAFE_INTEGER;
      area = 1200 + (next() % 20001 - 10000) / 32;
      break;
    case 3:
      width = randomFinite();
      area = Math.abs(randomFinite());
      break;
    case 4:
      width = next() % 4000 - 1000;
      area = adjacentPositive([680, 1198, 1200, 1301][next() % 4], next() % 3 - 1);
      break;
  }
  judge(`seeded-${i}`, width, area);
}
console.log(JSON.stringify({ revision, sourcePath, sha256, fixed, generated: cases.length - fixed, cases }));
