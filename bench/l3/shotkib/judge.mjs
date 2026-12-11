import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const [seed, count, copy] = process.argv.slice(2);
function source(path, sha256) {
  const blob = copy ? readFileSync(join(copy, path)) : execFileSync(
    'git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${pin}:${path}`],
  );
  assert.equal(createHash('sha256').update(blob).digest('hex'), sha256);
  return blob.toString('utf8').split('\n');
}

const view = source('src/desktop/browser/task-tab-view.ts',
  'b5952e6734b9c01342ade651a09fed6ff83447f06a444c0677346ec29cc22e7b');
const limits = source('src/desktop/browser/read-limits.ts',
  'bbd5cb139dd39c918a09fa2b3e99768081b2803d11d6f7dd35fd83c0bfd4df6c');
const limit = limits[47].match(/^export const SHOT_BYTES = (.+);$/)?.[1];
assert.ok(limit);
const shotBytes = new Function(`return ${limit};`)();
assert.equal(shotBytes, 409600);
const operand = view[64].match(/size\.height, (.*), ''\),$/)?.[1];
assert.ok(operand);
const size = new Function('length', `const jpeg = { length }; return ${operand};`);

const loop = view[61];
const refusal = view[62];
assert.match(loop, /for .*toJPEG\(quality\)/);
assert.match(refusal, /jpeg\.length > SHOT_BYTES/);
const reply = new Function('current', 'SHOT_BYTES', 'base', 'engineText', 'RT', 'call', `
  let jpeg = {length: 0};
  ${loop}
  ${refusal}
  return { outcome: 'done', size: ${operand} };
`);

const cases = [];
function add(length, fixedExpected) {
  const units = size(length);
  if (fixedExpected !== undefined) assert.equal(units, fixedExpected);
  assert.ok(Number.isInteger(units) && units >= 0 && units <= 400);
  assert.ok(length <= 1024 * units);
  if (length === 0) assert.equal(units, 0);
  else assert.ok(units > 0 && 1024 * (units - 1) < length);
  cases.push([length, units]);
}

for (const [length, units] of [
  [0, 0], [1, 1], [999, 1], [1000, 1], [1001, 1], [1023, 1], [1024, 1], [1025, 2],
  [2047, 2], [2048, 2], [2049, 3], [shotBytes - 1023, 400], [shotBytes - 1, 400], [shotBytes, 400],
]) add(length, units);

const over = shotBytes + 1;
for (const [lengths, qualities, result] of [
  [[1025, 3, 1, 1], [80], { outcome: 'done', size: 2 }],
  [[over, shotBytes, 1, 1], [80, 60], { outcome: 'done', size: 400 }],
  [[over, over, over, 1024], [80, 60, 40, 25], { outcome: 'done', size: 1 }],
  [[over, over, over, over], [80, 60, 40, 25], { outcome: 'refused', text: 'too-big' }],
]) {
  const attempted = [];
  const current = { toJPEG(quality) {
    attempted.push(quality);
    return { length: lengths[attempted.length - 1] };
  } };
  const actual = reply(current, shotBytes, {}, text => text, { captureTooBig: 'too-big' }, {});
  assert.deepEqual(attempted, qualities);
  assert.deepEqual(actual, result);
  if (actual.outcome === 'done') add(lengths[attempted.length - 1], actual.size);
}
console.error('Host boundary: 4 matches (first fit, cap, final fit, final refusal without size)');

for (let length = 0; length <= shotBytes; length++) add(length);
let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state ^ (state >>> 16)) >>> 0;
}
for (let index = 0; index < Number(count); index++) {
  const boundary = (next() % (shotBytes / 1024 + 1)) * 1024;
  add(index % 2 === 0 ? next() % (shotBytes + 1) :
    Math.max(0, Math.min(shotBytes, boundary + next() % 5 - 2)));
}
console.log(JSON.stringify(cases));
