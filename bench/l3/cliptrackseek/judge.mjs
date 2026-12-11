import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/renderer/board-video.ts';
const pin = '80dfd71fad1b6f75752fe44e97a26cab3ff2468e6a58f9aa92e6171397fe6fef';
const [mode, directory, seedArg, countArg] = process.argv.slice(2);
assert.ok(mode === 'git' || mode === 'copy');
const bytes = mode === 'git'
  ? execFileSync('git', ['-C', directory, 'cat-file', 'blob', `${revision}:${path}`])
  : readFileSync(join(directory, path));
assert.equal(createHash('sha256').update(bytes).digest('hex'), pin, path);
const source = bytes.toString('utf8');
const start = source.indexOf('  const seekTo = (clientX:');
const end = source.indexOf('\n  close.addEventListener', start);
assert.ok(start >= 0 && end > start);
const callback = new Function('v', 'durationMs', 'track', 'paintTime',
  stripTypeScriptTypes(source.slice(start, end)) + '\nreturn seekTo;');

function runCallback(x, left, width, duration, present = true) {
  const steps = [];
  let result;
  const video = present ? { set currentTime(value) { steps.push('write'); result = value; } } : null;
  const track = { getBoundingClientRect() { steps.push('read'); return { left, width }; } };
  callback({ video }, duration, track, () => steps.push('paint'))(x);
  if (!present || duration <= 0) {
    assert.deepEqual(steps, []);
    return;
  }
  assert.deepEqual(steps, ['read', 'write', 'paint']);
  assert.ok(Number.isFinite(result) && result >= 0);
  return result;
}

runCallback(1, 0, 2, 1000, false);
runCallback(1, 0, 2, 0);
runCallback(1, 0, 2, -0.5);

const word = new DataView(new ArrayBuffer(8));
function bits(value) {
  word.setFloat64(0, value);
  return word.getBigUint64(0).toString(16).padStart(16, '0');
}
function adjacentPositive(value, step) {
  word.setFloat64(0, value);
  word.setBigUint64(0, word.getBigUint64(0) + BigInt(step));
  return word.getFloat64(0);
}

const fixed = [
  ['negative-origin', [-5, -10, 20, 2000], 0.5],
  ['interior', [6, 2, 8, 2000], 1],
  ['before-track', [-1, 2, 8, 2000], 0],
  ['after-track', [12, 2, 8, 2000], 2],
  ['collapsed-width', [6, 2, 0, 2000], 0],
  ['negative-zero-width', [6, 2, -0, 2000], 0],
  ['negative-zero-fraction', [-0, 0, 1, 2000], 0],
  ['fractional-duration', [6, 2, 8, 1000.25], 0.500125],
  ['fractional-geometry', [2.25, 1.125, 3, 1500.125], undefined],
  ['left-endpoint', [1, 1, 1, 2000], 0],
  ['left-predecessor', [adjacentPositive(1, -1), 1, 1, 2000], 0],
  ['left-successor', [adjacentPositive(1, 1), 1, 1, 2000], Number.EPSILON * 2],
  ['right-endpoint', [2, 1, 1, 2000], 2],
  ['right-predecessor', [adjacentPositive(2, -1), 1, 1, 2000], adjacentPositive(2, -2)],
  ['right-successor', [adjacentPositive(2, 1), 1, 1, 2000], 2],
  ['operation-order', [0.625, 0, 1, Number.MIN_VALUE * 501], 0],
  ['scaled-negative-zero', [-Number.MIN_VALUE, 0, 2, 1000], 0],
  ['finite-extremes', [Number.MAX_VALUE, -Number.MAX_VALUE, Number.MIN_VALUE, Number.MAX_VALUE],
    Number.MAX_VALUE / 1000],
];

const seed = Number(seedArg);
const count = Number(countArg);
assert.ok(Number.isInteger(seed) && seed >= 1 && seed <= 0xffffffff);
assert.ok(Number.isSafeInteger(count) && count >= 0);
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function row(name, input, witness) {
  const [x, left, width, duration] = input;
  assert.ok(input.every(Number.isFinite) && width >= 0 && duration > 0);
  const result = runCallback(x, left, width, duration);
  if (witness !== undefined) assert.equal(result, witness, name);
  process.stdout.write(JSON.stringify([name, input.map(bits).join(' '), bits(result)]) + '\n');
}
process.stdout.write(JSON.stringify({ revision, path, pin, seed, count, fixed: fixed.length }) + '\n');
for (const entry of fixed) row(...entry);
for (let i = 0; i < count; i++) {
  const left = (next() % 200001 - 100000) / 113;
  const width = i % 11 === 0 ? 0 : (1 + next() % 100000) / 137;
  const x = left + width * ((next() % 15001 - 2500) / 10000);
  const duration = (1 + next()) / 127;
  row(`seed-${i}`, [x, left, width, duration]);
}
