import assert from 'node:assert/strict';
import { constants } from 'node:buffer';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [inputDir, outputDir, laneFile] = process.argv.slice(2);
const read = (name) => readFileSync(join(inputDir, name), 'utf8').split('\n');
const history = read('screen-ai-browser-history.ts');
const result = read('screen-ai-result.ts');
const wire = read('app-action-wire.ts');
const excerpt = (lines, first, last) => lines.slice(first - 1, last).join('\n');
const declaration = (line) => line.replace(/^export /, '');
const cap = 536_870_888;
const endExpression = 'Math.min(url.length, urlOffset + size)';
assert.ok(constants.MAX_STRING_LENGTH <= cap && cap + 2000 <= 0xffff_ffff);

const oracleChunk = excerpt(history, 41, 50);
assert.ok(oracleChunk.includes(endExpression));
const declarations = [
  history[17], declaration(wire[93]), declaration(wire[98]),
  ...[32, 38, 39, 40, 90, 91, 92, 93, 94].map((line) => declaration(result[line - 1])),
  excerpt(history, 29, 33),
  ...[excerpt(history, 60, 93), excerpt(history, 143, 163)].map(declaration),
].join('\n');

function host(shape, select, record, oracle = false) {
  const replacement = oracle
    ? `select(url.length, urlOffset, size, ${endExpression})`
    : 'select(url.length, urlOffset, size)';
  const endSite = shape.replace(endExpression, replacement);
  const traced = endSite.replace('bytes(data)', 'measure(end, size, data)');
  const call = runInNewContext(stripTypeScriptTypes(`${declarations}
${traced}
({ browserHistory, browserBookmarks, bytes })`), {
    select, TextEncoder,
    measure(end, size, data) {
      const count = call.bytes(data);
      record({ end, size, count });
      return count;
    },
    callerOf: (entry) => ({ target: { key: 'fixture' }, sessionId: entry.viewer, entry }),
    historySource: () => ({ async list(args) {
      record({ list: args });
      return { entries: current.present ? [current] : [] };
    } }),
    bookmarkSource: () => ({ async list() {
      record({ list: 'bookmark' });
      return current.present ? [current] : [];
    } }),
    isFailure: (value) => value?.ok === false,
    isWho: () => true,
    invalid: (name) => ({ ok: false, invalid: name }),
    sk: (key) => key,
    fail: (code, message) => ({ ok: false, code, message }),
    browserFailed: (error) => { throw error; },
  });
  let current;
  return (fixture) => {
    current = fixture;
    const args = { id: fixture.id, urlOffset: fixture.offset };
    return call[fixture.kind](args, undefined, fixture);
  };
}

const seed = 0x41a0_0a6a;
let random = seed;
function next(limit) {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return (random >>> 0) % limit;
}

const cases = [];
const historyKind = 'browserHistory';
const bookmarkKind = 'browserBookmarks';
function add(label, url, offset, id = 'sample', kind = historyKind, present = true) {
  cases.push({ label, url, offset, id, kind, present, viewer: 'fixture-viewer' });
}

for (const kind of [historyKind, bookmarkKind]) {
  for (const remaining of [1999, 2000, 2001]) {
    for (const offset of [0, 9]) add(`remaining-${remaining}`, 'a'.repeat(remaining + offset), offset, 'sample', kind);
  }
  add('offset-at-length', 'ab', 2, 'sample', kind);
  add('past-length', 'ab', 3, 'sample', kind);
  add('negative', 'ab', -1, 'sample', kind);
  add('fraction', 'ab', 0.5, 'sample', kind);
  add('omitted', 'ab', undefined, 'sample', kind);
  add('absent', 'ab', 0, 'sample', kind, false);
}
add('redacted-history', undefined, 0);
add('empty-url', '', 0);
add('escapes', '\r\n\t\u0000\\"'.repeat(400), 9);
add('non-ascii', '漢é'.repeat(1001), 1);
add('split-surrogate', 'a'.repeat(1999) + '😀b', 0);
add('size-floor', 'x'.repeat(2010), 0, 'i'.repeat(4000));
const ascii = 'x'.repeat(2000);
const overhead = Buffer.byteLength(JSON.stringify({ id: '', url: ascii, urlOffset: 0 }));
for (const budget of [3000, 3001]) add(`budget-${budget}`, ascii, 0, 'i'.repeat(budget - overhead));

const fixed = cases.length;
const alphabet = ['a', '漢', 'é', '😀', '\u0000', '"', '\\', '\t'];
for (let index = 0; index < 20_000; index++) {
  const text = alphabet[next(alphabet.length)] + alphabet[next(alphabet.length)];
  const url = text.repeat(next(1500)) + 'end';
  const offset = next(url.length + 3);
  const id = 'i'.repeat(1 + next(index % 47 === 0 ? 5000 : 21));
  add('seeded', url, offset, id, next(2) === 0 ? historyKind : bookmarkKind);
}

let row = 0;
let trace;
const rows = [];
const expected = [];
const collect = (event) => trace.push(event);

async function execute(call, fixture) {
  trace = [];
  return { result: await call(fixture), trace };
}

const original = host(oracleChunk, (length, offset, size, end) => {
  rows.push([length, offset, size]);
  expected.push(end);
  return end;
}, collect, true);
const reference = [];
let attempts = 0;
let serialized = 0;
for (const fixture of cases) {
  const value = await execute(original, fixture);
  reference.push(value);
  const measures = value.trace.filter(({ size }) => size !== undefined);
  attempts += measures.length;
  serialized += measures.reduce((sum, { count }) => sum + count, 0);
  if (fixture.label === 'budget-3000') {
    assert.deepEqual(measures.map(({ count }) => count), [3000]);
  }
  if (fixture.label === 'budget-3001') {
    assert.equal(measures[0].count, 3001);
    assert.equal(measures.length, 2);
  }
  if (fixture.label === 'split-surrogate') {
    assert.equal(value.result.data.url.charCodeAt(1999), 0xd83d);
    assert.equal(value.result.data.nextUrlOffset, 2000);
  }
  if (fixture.label === 'size-floor') {
    assert.deepEqual(measures.map(({ size }) => size), [2000, 1000, 500, 250, 125, 62]);
    assert.ok(measures.every(({ count }) => count > 3000));
  }
  if (['negative', 'fraction', 'past-length', 'absent', 'redacted-history'].includes(fixture.label)) {
    assert.equal(value.result.ok, false);
    assert.equal(measures.length, 0);
  }
}

if (laneFile) {
  const ends = readFileSync(laneFile, 'utf8').trimEnd().split('\n').map(Number);
  const lane = host(oracleChunk, (...args) => {
    assert.deepEqual(args, rows[row], `candidate ${row + 1}`);
    return ends[row++];
  }, collect);
  for (const [index, fixture] of cases.entries()) {
    assert.equal(JSON.stringify(await execute(lane, fixture)), JSON.stringify(reference[index]), fixture.label);
  }
  assert.equal(row, attempts);
  assert.deepEqual(ends.slice(0, attempts), expected);
  console.log(`PASS host replay: ${cases.length} complete objects and traces, ${attempts} attempts`);
} else {
  for (const [name, shape, selector] of [
    ['inclusive-end', oracleChunk, (length, offset, size) => Math.min(length, offset + size + 1)],
    ['stale-retry-end', oracleChunk, (length, offset) => Math.min(length, offset + 2000)],
    ['strict-budget', oracleChunk.replace('bytes(data) <=', 'bytes(data) <'),
      (length, offset, size) => Math.min(length, offset + size)],
  ]) {
    const mutant = host(shape, selector, collect);
    let witness;
    for (const [index, fixture] of cases.slice(0, fixed).entries()) {
      if (JSON.stringify(await execute(mutant, fixture)) !== JSON.stringify(reference[index])) {
        witness = fixture.label;
        break;
      }
    }
    assert.ok(witness, `mutant survived: ${name}`);
    console.log(`MUTANT ${name}: ${witness}`);
  }
  // Exercise the portable arithmetic ceiling without constructing an enormous host string.
  for (const values of [[cap, cap, 2000], [cap, cap - 2000, 1999], [cap, cap - 2000, 2000], [0, 0, 0]]) {
    rows.push(values);
    expected.push(Math.min(values[0], values[1] + values[2]));
  }
  writeFileSync(join(outputDir, 'input.txt'), rows.map((values) => values.join(' ')).join('\n') + '\n');
  writeFileSync(join(outputDir, 'expected.txt'), expected.join('\n') + '\n');
  console.log(`FIXTURES fixed=${fixed} seeded=20000 seed=0x${seed.toString(16)} attempts=${attempts} serialized_bytes=${serialized} scalar_only=4 V8_max=${constants.MAX_STRING_LENGTH}`);
}
