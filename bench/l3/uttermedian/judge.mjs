import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const revision = '1f721b8cbb1aa173a92073f4153a8ff3426b502e';
const sourcePath = 'src/renderer/voice-gate.ts';
const pinned = '4ca9c92104ef4f10bec2e4dab404480603d273b6df7e71211b7fb1b20d2b37c0';
const [mode, directory, seedArg, countArg] = process.argv.slice(2);
if (mode !== 'git' && mode !== 'copy') throw new Error('expected git or copy');
const source = mode === 'git'
  ? execFileSync('git', ['-C', directory, 'cat-file', 'blob', `${revision}:${sourcePath}`])
  : readFileSync(join(directory, sourcePath));
const digest = createHash('sha256').update(source).digest('hex');
if (digest !== pinned) throw new Error(`full ${sourcePath} hash ${digest}, expected ${pinned}`);
const fn = source.toString('utf8').split('\n').slice(51, 58).join('\n');
if (!fn.includes('export function medianLevel(')) throw new Error('missing pinned export');
const js = stripTypeScriptTypes(fn, { mode: 'strip' });
const { medianLevel } = await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);

const seed = Number(seedArg);
const count = Number(countArg);
if (!Number.isInteger(seed) || seed < 1 || seed > 0xffffffff
    || !Number.isSafeInteger(count) || count < 0) throw new Error('invalid fixture seed or count');

const ascending = Array.from({ length: 65 }, (_, index) => index * 0.125);
const descending = [...ascending].reverse();
const skipped = Array(4096).fill(1000);
const fixed = [
  ['upper-middle', [90, 9, 2, 7, 1], 1, 7],
  ['negative-from', [9, 2], -2, 9],
  ['at-end', [9, 2], 2, 0],
  ['past-end', [9, 2], 3, 0],
  ['empty', [], 0, 0],
  ['empty-negative', [], -99, 0],
  ['empty-past-end', [], 10, 0],
  ['singleton', [2.625], 0, 2.625],
  ['singleton-negative', [1.625], -1, 1.625],
  ['singleton-suffix', [100, 90, 0.625], 2, 0.625],
  ['skip-prefix', [100, 90, 4, 1, 2], 2, 2],
  ['odd-unsorted', [5, 2, 1], 0, 2],
  ['ties', [30, 3, 3, 1, 5, 1], 1, 3],
  ['all-equal', [0.25, 0.25, 0.25, 0.25], 0, 0.25],
  ['ascending', ascending, 1, 4.125],
  ['descending', descending, 1, 4.0],
  ['fractions', [0.125, 0.00001, 0.375, 0.3125], 0, 0.3125],
  ['long-prefix-short-suffix', [...skipped, 0.03125, 0.0625], skipped.length, 0.0625],
  ['long-prefix-singleton', [...skipped, 0.125], skipped.length, 0.125],
  ['minimum-safe-offset', [3, 1, 2], Number.MIN_SAFE_INTEGER, 2],
  ['maximum-safe-offset', [3, 1, 2], Number.MAX_SAFE_INTEGER, 0],
  ['signed-zero-ties', [0, -0], 0, -0],
  ['reverse-signed-zero-ties', [-0, 0], 0, 0],
  ['empty-signed-zero', [-0], 1, 0],
  ['finite-extremes', [Number.MAX_VALUE, 0, Number.MIN_VALUE], 0, Number.MIN_VALUE],
];

let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

function fixture(index) {
  const shape = next() % 16;
  const length = shape === 0 ? 512 + next() % 257 : next() % 81;
  let levels = Array.from({ length }, () => {
    if (shape <= 10) return (next() % 33) / 32;
    if (shape <= 13) return ((next() % 1024) + 1) * Number.MIN_VALUE;
    return (next() / 0x100000000) * Number.MAX_VALUE;
  });
  if (shape === 1) levels = levels.map((_, at) => at / 8);
  if (shape === 2) levels = levels.map((_, at) => (length - at) / 8);
  if (shape === 3) levels = levels.map(() => 0.625);
  if (shape === 4) levels = levels.map(value => value === 0 ? -0 : value);
  const offset = next() % (2 * length + 13) - Math.floor(length / 2) - 3;
  const from = shape === 0 ? length - 1 - next() % 4 : offset;
  return [`seed-${index}`, levels, from];
}

const word = new DataView(new ArrayBuffer(8));
function bits(value) {
  word.setFloat64(0, value);
  return word.getBigUint64(0).toString(16).padStart(16, '0');
}

function checkRank(name, original, from, result) {
  const start = Math.max(0, from);
  if (start >= original.length) {
    if (!Object.is(result, 0)) throw new Error(`${name}: empty suffix did not yield +0`);
    return;
  }
  const middle = Math.floor((original.length - start) / 2);
  let below = 0;
  for (let index = start; index < original.length; index++) {
    if (original[index] < result) below++;
  }
  let remaining = middle - below;
  for (let index = start; index < original.length; index++) {
    if (original[index] === result && remaining-- === 0) {
      if (Object.is(original[index], result)) return;
      break;
    }
  }
  throw new Error(`${name}: answer failed the stable upper-middle rank check`);
}

function row([name, original, from, witness]) {
  if (!Number.isSafeInteger(from) || original.length >= 2 ** 31
      || original.some(value => !Number.isFinite(value) || value < 0)) {
    throw new Error(`${name}: fixture outside the judged domain`);
  }
  const input = original.slice();
  const result = medianLevel(input, from);
  if (input.length !== original.length || input.some((value, at) => !Object.is(value, original[at]))) {
    throw new Error(`${name}: JS changed the input`);
  }
  if (witness !== undefined && !Object.is(result, witness)) {
    throw new Error(`${name}: expected ${bits(witness)}, got ${bits(result)}`);
  }
  checkRank(name, original, from, result);
  return `${name}\t${[from, ...original.map(bits)].join(' ')}\t${[bits(result), ...input.map(bits)].join(' ')}\n`;
}

process.stdout.write(`${JSON.stringify({ revision, sourcePath, digest, fixed: fixed.length, count, seed })}\n`);
for (const entry of fixed) process.stdout.write(row(entry));
for (let index = 0; index < count; index++) process.stdout.write(row(fixture(index)));
