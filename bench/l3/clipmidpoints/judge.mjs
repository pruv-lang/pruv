import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [copy, seedText, randomText] = process.argv.slice(2);
const commit = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
function pinned(path, digest) {
  const bytes = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'),
      'show', `${commit}:${path}`]);
  assert.equal(createHash('sha256').update(bytes).digest('hex'), digest, path);
  return bytes.toString('utf8').split('\n');
}

const boards = pinned('src/backend/requests/boards.ts', '75648d5a7f9253b0c956732b1864f6be3794e6b2bfe64c0ab6d02b0d873f6bd1');
const shared = pinned('src/shared/clip-frames.ts', '961dcff60ebd7cf45576ddb43eaed47fdf65981e6e23aeeb8a9fd3f533bb2581');
const body = boards.slice(159, 163).join('\n');
function build(cut) {
  return new Function('from', 'to', 'count', [
    boards[23], shared[4].replace(/^export /, ''), cut, 'return times;',
  ].join('\n'));
}
const oracle = build(body);
const bits = value => {
  const buffer = Buffer.alloc(8);
  buffer.writeDoubleBE(value);
  return buffer.toString('hex');
};
const fixed = [
  ['missing', 0, 80, undefined, [10, 30, 50, 70]],
  ['non-number', 0, 80, '2', [10, 30, 50, 70]],
  ['null', 0, 80, null, [10, 30, 50, 70]],
  ['NaN', 0, 80, NaN, [10, 30, 50, 70]],
  ['positive infinity', 0, 80, Infinity, [10, 30, 50, 70]],
  ['negative infinity', 0, 80, -Infinity, [10, 30, 50, 70]],
  ['fractional', 0, 12, 2.9, [3, 9]],
  ['negative', 0, 3, -4.8, [2]],
  ['zero', 0, 3, 0, [2]],
  ['over limit', 0, 16, 9, [1, 3, 5, 7, 9, 11, 13, 15]],
  ['enormous', 0, 16, Number.MAX_VALUE, [1, 3, 5, 7, 9, 11, 13, 15]],
  ['subnormal step', 0, Number.MIN_VALUE, 8, [0]],
  ['before half', 0, 1 - Number.EPSILON / 2, 1, [0]],
  ['half tie', 0, 1, 1, [1]],
  ['after half', 0, 1 + Number.EPSILON, 1, [1]],
  ['fractional endpoints', 0.375, 1.625, 2, [1]],
  ['end-adjacent duplicates', 0, 1, 8, [0, 1]],
  ['safe integer end', Number.MAX_SAFE_INTEGER - 1, Number.MAX_SAFE_INTEGER, 8,
    [Number.MAX_SAFE_INTEGER - 1, Number.MAX_SAFE_INTEGER]],
  ['negative zero', -0, 1, 2, [0, 1]],
];

let seed = Number(seedText) >>> 0;
function draw() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) / 2 ** 32;
}
const cases = fixed.slice();
for (let i = 0; i < Number(randomText); i++) {
  const scale = 2 ** Math.floor(draw() * 1075 - 1022);
  const from = i % 4 === 0 ? 0 : draw() * scale;
  const span = i % 4 === 1 ? Math.max(Number.MIN_VALUE, from * Number.EPSILON) : draw() * scale;
  const to = Math.min(from + span, Number.MAX_SAFE_INTEGER);
  assert.ok(from < to);
  const count = [undefined, null, '8', NaN, Infinity, -Infinity, Number.MAX_VALUE, -Number.MAX_VALUE,
    draw() * 16 - 4, draw() * 9][Math.floor(draw() * 10)];
  cases.push([`random-${i}`, from, to, count]);
}
const results = cases.map(([name, from, to, count, expected]) => {
  const cuts = oracle(from, to, count);
  if (expected) assert.deepEqual(cuts, expected, name);
  assert.ok(cuts.length >= 1 && cuts.length <= 8 && cuts.every((cut, i) =>
    Number.isSafeInteger(cut) && cut >= 0 && (i === 0 || cuts[i - 1] < cut)), name);
  const optional = typeof count === 'number' && Number.isFinite(count) ? bits(count) : '-';
  return { name, wire: `${bits(from)} ${bits(to)} ${optional}`, expected: cuts.join(' ') };
});

for (const [name, source] of [
  ['nearest-count', body.replace('Math.floor(count)', 'Math.round(count)')],
  ['left-edge', body.replace('index + 0.5', 'index')],
  ['no-dedup', body.replace('[...new Set(Array.from', 'Array.from').replace(')))];', '));')],
]) {
  assert.notEqual(source, body, name);
  const mutant = build(source);
  const kills = cases.filter(([, from, to, count], i) =>
    mutant(from, to, count).join(' ') !== results[i].expected);
  assert.ok(kills.length, name);
  console.error(`mutant ${name}: killed by ${kills[0][0]} (${kills.length} cases)`);
}
console.error(`oracle ${copy ? 'copy' : 'git'}: ${fixed.length} fixed + ${randomText} seeded, seed ${seedText}`);
console.log(JSON.stringify(results));
