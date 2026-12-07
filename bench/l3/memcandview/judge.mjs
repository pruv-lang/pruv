import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, seed = '1', random = '500'] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, i) => assert.equal(actual[first + i - 1], line, path + ':' + (first + i)));
  }
}
const source = (path, range) => pin[path][range].join('\n').replace(/^export /gm, '');
const memory = 'src/backend/requests/common-memory.ts';
const shared = 'src/shared/common-memory.ts';
const clock = { now: 0 };
const deps = { resultUnsaved: () => false, autoSave: () => false, hasProject: () => false, tables: {} };
function build(spec) {
  const normalize = source(shared, '13:23');
  const body = [
    source(shared, '4:4'),
    spec ? normalize.replaceAll('\\s', '[\\x09-\\x0d\\x20]')
      .replace('.trim()', ".replace(/^[\\x09-\\x0d\\x20]+|[\\x09-\\x0d\\x20]+$/g, '')") : normalize,
    source('src/backend/expiry.ts', '5:9'),
    source('src/backend/memory-similarity.ts', '4:36'),
    ...['52:52', '58:59', '61:61', '64:67', '70:74', '77:77', '80:93'].map(r => source(memory, r)),
    source(memory, '98:173'),
    'return { candidateOwner, candidateUsageKey, sameIn, lastEnd, earlier, similarOf, candidateBlocked, candidateView, autoSkip, findSimilarMemory, memoryChars, COMMON_MEMORY_LIMITS };',
  ].join('\n');
  return runInNewContext(stripTypeScriptTypes('(() => {\n' + body + '\n})()'),
    { deps, Date: { now: () => clock.now, parse: Date.parse } });
}
const oracle = build(false);
const spec = build(true);
const scopes = ['global', 'project', 'session'];
const decisions = ['undecided', 'rules', 'auto', 'manual', 'dismissed'];
const blocked = ['unsaved-result', 'temporary', 'session-off'];
const states = ['saved', 'dismissed', 'duplicate', 'pending'];
const skips = ['sensitive', 'scope', 'limit'];
const edits = ['at-save', 'later'];
const text = s => s === undefined ? '-' : 's' + Buffer.from(s).toString('hex');
function tag(values, s) {
  if (s === undefined) return '-';
  const at = values.indexOf(s);
  assert.ok(at >= 0, s);
  return at;
}
const number = n => n ?? '-';
const bool = b => b === undefined ? '-' : Number(b);
const date = n => n === undefined ? undefined : new Date(n).toISOString();
const ms = iso => iso === undefined ? '-' : Date.parse(iso);
const session = { id: 's1' };
const turn = { id: 't1' };
const cases = [];
function add(op, args, output, kd = false, perf = false) {
  cases.push({ op, input: [op, ...args].join('\t'), expected: output.join('\t'), kd, perf });
}
function owners(scope, sessionId, projectId) {
  const candidate = { scope, projectId };
  const args = [tag(scopes, scope), text(sessionId), text(projectId)];
  add('candidate_owner', args, [text(oracle.candidateOwner(sessionId, candidate))]);
  add('usage_key', args, [text(oracle.candidateUsageKey(sessionId, candidate))]);
}
function row(scope, value, owner, end, id) {
  return { id, scope, projectId: scope === 'project' ? owner : undefined,
    sessionId: scope === 'session' ? owner : undefined, text: value, expiresAt: date(end) };
}
function same(rows, scope, owner, value, perf = false) {
  const candidate = { scope, text: value };
  const indices = o => o.sameIn(rows, candidate, owner).map(item => rows.indexOf(item)).join(',');
  const out = indices(spec);
  add('same_in', [tag(scopes, scope), text(owner), text(value), ...rows.flatMap(item =>
    [tag(scopes, item.scope), text(item.projectId), text(item.sessionId), text(item.text), ms(item.expiresAt)])],
    [out], out !== indices(oracle), perf);
}
function end(ends, perf = false) {
  add('last_end', ends.map(number), [ms(oracle.lastEnd(ends.map(at => ({ expiresAt: date(at) }))))], false, perf);
}
function earlier(a, b, perf = false) {
  add('earlier', [number(a), number(b)], [ms(oracle.earlier(date(a), date(b)))], false, perf);
}
function clip(s, perf = false) {
  const item = row('global', s, undefined, undefined, 'm');
  const found = oracle.similarOf([item], { text: s });
  assert.ok(oracle.memoryChars(s) <= 120 || found);
  add('similar_clip', [text(s)], [text(found?.text ?? s)], false, perf);
}
function block(unsaved, error, temporary, off, perf = false) {
  deps.resultUnsaved = () => unsaved;
  const output = oracle.candidateBlocked({ ...session, temporary, memoryOff: off }, { ...turn, persistenceError: error });
  add('candidate_blocked', [unsaved, error, temporary, off].map(bool), [tag(blocked, output)], false, perf);
  deps.resultUnsaved = () => false;
}
function skip(scope, projectId, exists, sensitive, s, used, perf = false) {
  deps.hasProject = () => exists;
  deps.tables.usage = () => used;
  const output = oracle.autoSkip(session, { scope, projectId, sensitive, text: s });
  const { item, scope: total } = oracle.COMMON_MEMORY_LIMITS;
  add('auto_skip', [bool(sensitive), tag(scopes, scope), bool(Boolean(projectId) && exists),
    oracle.memoryChars(s), used, item, total], [tag(skips, output)], false, perf);
}
function view({
  kind = 'undecided', rule = false, candidateText = 'abcdef', savedText, currentText, equal = false,
  currentEnd, candidateEnd, now = 0, rows = [], pool = true, auto = false, off = false,
  sensitive = false, used = 0, nextExpiry,
} = {}, perf = false) {
  const s = { ...session, memoryOff: off };
  const candidate = { scope: 'session', key: 'c', rule, text: candidateText, sensitive, expiresAt: date(candidateEnd) };
  const decision = kind === 'undecided' ? undefined : kind === 'dismissed' ? { state: 'dismissed' }
    : { state: 'saved', how: kind, memoryId: 'm', text: savedText, rev: 1 };
  clock.now = now;
  deps.autoSave = () => auto;
  deps.tables = {
    get: () => currentText === undefined ? undefined : { id: 'm', scope: 'session', text: currentText,
      sessionId: s.id, rev: equal ? 1 : 2, expiresAt: date(currentEnd) },
    revisionText: () => savedText === undefined ? undefined : { text: savedText },
    listComparable: () => rows,
    usage: () => used,
    nextExpiry: () => date(nextExpiry),
  };
  function run(o) {
    const matching = o.sameIn(rows, candidate, s.id);
    deps.tables.findSame = () => matching[0];
    const similar = !rule && pool ? o.findSimilarMemory(candidateText, rows) : undefined;
    const output = o.candidateView(s, turn, candidate, decision, pool ? new Map() : undefined);
    const args = [tag(blocked, o.candidateBlocked(s, turn)), tag(decisions, kind), bool(rule),
      text(candidateText), text(savedText), text(currentText), bool(equal), number(currentEnd),
      number(candidateEnd), now, matching.length, pool ? ms(o.lastEnd(matching)) : '-',
      ms(similar?.expiresAt), bool(auto), tag(skips, o.autoSkip(s, candidate)), number(nextExpiry)];
    const out = [tag(states, output.state), tag(blocked, output.blocked), text(output.shownText),
      tag(edits, output.edited), bool(output.undoable), bool(output.removed), bool(output.expired),
      ms(output.changesAt), tag(skips, output.autoSkipped)];
    return { args, out };
  }
  const expected = run(spec);
  const original = run(oracle);
  add('candidate_state', expected.args, expected.out,
    expected.out.join('\t') !== original.out.join('\t'), perf);
}

for (const scope of scopes) {
  for (const p of [undefined, '', '한:p']) owners(scope, '대화:🦀', p);
  const rows = ['p', 'q', undefined, ''].map((owner, i) => row(scope, ' a\r\nb ', owner, i, i));
  rows.push(row(scope, 'different', 'p', 4, 4), row(scope === 'session' ? 'global' : 'session', 'a b', 'p', 5, 5));
  for (const owner of ['p', 'q', undefined, '']) same(rows, scope, owner, 'a b');
}
same([row('global', '\u00a0a', undefined, undefined, 0)], 'global', undefined, 'a');
same([row('global', '\0', undefined, undefined, 0)], 'global', undefined, ' ');
for (let n = 0; n <= 400; n += 10) {
  same(Array.from({ length: n }, (_, i) => row(i % 2 ? 'global' : 'session',
    i % 3 ? ' a\r\nb ' : 'different', 's1', i, i)), 'session', 's1', 'a b', true);
}
for (const t of [undefined, -8640000000000000, -1, 0, 1, 8640000000000000]) {
  for (const u of [undefined, -1, 0, 1]) earlier(t, u, true);
}
for (const ends of [[], [0], [undefined], [0, 0], [-5, -3, -9], [2, 1], [1, undefined, 3]]) end(ends, true);
const clipText = n => Array.from({ length: n }, (_, i) => ['한', '🦀', 'é', 'a', '日', '\u0301'][i % 6]).join('');
for (const n of new Set([0, 1, 119, 120, 121, 122, ...Array.from({ length: 41 }, (_, i) => i * 10)])) clip(clipText(n), true);
for (let bits = 0; bits < 16; ++bits) block(...[1, 2, 4, 8].map(b => Boolean(bits & b)), true);
for (const scope of scopes) {
  for (const [n, used] of [[0, 2000], [499, 1501], [500, 1500], [500, 1501], [501, 0], [1, 4294967295]]) {
    skip(scope, 'p1', true, false, '🦀'.repeat(n), used, true);
  }
}
skip('global', undefined, false, false, '한글', 0);
skip('session', undefined, false, false, '한글', 0);
skip('project', '', true, true, '', 0);
skip('project', '', true, false, '', 0);
skip('project', 'p1', false, false, '', 0);
skip('project', undefined, false, true, 'a'.repeat(501), 2000);

const duplicate = [row('session', ' abcdef ', 's1', 5, 'd1'), row('session', 'abcdef', 's1', 20, 'd2')];
const similar = [row('session', 'abcdefg', 's1', 7, 'similar')];
view({ kind: 'rules', savedText: '\u00a0abcdef' });
view({ kind: 'rules', savedText: '  abcdef\r\n' });
view({ kind: 'rules', savedText: '' });
view({ kind: 'rules' });
view({ kind: 'auto', currentText: ' abcdef ' });
view({ kind: 'auto', currentText: 'different', savedText: 'different', currentEnd: 0, equal: true });
view({ kind: 'auto', currentText: 'different', savedText: 'previous', currentEnd: 1 });
view({ kind: 'auto', currentText: 'different' });
view({ kind: 'manual', currentText: 'different', equal: true });
view({ kind: 'auto', equal: true });
view({ kind: 'dismissed', candidateEnd: -1, rows: duplicate });
view({ candidateEnd: 0, rows: duplicate, auto: true, used: 2000 });
view({ candidateEnd: 10, rows: duplicate });
view({ candidateEnd: 30, rows: duplicate });
view({ candidateEnd: 30, rows: duplicate, pool: false });
view({ rows: [...duplicate, row('session', 'abcdef', 's1', undefined, 'indefinite')] });
view({ rule: true, candidateEnd: 30, rows: duplicate });
view({ candidateEnd: 30, rows: similar, auto: true, used: 2000, nextExpiry: 3 });
view({ candidateEnd: 30, rows: similar, auto: true, used: 2000, nextExpiry: 10 });
view({ auto: true, off: true, used: 2000 });
view({ auto: true, sensitive: true, nextExpiry: 3 });
view({ auto: false, used: 2000, nextExpiry: 3 });

let rng = Number(seed) >>> 0;
const next = n => {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
};
const pick = values => values[next(values.length)];
const times = [undefined, -1, 0, 1, 5, 30];
const words = [undefined, '', 'abcdef', ' abcdef ', 'changed', '한글🦀'];
function randomView(perf) {
  view({ kind: pick(decisions), rule: next(3) === 0, savedText: pick(words), currentText: pick(words),
    equal: next(2) === 0, currentEnd: pick(times), candidateEnd: pick(times),
    rows: pick([[], duplicate, similar]), pool: next(2) === 0, auto: next(2) === 0,
    off: next(3) === 0, sensitive: next(3) === 0, used: pick([0, 1999, 2000]), nextExpiry: pick(times) }, perf);
}
for (let i = 0; i < 64; ++i) randomView(true);
for (let i = 0; i < Number(random); ++i) {
  randomView(false);
  const scope = pick(scopes);
  const owner = pick([undefined, 'p', 's1']);
  const word = () => pick(['a b', ' a\r\nb ', '', '\t', '\0', '한글', '🦀한']);
  same(Array.from({ length: next(12) }, (_, id) => row(pick(scopes), word(),
    pick([undefined, 'p', 's1']), pick(times), id)), scope, owner, word());
  end(Array.from({ length: next(8) }, () => pick(times)));
}
console.log(JSON.stringify(cases));
