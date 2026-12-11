import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(process.argv[2], 'utf8');
const code = stripTypeScriptTypes(source)
  .replace(/^import .*;$/gm, '')
  .replace(/^export /gm, '');

function loadBoardPlay(program) {
  let nextToken = 0;
  const randomBytes = () => ({ toString: () => 'synthetic-' + ++nextToken });
  return new Function('randomBytes', program +
    '\nreturn {issueBoardPlay, findBoardPlay, touchBoardPlay};')(randomBytes);
}

const { issueBoardPlay, findBoardPlay, touchBoardPlay } = loadBoardPlay(code);
const synthetic = {
  deviceId: 'synthetic-device', keyHash: 'synthetic-hash', permission: 'read',
  registryEpoch: 7, cardId: 'synthetic-card', version: 11, variant: 'fixture',
};

function checkCaller() {
  const issuedAt = -1_500_000;
  const hard = issuedAt + 7_200_000;
  const { token, expiresAt } = issueBoardPlay(synthetic, issuedAt);
  assert.equal(expiresAt, issuedAt + 600_000);
  const initial = findBoardPlay(token, issuedAt);
  assert.deepEqual(initial, { ...synthetic, issuedAt, expiresAt });
  for (let now = issuedAt; now < hard; now += 599_999) {
    const item = findBoardPlay(token, now);
    assert.equal(item, initial);
    touchBoardPlay(item, now);
    assert.deepEqual(item, { ...synthetic, issuedAt, expiresAt: Math.min(now + 600_000, hard) });
  }
  assert.equal(findBoardPlay(token, hard - 1), initial);
  assert.equal(findBoardPlay(token, hard), undefined);
  assert.equal(findBoardPlay(token, hard - 1), undefined, 'lookup must delete the expired record');

  const idle = issueBoardPlay(synthetic, 0);
  assert.ok(findBoardPlay(idle.token, 599_999));
  assert.equal(findBoardPlay(idle.token, 600_000), undefined);
  assert.equal(findBoardPlay(idle.token, 599_999), undefined);
  console.error('caller: only expiresAt changes; repeated touches stop at hard cap; exact-expiry lookups delete');
}

function expiry(touch, issuedAt, now) {
  const item = { ...synthetic, issuedAt, expiresAt: -17 };
  touch(item, now);
  return item.expiresAt;
}

const limit = 8_640_000_000_000_000;
const fixed = [
  ['same_time', 100, 100],
  ['before_threshold', 100, 6_600_099],
  ['at_threshold', 100, 6_600_100],
  ['above_threshold', 100, 6_600_101],
  ['beyond_hard_expiry', 0, 8_000_000],
  ['clock_rollback', 100, -1_000_000],
  ['negative_dates', -7_000_000, -400_000],
  ['both_min', -limit, -limit],
  ['both_max', limit, limit],
  ['opposite_ends', -limit, limit],
  ['reverse_opposite_ends', limit, -limit],
  ['upper_cap_addition', limit - 7_000_000, limit],
  ['negative_crossing', -600_000, -1],
];

checkCaller();
const original = 'Math.min(now + BOARD_PLAY_MS, item.issuedAt + BOARD_PLAY_MAX_MS)';
assert.equal(code.split(original).length, 2);
const mutants = [
  ['uncapped_sliding', 'now + BOARD_PLAY_MS'],
  ['swapped_durations', 'Math.min(now + BOARD_PLAY_MAX_MS, item.issuedAt + BOARD_PLAY_MS)'],
  ['now_anchored_cap', 'Math.min(now + BOARD_PLAY_MS, now + BOARD_PLAY_MAX_MS)'],
];
for (const [name, replacement] of mutants) {
  const mutant = loadBoardPlay(code.replace(original, replacement)).touchBoardPlay;
  const witness = fixed.find(([, issuedAt, now]) =>
    expiry(mutant, issuedAt, now) !== expiry(touchBoardPlay, issuedAt, now));
  assert.ok(witness, name + ' survived');
  console.error(name + ': ' + witness[0]);
}

const seed = 0x414958;
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const date = () =>
  Number(((BigInt(next()) << 32n) | BigInt(next())) % (2n * BigInt(limit) + 1n) - BigInt(limit));
function writeCase(issuedAt, now) {
  process.stdout.write(issuedAt + ' ' + now + ' ' + expiry(touchBoardPlay, issuedAt, now) + '\n');
}
for (const [, issuedAt, now] of fixed) writeCase(issuedAt, now);
for (let i = 0; i < Number(process.argv[3] ?? 20_000); i++) {
  const issuedAt = date();
  const nearby = issuedAt + 6_600_000 + (next() % 21 - 10);
  const now = i % 4 === 0 ? Math.min(limit, nearby) : date();
  writeCase(issuedAt, now);
}
console.error('seed=0x' + seed.toString(16) + ' fixed=' + fixed.length);
