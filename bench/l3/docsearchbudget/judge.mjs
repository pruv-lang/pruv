import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [source, ...runners] = process.argv.slice(2);
const program = readFileSync(source, 'utf8').replace(/^import .*\n/gm, '');
const selection = program.split('\n').find(line =>
  line.includes('picked.length < maxHits && used + candidate.chars <= args.budgetChars'));
assert(selection);
assert.equal(program.split(selection).length, 2);
const adapted = program.replace(selection, [
  '    if (!(picked.length < maxHits)) { skipped += 1; continue; }',
  '    const next = project(used, candidate.chars);',
  '    if (next <= args.budgetChars) { picked.push(candidate); used = next; } else skipped += 1;',
].join('\n'));

function compile(body) {
  return new Function('parentPort', 'readIndex', 'readChunkHeads', 'readChunks', 'scoreIndex',
    'project', stripTypeScriptTypes(body));
}

function project(used, chars, native) {
  if (!Number.isSafeInteger(used) || !Number.isSafeInteger(chars) ||
      used < 0 || chars < 0 || chars > Number.MAX_SAFE_INTEGER - used) {
    return used + chars;
  }
  return native(used, chars);
}

const original = compile(program);
const port = compile(adapted);
const hit = (n, chars, score, { ocr, absent = false } = {}) => ({
  head: { n, chars }, score,
  chunk: absent ? undefined : { n, chars, loc: { page: n + 1 }, text: `chunk ${n} 한🙂`, ocr },
});
const target = (...cells) => ({ cells });
const scenario = (budgetChars, archives, options = {}) => ({ budgetChars, archives, ...options });

async function exercise(worker, fixture, native) {
  const targets = fixture.archives.map((_, i) => ({
    ref: { root: 'synthetic', id: `doc-${i}` }, dir: String(i),
  }));
  const readLog = [];
  let receive, sent;
  const parentPort = {
    on(event, handler) { assert.equal(event, 'message'); receive = handler; },
    postMessage: reply => sent(reply),
  };
  worker(parentPort, async dir => {
    readLog.push(['index', dir]);
    const archive = fixture.archives[dir];
    if (archive.unreadable) throw new Error('synthetic index unavailable');
    return archive.cells.map((cell, i) => [i, cell.score]);
  }, async dir => {
    readLog.push(['heads', dir]);
    return fixture.archives[dir].cells.map(cell => cell.head);
  }, async (dir, from, to) => {
    readLog.push(['chunks', dir, from, to]);
    assert.equal(from, to);
    const cell = fixture.archives[dir].cells.find(item => item.head?.n === from);
    return cell?.chunk ? [cell.chunk] : [];
  }, (index, query) => {
    assert.equal(query, 'synthetic');
    return index;
  }, (used, chars) => project(used, chars, native));
  const { archives, ...args } = fixture;
  const result = await new Promise(resolve => {
    sent = resolve;
    receive({ id: 1, op: 'search', args: { ...args, targets, query: 'synthetic' } });
  });
  assert.equal(result.ok, true, result.error);
  return { result, readLog };
}

const fitting = [target(hit(0, 6, 1.1254, { ocr: { language: 'en' } }))];
const tied = [target(hit(7, 2, 1), hit(3, 2, 1)), target(hit(0, 2, 1))];
const fixed = [
  scenario(6, fitting),
  scenario(5, fitting),
  scenario(4, [target(hit(0, 7, 3), hit(1, 4, 2), hit(2, 1, 1))]),
  scenario(8, tied),
  scenario(6, tied, { maxHits: 1 }),
  scenario(6, tied, { maxHits: 0 }),
  scenario(0, [target(hit(0, 0, 1), hit(1, 0, 1))]),
  scenario(8, [{ unreadable: true, cells: [] }, ...fitting]),
  scenario(6, [target(hit(0, 6, 2, { absent: true }), hit(1, 1, 1))]),
  scenario(8, [target(hit(0, 4, 0), hit(1, 4, 0.25), hit(2, 4, 0.5), { score: 1 })], { minScore: 0.5 }),
  scenario(2, [target(hit(0, 0.5, 2), hit(1, 1, 1))]),
  scenario(2, [target(hit(0, -1, 2), hit(1, 3, 1))]),
  scenario(Number.MAX_SAFE_INTEGER, [target(hit(0, Number.MAX_SAFE_INTEGER - 1, 2), hit(1, 1, 1))]),
  scenario(2 ** 53, [target(hit(0, Number.MAX_SAFE_INTEGER, 2), hit(1, 1, 1))]),
  scenario(0, [target(hit(0, 4, 2), hit(1, 0, 1))], { maxHits: NaN }),
];
const fixedExpected = await Promise.all(fixed.map(test => exercise(original, test)));
const values = fixedExpected.map(({ result }) => result.value);
assert.equal(values[0].hits[0].score, 1.125);
assert.deepEqual(values[0].hits[0].ocr, { language: 'en' });
assert.equal(values[1].usedChars, 0);
assert.deepEqual(values[2].hits.map(({ n }) => n), [1]);
assert.deepEqual(values[3].hits.map(({ n, ref }) => [ref.id, n]), [['doc-0', 3], ['doc-0', 7], ['doc-1', 0]]);
assert.equal(values[4].hits.length, 1);
assert.equal(values[5].hits.length, 0);
assert.equal(values[6].hits.length, 2);
assert.deepEqual(values[7].missingRefs, [{ root: 'synthetic', id: 'doc-0' }]);
assert.deepEqual([values[8].hits, values[8].matched, values[8].skipped, values[8].usedChars], [[], 2, 1, 6]);
assert.equal(values[13].usedChars, 2 ** 53);
await exercise(port, fixed[5], () => assert.fail('called native below a zero hit cap'));
await exercise(port, fixed[14], () => assert.fail('called native for a NaN hit cap'));

const sum = (a, b) => a + b;
const mutants = [
  ['stop at first oversize', adapted.replace('else skipped += 1;', 'else { skipped += 1; break; }')],
  ['charge a rejection', adapted.replace('else skipped += 1;', 'else { skipped += 1; used = next; }')],
  ['reject equality', adapted.replace('next <= args.budgetChars', 'next < args.budgetChars')],
  ['charge only materialized hits', adapted.replace(
    'return { hits, matched:', 'used = hits.reduce((total, hit) => total + hit.chars, 0);\n  return { hits, matched:')],
];
for (const [name, body] of mutants) {
  assert.notEqual(body, adapted, name);
  const mutated = compile(body);
  const result = await Promise.all(fixed.map(test => exercise(mutated, test, sum)));
  assert.notDeepEqual(result, fixedExpected, name);
}
const forbidden = () => assert.fail('called native outside the exact unsigned lane');
assert.equal(project(0.5, 1, forbidden), 1.5);
assert.equal(project(0, -1, forbidden), -1);
assert.equal(project(Number.MAX_SAFE_INTEGER, 1, forbidden), 2 ** 53);

const seed = 0x414b5901;
let state = seed;
function pick(bound) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % bound;
}
const seeded = Array.from({ length: 20000 }, () => {
  const archives = Array.from({ length: 1 + pick(4) }, () => ({
    unreadable: pick(15) === 0,
    cells: Array.from({ length: pick(7) }, (_, n) => hit(n, pick(13), pick(8) / 3, {
      absent: pick(10) === 0,
      ocr: pick(4) === 0 ? { language: 'en' } : undefined,
    })).reverse(),
  }));
  return scenario(pick(32), archives, { maxHits: pick(7) || undefined, minScore: pick(4) / 3 });
});

const cases = [...fixed, ...seeded];
const expected = [];
const pairs = new Map();
for (const [index, test] of cases.entries()) {
  expected.push(index < fixed.length ? fixedExpected[index] : await exercise(original, test));
  const result = await exercise(port, test, (used, chars) => {
    pairs.set(`${used} ${chars}`, sum(used, chars));
    return sum(used, chars);
  });
  assert.deepEqual(result, expected[index], `adapter case ${index}`);
}

const input = [...pairs.keys()].join('\n') + '\n';
for (const [lane, runner] of runners.entries()) {
  const output = execFileSync(runner, { input, encoding: 'utf8' }).trimEnd().split('\n');
  assert.deepEqual(output, [...pairs.values()].map(String), `scalar lane ${lane}`);
  const outputs = new Map([...pairs.keys()].map((key, index) => [key, Number(output[index])]));
  for (const [index, test] of cases.entries()) {
    const result = await exercise(port, test, (used, chars) => {
      const key = `${used} ${chars}`;
      assert(outputs.has(key), `unexpected projection ${key} (case ${index})`);
      return outputs.get(key);
    });
    assert.deepEqual(result, expected[index], `lane ${lane} case ${index}`);
  }
}
console.log(`AKY seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=${seeded.length} scalar_pairs=${pairs.size} lanes=${runners.length} mutants=4/4`);
