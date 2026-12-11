import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [cardSource, memorySource, ...executables] = process.argv.slice(2);
const strip = code => stripTypeScriptTypes(code);
const card = readFileSync(cardSource, 'utf8').split('\n').slice(347, 395).join('\n');
const normalizeSource = readFileSync(memorySource, 'utf8').match(/^export function normalizeMemoryText\([\s\S]+?^}/m)[0];
const normalize = strip(normalizeSource.replace('export ', ''));
const condition = 'size + line.length + (lines.length ? 1 : 0) > 1800';
const carry = 'size += line.length + (lines.length ? 1 : 0);';
assert.ok(card.includes(condition) && card.includes(carry));
const candidate = card.replace('if (' + condition + ')',
  'const projected = project(size, line.length, lines.length);\n        if (projected > 1800)')
  .replace(carry, 'size = projected;');
const oldCount = new Function('size', 'line', 'lines', 'return ' + carry);
const dependencyNames = ['args', 'language', 'lastMemoryScan', 'pasteItemsOf',
  'MEMORY_PASTE_APPS', 'deps', 'wire', 'project', 'Buffer'];
const compile = body => new Function(strip(normalize +
  `\nfunction run(${dependencyNames.join(', ')}) {\n` +
  'switch ("request.migrate-memory-apply") {\n' + body + '\n}\n}') + '\nreturn run;')();

const row = { kind: 'row', id: 'scan', rowId: 'row' };
const paste = { kind: 'paste', app: 'claude', text: 'synthetic paste' };
const origin = { tool: 'codex', display: 'demo.txt' };
const hit = (key, text, from = origin) => ({ key, text, origin: from });
const pick = (key, fields = {}) => ({ key, ...fields });
const fixed = [];
const witness = (name, candidates, items, expected, options = {}) =>
  fixed.push({ name, candidates, items, expected, source: row, language: 'en', ...options });
const sized = length => 'x'.repeat(length - 'global · codex demo.txt -> '.length);
for (const length of [1799, 1800, 1801]) {
  witness(String(length), [hit('a', sized(length))], [pick('a')], length <= 1800 ? ['a'] : []);
  const first = sized(71);
  witness('joined-' + length, [hit('a', first), hit('b', sized(length - 72))],
    [pick('a'), pick('b')], length <= 1800 ? ['a', 'b'] : ['a']);
}
witness('oversize-first', [hit('a', sized(1801)), hit('b', 'short')], [pick('a'), pick('b')], []);
witness('overflow-then-short', [hit('a', sized(1700)), hit('b', sized(100)), hit('c', 'short')],
  [pick('a'), pick('b'), pick('c')], ['a']);
witness('edited-scopes-and-malformed', [hit('a', 'original'), hit('b', 'fallback', { app: 'claude' }),
  hit('c', 'unnamed', {}), hit('d', 'unknown project')], [null, 4, {}, { key: false },
  pick('missing'), pick('a', { scope: 'project', projectId: 'p', text: '  hello\n world\t 🧪 ', confirmSensitive: false }),
  pick('b', { scope: 'global', projectId: 'p', text: '\n\t', confirmSensitive: true }),
  pick('c', { scope: 'project', confirmSensitive: 1 }), pick('d', { scope: 'project', projectId: 'ghost' })],
  ['a', 'b', 'c', 'd'], { language: 'ko' });
witness('non-bmp', [hit('a', '🧪'.repeat(800)), hit('b', 'short')], [pick('a'), pick('b')], ['a', 'b']);
witness('paste', [hit('a', 'pasted'), hit('b', 'pasted too')], [pick('b'), pick('a')], ['b', 'a'], { source: paste });
witness('stale-row', [hit('a', 'stale')], [pick('a')], [], { source: { ...row, rowId: 'stale' } });
witness('invalid-paste', [], [], undefined, { source: { ...paste, app: 'unknown' } });
witness('missing-source', [], [], undefined, { source: null });
witness('invalid-items', [], null, undefined);

function evaluate(program, fixture, project) {
  const { candidates, items, source, language } = fixture;
  const lastMemoryScan = () => ({ scanId: 'scan', rowId: 'row', candidates });
  // Paste parsing is outside the port. The adapter supplies the preview's synthetic rows.
  const pasteItemsOf = (app, text) => {
    assert.equal(app, paste.app);
    assert.equal(text, paste.text);
    return candidates;
  };
  const deps = { projects: () => new Map([['p', { name: 'Project 🧪' }]]) };
  const wire = (key, args) => args ? { key, args } : { key };
  return program({ source, items }, language, lastMemoryScan, pasteItemsOf, [paste.app], deps, wire, project, Buffer);
}

const pinned = compile(card);
const port = compile(candidate);
const expected = new Map();
const pairKey = input => input.join(' ');
const arithmetic = (used, units, lines) => oldCount(used, { length: units }, { length: lines });
function record(...input) {
  const size = arithmetic(...input);
  expected.set(pairKey(input), String(size));
  return size;
}

let seed = 0x414b5701;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}

const fixtures = [...fixed];
for (let i = 0; i < 20_000; i++) {
  const candidates = Array.from({ length: 1 + next() % 5 }, (_, j) =>
    hit(String(j), (next() % 2 ? '🧪' : '한').repeat(1 + next() % 1000)));
  const items = candidates.map(({ key }) => pick(key, {
    scope: next() % 2 ? 'project' : 'global',
    ...(next() % 2 ? { projectId: next() % 2 ? 'p' : 'ghost' } : {}),
    ...(next() % 3 ? {} : { text: '  changed\n text ' + next(), confirmSensitive: true }),
  }));
  if (next() % 2) items.splice(next() % (items.length + 1), 0, pick('missing'), null);
  fixtures.push({ name: 'seeded-' + i, candidates, items, source: next() % 2 ? paste : row,
    language: next() % 2 ? 'ko' : 'en' });
  record(next() % 1801, next() % 0x1000000, next() % 4 === 0 ? 0 : next());
}

const reference = fixtures.map(fixture => evaluate(pinned, fixture));
for (const [i, fixture] of fixtures.entries()) {
  const result = reference[i];
  if (i < fixed.length) assert.deepEqual(result?.pin.items.map(item => item.key), fixture.expected, fixture.name);
  assert.deepEqual(evaluate(port, fixture, record), result, fixture.name);
}
const edit = reference[fixed.findIndex(fixture => fixture.name === 'edited-scopes-and-malformed')];
assert.deepEqual(edit.pin.items, [
  { key: 'a', scope: 'project', projectId: 'p', text: 'hello world 🧪', confirmSensitive: false },
  { key: 'b', scope: 'global', projectId: 'p', text: 'fallback', confirmSensitive: true },
  { key: 'c', scope: 'project', text: 'unnamed' },
  { key: 'd', scope: 'project', projectId: 'ghost', text: 'unknown project' },
]);
assert.ok(edit.details.startsWith('Project 🧪 · codex demo.txt -> hello world 🧪\n'));
assert.match(edit.details, /프로젝트 · - -> unnamed\nghost · codex demo.txt -> unknown project\n.* 5개\./);
assert.equal(reference[fixed.findIndex(fixture => fixture.name === 'joined-1800')].details.length, 1800);
assert.match(reference[fixed.findIndex(fixture => fixture.name === 'overflow-then-short')].details,
  /2 item\(s\) did not fit/);

const mutants = [
  ['leading-newline', '1800', card.replaceAll('(lines.length ? 1 : 0)', '1')],
  ['utf8-bytes', 'non-bmp', card.replaceAll('line.length', 'Buffer.byteLength(line)')],
  ['reject-equality', 'joined-1800', card.replace('> 1800', '>= 1800')],
  ['continue-after-overflow', 'overflow-then-short', card.replace('full = true; break;', 'continue;')],
];
for (const [name, witnessName, source] of mutants) {
  assert.notEqual(source, card);
  const i = fixed.findIndex(fixture => fixture.name === witnessName);
  assert.notDeepEqual(evaluate(compile(source), fixed[i]), reference[i], name);
  console.log('killed ' + name + ' with ' + witnessName);
}

// JS Number is exact for actual string lengths. BigInt covers the native usize edge in the scalar lanes.
const max = (1n << 64n) - 1n;
for (const input of [[0n, max, 0n], [0n, max - 1n, max], [1800n, max - 1801n, 1n]]) {
  const [used, units, lines] = input;
  expected.set(pairKey(input), String(used + units + (lines === 0n ? 0n : 1n)));
}
const keys = [...expected.keys()];
const payload = keys.join('\n') + '\n';
const digest = createHash('sha256').update(payload).update(JSON.stringify(reference)).digest('hex');
console.log(`seed 0x414b5701; ${keys.length} scalar cases; ${fixed.length} fixed + 20000 seeded cards; evidence ${digest}`);
for (const executable of executables) {
  const actual = execFileSync(executable, { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 }).trimEnd().split('\n');
  assert.deepEqual(actual, [...expected.values()], executable);
  const outputs = new Map(keys.map((key, i) => [key, Number(actual[i])]));
  for (const [i, fixture] of fixtures.entries()) {
    const result = evaluate(port, fixture, (...input) => outputs.get(pairKey(input)));
    assert.deepEqual(result, reference[i], fixture.name);
  }
  console.log(executable + ': zero scalar and full-card differences');
}
