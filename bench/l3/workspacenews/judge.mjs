import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripTypeScriptTypes } from 'node:module';

const here = fileURLToPath(new URL('.', import.meta.url));
const commit = '351386e5da2f1772219758259002f02ea099e1b4';
const sha256 = 'a772474fcb74dd100d49d6f438e6326c2d33c64b2c8d0b8526f8e7c4d03570a1';
const sourcePath = 'src/renderer/projects.ts';
const [mode, lair] = process.argv.slice(2);
assert(process.argv.length === 4 && ['--lair', '--lair-copy'].includes(mode),
  'usage: node judge.mjs (--lair GIT_CHECKOUT | --lair-copy SOURCE_TREE)');

function run(bin, args, options = {}) {
  const result = spawnSync(bin, args, { maxBuffer: 32 * 1024 * 1024, ...options });
  if (result.error) throw result.error;
  assert.equal(result.status, 0, bin + ' failed: ' + result.stderr);
  return result.stdout;
}

const source = mode === '--lair'
  ? run('git', ['-C', lair, 'show', commit + ':' + sourcePath])
  : readFileSync(join(lair, sourcePath));
assert.equal(createHash('sha256').update(source).digest('hex'), sha256, 'full oracle file SHA-256');
const lines = source.toString('utf8').split('\n');
const declaration = lines.slice(339, 343).join('\n');
const callers = lines.slice(363, 366).join('\n');
assert(declaration.startsWith('function sumNews('));
assert(callers.startsWith('  const news = [...newsByWorkspace()];'));
const oracle = stripTypeScriptTypes(declaration + '\nexport function callerTotals(newsByWorkspace) {\n'
  + callers + '\n  return { chatsNews, projectsNews };\n}\nexport { sumNews };');
const { callerTotals, sumNews } = await import(
  'data:text/javascript;base64,' + Buffer.from(oracle).toString('base64'));

const maxRows = 65_536;
const maxCount = 137_438_953_471;
const fields = ['working', 'attention'];
const record = (working, attention) => ({ working, attention });
const add = (a, b) => record(a.working + b.working, a.attention + b.attention);
const zero = record(0, 0);
const workspaceMap = (counts, includeUnassigned = true) => new Map(counts.map(
  ([working, attention], i) => [i === 0 && includeUnassigned ? '' : 'project-' + i,
    record(working, attention)]));

const asymmetric = workspaceMap([[13, 2], [0, 9], [5, 0], [3, 4]]);
const fixed = [
  ['empty', new Map()],
  ['unassigned-only', workspaceMap([[2, 7]])],
  ['one-project', workspaceMap([[2, 7]], false)],
  ['duplicate-values', workspaceMap([[8, 1], [8, 1], [8, 1]])],
  ['orthogonal', workspaceMap([[20, 0], [0, 4]])],
  ['asymmetric-both', asymmetric],
  ['permutation', new Map([...asymmetric].reverse())],
  ['above-32-bit', workspaceMap([[1, 3], [2 ** 32, 2 ** 32 + 5], [2 ** 32 + 7, 0]])],
  ['exactness-bound', workspaceMap(Array.from({ length: maxRows }, () => [maxCount, maxCount]))],
];
assert.deepEqual(callerTotals(() => asymmetric), {
  chatsNews: record(21, 15), projectsNews: record(8, 13),
});
assert.deepEqual(callerTotals(() => fixed[6][1]), callerTotals(() => asymmetric));

const seed = 0x5a17c0de;
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function count() {
  switch (next() % 4) {
    case 0: return 0;
    case 1: return next() % 100;
    default: return (next() % 32) * (2 ** 32) + next();
  }
}
const randomCases = 20_000;
function* cases() {
  yield* fixed;
  for (let i = 0; i < randomCases; i++) {
    const len = next() % 65;
    const includeUnassigned = next() % 2 === 0;
    yield ['seeded-' + i, workspaceMap(Array.from({ length: len }, () => [count(), count()]),
      includeUnassigned)];
  }
}

const hand = join(here, 'hand/workspacenews.rs');
const cargoRustc = join(homedir(), '.cargo', 'bin', 'rustc');
const rustc = process.env.RUSTC || (existsSync(cargoRustc) ? cargoRustc : 'rustc');
const scratch = mkdtempSync(join(here, '.judge-'));
function build(name, impl) {
  const exe = join(scratch, name + (process.platform === 'win32' ? '.exe' : ''));
  run(rustc, ['--edition=2021', '-O', join(here, 'harness.rs'), '-o', exe], {
    env: { ...process.env, TMPDIR: scratch, TMP: scratch, TEMP: scratch, WORKSPACENEWS_IMPL: resolve(impl) },
  });
  return exe;
}

function encode(rows) {
  assert(rows.length <= maxRows);
  return [rows.length, ...rows.flatMap(row => fields.map(field => {
    const n = row[field];
    assert(Number.isSafeInteger(n) && n >= 0 && n <= maxCount);
    return n;
  }))].join(' ');
}
function query(exe, slices) {
  const payload = slices.map(encode).join('\n') + '\n';
  const output = run(exe, [], { input: payload, encoding: 'utf8' }).trimEnd().split('\n');
  assert.equal(output.length, slices.length);
  return output.map(line => {
    assert.match(line, /^\d+ \d+$/);
    const [working, attention] = line.split(' ').map(Number);
    assert(Number.isSafeInteger(working) && Number.isSafeInteger(attention));
    return record(working, attention);
  });
}
function select(map) {
  const rows = [...map];
  return [[...map.values()], rows.filter(([id]) => id !== '').map(([, row]) => row)];
}

function compare(exe, batch) {
  const inputs = [];
  const expectations = [];
  for (const [name, map] of batch) {
    const totals = callerTotals(() => map);
    for (const [index, rows] of select(map).entries()) {
      const caller = index === 0 ? 'chatsNews' : 'projectsNews';
      const mid = Math.floor(rows.length / 2);
      const left = rows.slice(0, mid);
      const right = rows.slice(mid);
      inputs.push(rows, left, right);
      expectations.push({ name, caller, full: totals[caller], left: sumNews(left), right: sumNews(right) });
    }
  }
  const actual = query(exe, inputs);
  for (const [i, expected] of expectations.entries()) {
    const [full, left, right] = actual.slice(3 * i, 3 * i + 3);
    const label = expected.name + '/' + expected.caller;
    assert.deepEqual(full, expected.full, label);
    assert.deepEqual(left, expected.left, label + '/left');
    assert.deepEqual(right, expected.right, label + '/right');
    assert.deepEqual(full, add(left, right), label + '/concatenation');
    if (inputs[3 * i].length === 0) assert.deepEqual(full, zero, label + '/empty');
    for (const value of [full, left, right]) {
      assert(value.working >= 0 && value.attention >= 0, label + '/nonnegative');
    }
  }
}

const updates = 'total.working += row.working;\n        total.attention += row.attention;';
const mutants = [
  ['dropped-last', 'for row in rows {', 'for row in rows.iter().take(rows.len().saturating_sub(1)) {'],
  ['overwrite', updates, 'total.working = row.working;\n        total.attention = row.attention;'],
  ['swapped-fields', updates, 'total.working += row.attention;\n        total.attention += row.working;'],
];

try {
  const exe = build('hand', hand);
  let batch = [];
  for (const fixture of cases()) {
    batch.push(fixture);
    if (batch.length === 128) {
      compare(exe, batch);
      batch = [];
    }
  }
  if (batch.length) compare(exe, batch);
  const handSource = readFileSync(hand, 'utf8');
  for (const [name, original, replacement] of mutants) {
    assert.equal(handSource.split(original).length, 2, name + ' mutation anchor');
    const impl = join(scratch, name + '.rs');
    writeFileSync(impl, handSource.replace(original, replacement));
    const actual = query(build(name, impl), select(asymmetric));
    const { chatsNews, projectsNews } = callerTotals(() => asymmetric);
    assert.notDeepEqual(actual[0], chatsNews, name + '/chatsNews survived');
    assert.notDeepEqual(actual[1], projectsNews, name + '/projectsNews survived');
    console.log(name + ' killed on both callers: ' + JSON.stringify(actual));
  }
  console.log(`${mode}: ${randomCases} seeded maps (seed 0x${seed.toString(16)}), ${fixed.length} fixed maps, `
    + `${2 * (randomCases + fixed.length)} complete caller comparisons, 3 mutants killed`);
} finally {
  rmSync(scratch, { recursive: true });
}
