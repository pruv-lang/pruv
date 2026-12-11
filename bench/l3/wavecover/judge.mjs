import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';

const SIDE = 300;
const SEED = 0x29a783eb;
const lines = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const side = lines[352];
const block = lines.slice(457, 464).join('\n');
assert.match(side, /WAVE_SIDE = 300/);
assert.match(block, /cover\.fill\(0\)/);

function oracle(body) {
  const run = new Function('channels', 'heights', 'cover', 'capture', `
    ${side}
    ${body}
      capture(cover);
      if (column + 1 === heights.length / channels.length) break;
    }
  `);
  return ({ channels, heights, dirty }) => {
    // This is the caller boundary: only Web Audio channels and producer heights enter.
    assert.ok(Number.isInteger(channels) && channels >= 1 && channels <= 32);
    assert.ok(heights.length && heights.length % channels === 0);
    assert.ok(heights.every(height => Number.isInteger(height) && height >= 0 && height <= SIDE));
    const output = [];
    run({ length: channels }, Uint16Array.from(heights),
        new Uint8Array(SIDE).fill(dirty), column => output.push(Buffer.from(column)));
    return output;
  };
}

function rowFirst({ channels, heights }) {
  return Array.from({ length: heights.length / channels }, (_, column) => {
    const result = Buffer.alloc(SIDE);
    for (let row = 0; row < SIDE; row++) {
      for (let channel = 0; channel < channels; channel++) {
        const height = heights[column * channels + channel];
        // Half-open center band, expressed without computing the oracle's top.
        const doubledOffset = 2 * row - SIDE + height + height % 2;
        if (doubledOffset >= 0 && doubledOffset < 2 * height) result[row]++;
      }
    }
    return result;
  });
}

const fixture = (name, channels, heights, dirty = 239) => ({ name, channels, heights, dirty });
const fixed = [
  fixture('single-all-edges', 1, [300, 0, 1, 2, 299]),
  fixture('different-neighbors', 3, [1, 2, 300, 299, 0, 1, 0, 2, 299]),
  fixture('equal-then-empty', 32, [...Array(32).fill(300), ...Array(32).fill(0)]),
  fixture('mixed-parities', 32, Array.from({ length: 64 }, (_, i) => (i * 31) % 301)),
];

function mutate(from, to) {
  assert.ok(block.includes(from), `missing mutant anchor: ${from}`);
  return oracle(block.replace(from, to));
}
const mutants = {
  'omitted-reset': mutate('cover.fill(0);', ''),
  'swapped-index': mutate('column * channels.length + channel',
    'channel * (heights.length / channels.length) + column'),
  'ceil-centering': mutate('Math.floor(', 'Math.ceil('),
  'inclusive-bottom': mutate('row < top + height', 'row <= top + height'),
};
for (const [name, mutant] of Object.entries(mutants)) {
  const witness = fixed.find(test => mutant(test).some((value, i) => !value.equals(rowFirst(test)[i])));
  assert.ok(witness, `surviving mutant: ${name}`);
  console.log(`mutant ${name}: ${witness.name}`);
}

let state = SEED;
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}

const seeded = Array.from({ length: 10_000 }, (_, i) => {
  const channels = random(32) + 1;
  const heights = Array.from({ length: 2 * channels }, () => random(SIDE + 1));
  return fixture(`seed-${i}`, channels, heights, random(256));
});
const tests = [...fixed, ...seeded];
const pinned = oracle(block);
const expected = [];
const input = [];
for (const test of tests) {
  const columns = pinned(test);
  assert.deepEqual(columns, rowFirst(test), test.name);
  expected.push(...columns.map(column => column.toString('hex')));
  input.push([test.dirty, test.channels, ...test.heights].join(' '));
}
console.log(`seed 0x${SEED.toString(16)}: ${expected.length} complete pinned JS / row-first columns`);

for (const lane of process.argv.slice(3)) {
  const run = spawnSync(lane, { input: input.join('\n') + '\n', encoding: 'utf8', maxBuffer: 32 << 20 });
  if (run.error || run.status !== 0) throw run.error ?? new Error(run.stderr);
  const actual = run.stdout.trimEnd().split('\n');
  assert.equal(actual.length, expected.length, lane);
  const mismatch = actual.findIndex((value, i) => value !== expected[i]);
  assert.equal(mismatch, -1, `${lane}: first different column at ${mismatch}`);
  console.log(`${lane}: ${actual.length} complete columns agree`);
}
