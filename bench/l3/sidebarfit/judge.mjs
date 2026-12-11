import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
function verified(path, expected) {
  const bytes = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
      'show', `fc7754176:${path}`]);
  if (createHash('sha256').update(bytes).digest('hex') !== expected) {
    throw new Error(`Whole-file hash mismatch: ${path}`);
  }
  return bytes.toString('utf8');
}
const lines = verified('src/renderer/pane-sets-sidebar.ts',
  '25b6c3576ecdae6a26409d032132cbb55c4657d62e1afb9d21eb2834e9107363').split('\n');
const source = [lines[29], lines[31], ...lines.slice(48, 60)].join('\n');
const compile = text => new Function(stripTypeScriptTypes(text) + '\nreturn fits;')();
const oracle = compile(source);

const mutations = [
  ['inclusive-overflow', [[' > avail', ' >= avail']]],
  ['no-half-pixel', [['avail - 0.5', 'avail']]],
  ['gap-after-leading-zero', [['const w of widths', 'const [index, w] of widths.entries()'],
    ['if (x === 0)', 'if (x === 0 && index === 0)']]],
  ['no-inter-chip-gap', [['const CHIP_GAP = 4;', 'const CHIP_GAP = 0;']]],
  ['regroup-comparison', [['x + CHIP_GAP + w >', 'x + (CHIP_GAP + w) >']]],
  ['regroup-accumulation', [['x += CHIP_GAP + w', 'x = x + CHIP_GAP + w']]],
];
const mutants = mutations.map(([name, edits]) => {
  let text = source;
  for (const [before, after] of edits) {
    if (text.split(before).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
    text = text.replace(before, after);
  }
  return { name, run: compile(text), kills: 0, first: null };
});

const binary = Buffer.alloc(8);
function bits(value) {
  binary.writeDoubleBE(value);
  return binary.toString('hex');
}
function adjacentPositive(value, offset) {
  binary.writeDoubleBE(value);
  binary.writeBigUInt64BE(binary.readBigUInt64BE() + BigInt(offset));
  return binary.readDoubleBE();
}

const cases = [];
function check(name, widths, available, want) {
  if (!(available > 0 && Number.isFinite(available))
      || !widths.every(width => width >= 0 && Number.isFinite(width))) {
    throw new Error(`${name}: invalid fixture`);
  }
  const result = oracle(widths, available);
  if (want !== undefined && result !== want) throw new Error(`${name}: expected ${want}, got ${result}`);
  for (const mutant of mutants) {
    if (mutant.run(widths, available) !== result) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: [available, ...widths].map(bits).join(' '), expected: String(Number(result)) });
}

const maxExact = 2 ** 53;
check('empty', [], 1, true);
check('singleton-oversized', [100], 1, true);
check('leading-zero', [0, 8], 8, true);
check('leading-signed-zeroes', [-0, 0, 8], 8, true);
check('two-at-edge', [10, 8], 22.5, true);
check('two-below-edge', [10, 8], adjacentPositive(22.5, -1), false);
check('two-reversed-at-edge', [8, 10], 22.5, true);
check('three-at-edge', [1, 2, 3], 14.5, true);
check('three-below-edge', [1, 2, 3], adjacentPositive(14.5, -1), false);
check('three-reversed-below-edge', [3, 2, 1], adjacentPositive(14.5, -1), false);
check('zeros-after-positive', [8, 0], 8, false);
check('zero-only', [0, -0, 0], Number.MIN_VALUE, true);
check('interior-zero-at-edge', [1, 0, 2], 11.5, true);
check('interior-zero-below-edge', [1, 0, 2], adjacentPositive(11.5, -1), false);
check('subnormal-is-positive', [Number.MIN_VALUE, 8], 8, false);
check('compare-rounds-left-to-right', [maxExact - 1, 2], maxExact + 4, false);
check('accumulation-rounds-gap-first', [maxExact - 1, 2, 0], maxExact + 8, true);
check('finite-widths-overflow', [Number.MAX_VALUE, Number.MAX_VALUE], Number.MAX_VALUE, false);
check('first-wrap-rejects-suffix', [10, 8, 0], 22.25, false);

let state = Number(seed) >>> 0;
function word() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state >>> 8;
}

const fixed = cases.length;
for (let i = 0; i < Number(count); i++) {
  const sets = i % 9 + 1;
  const widths = Array.from({ length: sets }, () => 28 + (word() % 2880) / 32);
  if (i % 3 !== 0) widths.push(38 + (word() % 640) / 32); // hidden-set control
  widths.push(24 + (word() % 320) / 32); // add control
  if (i % 13 === 0) widths[word() % widths.length] = i % 2 ? 0 : -0;
  if (i % 7 === 0) widths.reverse();

  // Coarse candidates and candidates straddling a half-pixel boundary.
  const nominal = widths.reduce((sum, width) => sum === 0 ? width : sum + (4 + width), 0);
  const edge = nominal + 0.5;
  const available = i % 5 === 0 ? 60 + (word() % 25_600) / 32
    : adjacentPositive(edge, (word() % 7) - 3);
  check(`seeded-${i}`, widths, available);
}

console.error(`oracle: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hashes 1/1`);
for (const { name, kills, first } of mutants) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${kills} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));
