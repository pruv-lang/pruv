// Lair 813f560de src/server/update.ts. Evaluates the exact source lines (no service, no files) and prints judged cases as JSON.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '813f560de';
const file = 'src/server/update.ts';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 400);
const source = copy
  ? readFileSync(posix.join(copy, file), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`], { encoding: 'utf8', maxBuffer: 1 << 28 });
const digest = createHash('sha256').update(source).digest('hex');
if (digest !== '4558c5ff64656d76f1433053c7843c042e7f8dd4fdb7fcf99ee0dad15619de0d') throw Error(`Expected ${file} at ${commit}`);
const lines = source.split('\n');
function block(first, last, starts) {
  const text = lines.slice(first - 1, last).join('\n');
  if (!text.trimStart().startsWith(starts)) throw Error(`Lair ${commit} cut changed at ${first}`);
  return text.replace(/^export /gm, '');
}
const parts = [
  block(17, 20, 'const JOURNAL_FILE'), block(83, 83, 'export function readJournal'), block(85, 89, 'function readHistory'),
  block(91, 91, 'function shq'), block(94, 99, 'function recordHistory'), block(101, 103, 'function isFailedRelease'),
  block(106, 123, 'export function describeUpdateState'), block(190, 195, 'function absoluteFlag'),
  block(197, 202, 'function requireDataDir'), block(208, 213, 'function feedFlag'),
  block(467, 480, 'async function settle'), block(547, 559, 'async function stuck'),
  block(833, 833, 'const SETTLED_RESULTS'), block(836, 849, 'function supplementHistory'),
  block(919, 924, 'export async function cmdUpdate'),
];
const checkLines = block(260, 264, 'out.message');
if (!lines[254].includes('const asset = pickServerUpdate')) throw Error(`Lair ${commit} cmdCheck moved`);

const lair = eval(stripTypeScriptTypes(`
  const state = { store: new Map(), writes: [], pruned: [], phases: [], summaries: [], called: [] };
  const clone = v => v === undefined ? undefined : JSON.parse(JSON.stringify(v));
  const join = (...p) => p.join('/');
  const isAbsolute = posix.isAbsolute;
  const resolve = posix.resolve;
  const atomicWrite = (path, value) => { state.writes.push([path, clone(value)]); state.store.set(path, clone(value)); };
  const readJson = path => clone(state.store.get(path) ?? null);
  const describeInstall = () => ({ installDir: 'inst' });
  const saveJournal = (r, patch) => { state.phases.push(patch.phase); Object.assign(r.journal, patch); };
  const summary = (r, result, message, extra = {}) => { state.summaries.push(message); return { result, message, ...extra }; };
  const pruneVersions = async (dir, keep) => { state.pruned.push([...keep]); return { removed: [], kept: [], skipped: undefined }; };
  const rmSync = () => {};
  const cmdCheck = async () => { state.called.push('check'); };
  const cmdApply = async () => { state.called.push('apply'); };
  const cmdRecover = async () => { state.called.push('recover'); };
  ${parts.join('\n')}
  const checkMessage = (asset, listed, failed) => {
    const info = { release: 7, serverAssets: listed ? { k: {} } : {} };
    const key = 'k';
    const out = {};
    ${checkLines}
    return out.message;
  };
  ({ state, readHistory, shq, recordHistory, isFailedRelease, describeUpdateState, absoluteFlag, requireDataDir, feedFlag, settle, stuck,
     supplementHistory, cmdUpdate, checkMessage })
`));
const { state } = lair;
const reset = () => { state.store.clear(); state.writes.length = 0; state.pruned.length = 0; state.phases.length = 0; state.summaries.length = 0; state.called.length = 0; };

const hexOf = v => Buffer.from(v).toString('hex');
const opt = v => v == null ? '-' : 'x' + hexOf(v);
const txt = v => 'x' + hexOf(v);
const pack = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const cases = [];
function emit(name, fields, answer, flag = '') {
  cases.push({ name, packet: [name, ...fields].join(' '), answer, kd: flag });
}
const wf = s => { const spec = s.toWellFormed(); return [spec, spec === s ? '' : 'KD-TV2']; };
// UTF-8 byte order against JS UTF-16 code unit order (KD-TV1).
const byteGe = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)) >= 0;

const HISTORY = 'inst/update-history.json';
const JOURNAL = 'inst/update-journal.json';
const histEntry = (row, i) => ({ ...(row.id == null ? {} : { id: row.id }), at: row.at, from: { release: 0, build: '' }, to: { release: row.release, build: row.build }, result: 'healthy', _i: i });
const failedRow = row => ({ release: row.release, build: row.build, at: 'z', reason: 'r' });

// rows: [id | null, at, release, build]; failedRows / newFailed: [release, build]
function planCase(entryId, rows, failedRows, newFailed) {
  reset();
  state.store.set(HISTORY, { format: 1, entries: rows.map(([id, at, release, build], i) => histEntry({ id, at, release, build }, i)), failed: failedRows.map(([release, build]) => failedRow({ release, build })) });
  const entry = { ...(entryId == null ? {} : { id: entryId }), at: 'n', from: { release: 0, build: '' }, to: { release: 0, build: '' }, result: 'healthy', _i: -1 };
  const nf = newFailed.length ? failedRow({ release: newFailed[0][0], build: newFailed[0][1] }) : undefined;
  lair.recordHistory('inst', entry, nf);
  const written = state.writes.at(-1)[1];
  const keep = written.entries.slice(0, -1).map(e => e._i);
  if (written.entries.at(-1)._i !== -1) throw Error('new entry not last');
  emit('plan', [opt(entryId), ...pack(rows, ([id, at, r, b]) => [opt(id), txt(at), r, txt(b)]), ...pack(failedRows, ([r, b]) => [r, txt(b)]),
    ...pack(newFailed, ([r, b]) => [r, txt(b)])], `${keep.join(',')};${written.failed.length > failedRows.length ? 1 : 0}`);
}
function failedCase(release, build, rows) {
  const history = { failed: rows.map(([r, b]) => failedRow({ release: r, build: b })) };
  const found = lair.isFailedRelease(history, release, build ?? undefined);
  emit('failed', [release, opt(build), ...pack(rows, ([r, b]) => [r, txt(b)])], found ? String(history.failed.indexOf(found)) : '-');
}
const PHASES = ['prepared', 'draining', 'backed-up', 'switched', 'restarting', 'healthy', 'rolled-back', 'stuck', 'aborted'];
function suppCase(phase, id, release, build, startedAt, rows) {
  reset();
  state.store.set(HISTORY, { format: 1, entries: rows.map(([rid, at, r, b]) => histEntry({ id: rid, at, release: r, build: b }, 0)), failed: [] });
  const journal = { id, startedAt, phase: PHASES[phase], to: { release, build }, from: { release: 0, build: '' }, message: 'm' };
  const done = lair.supplementHistory('inst', journal);
  let answer = !done ? 'S' : state.writes.at(-1)[1].failed.length ? 'F' : 'A';
  const legacy = rows.filter(([rid]) => rid == null);
  const flag = legacy.some(([, at]) => (at >= startedAt) !== byteGe(at, startedAt)) ? 'KD-TV1' : '';
  if (flag) {
    // Spec value: the same rule with UTF-8 byte order (ranked proxies keep equality).
    const all = [...new Set([startedAt, ...legacy.map(([, at]) => at)])].sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
    const rank = v => String(all.indexOf(v)).padStart(4, '0');
    reset();
    state.store.set(HISTORY, { format: 1, entries: rows.map(([rid, at, r, b]) => histEntry({ id: rid, at: rid == null ? rank(at) : at, release: r, build: b }, 0)), failed: [] });
    const proxied = lair.supplementHistory('inst', { ...journal, startedAt: rank(startedAt) });
    answer = !proxied ? 'S' : state.writes.at(-1)[1].failed.length ? 'F' : 'A';
  }
  emit('supp', [phase, txt(id), release, txt(build), txt(startedAt), ...pack(rows, ([rid, at, r, b]) => [opt(rid), txt(at), r, txt(b)])], answer, flag);
}
function flagCase(which, val) {
  const flags = new Map(val === 'A' ? [] : [['k', val === 'T' ? true : val]]);
  const name = ['data-dir', 'feed', 'k'][which];
  const f = new Map(val === 'A' ? [] : [[name, val === 'T' ? true : val]]);
  let answer;
  try {
    const v = which === 0 ? lair.requireDataDir(f) : which === 1 ? lair.feedFlag(f) : lair.absoluteFlag(f, 'k');
    answer = v === undefined ? 'A' : 'G' + txt(v);
  } catch { answer = 'B'; }
  emit('flag', [which, val === 'A' || val === 'T' ? val : txt(val)], answer);
}
function checkCase(asset, listed, failed) {
  const m = lair.checkMessage(asset ? {} : undefined, listed, failed ? { reason: 'R' } : undefined);
  const code = m.startsWith('지금 버전') ? 'L' : m.startsWith('갱신 정보에') ? 'N' : m.includes('건너뛰어') ? 'S' : m.startsWith('새 버전') ? 'W' : '?';
  emit('check', [Number(asset), Number(listed), Number(failed)], code);
}
function shqCase(s) { emit('shq', [txt(s)], txt(lair.shq(s))); }
function recoverCase(dir) {
  reset();
  state.store.set(HISTORY, { format: 1, entries: [], failed: [] });
  state.store.set(JOURNAL, { id: 'j', phase: 'draining', to: {}, dataDir: dir, settled: false });
  emit('recover', [txt(dir)], txt(lair.describeUpdateState().unfinished.recover));
}
function describeCase(n, journal) {
  reset();
  state.store.set(HISTORY, { format: 1, entries: Array.from({ length: n }, (_, i) => histEntry({ id: 'i' + i, at: 'a', release: 0, build: '' }, i)), failed: [] });
  if (journal) state.store.set(JOURNAL, { id: 'j', phase: 'draining', to: {}, dataDir: '/d', settled: journal === 2 });
  const out = lair.describeUpdateState();
  emit('describe', [n, journal], `${out.lastResult ? out.lastResult._i : '-'};${out.unfinished ? 1 : 0}`);
}
function sourceCase(has, entriesArray, failedArray) {
  reset();
  state.store.set(HISTORY, has ? { _mark: 1, format: 1, entries: entriesArray ? [] : 'x', failed: failedArray ? [] : {} } : null);
  emit('source', [has, entriesArray, failedArray].map(Number), lair.readHistory('inst')._mark ? 'R' : 'F');
}
const RESULTS = ['healthy', 'switched', 'rolled-back', 'stuck', 'aborted'];
async function settleCase(result) {
  reset();
  const r = { journal: { id: 'j', from: { folder: 'F', build: 'b', release: 1 }, to: { folder: 'T', build: 'c', release: 2 } }, env: { installDir: 'inst' } };
  await lair.settle(r, RESULTS[result], 'reason', {});
  const prune = state.pruned.length ? (state.pruned[0].length === 2 ? 'to-from' : 'from-only') : 'skip';
  emit('settle', [result], `${state.phases[0]},${prune}`);
}
async function stuckCase(hasBackup, left, reason) {
  reset();
  const r = { journal: { id: 'j', from: { folder: 'F', build: 'b', release: 1 }, to: { folder: 'T', build: 'c', release: 2 }, ...(hasBackup ? { backup: { path: '/b' } } : {}) }, env: { installDir: 'inst', dataDir: '/d' } };
  await lair.stuck(r, reason, left);
  const message = state.summaries[0];
  const backup = message.includes('갱신 전 백업:') ? 'R' : message.includes('백업 기록이 없어') ? 'M' : '?';
  const service = message.includes('서비스는 그대로') ? 'L' : message.includes('서비스는 멈춘 채') ? 'S' : '?';
  const [spec, flag] = wf(state.writes.at(-1)[1].failed.at(-1).reason);
  emit('stuck', [Number(hasBackup), Number(left), txt(reason)], `${backup},${service},${txt(spec)}`, flag);
}
async function subCase(sub) {
  reset();
  let answer = 'U';
  try { await lair.cmdUpdate(new Map(), sub ?? undefined); } catch { /* usage */ }
  if (state.called.length) answer = { check: 'C', apply: 'A', recover: 'R' }[state.called[0]];
  emit('sub', [opt(sub)], answer);
}

const hist = (n, f) => Array.from({ length: n }, (_, i) => f(i));
if (mode === 'perf') {
  const rows = n => hist(n, i => [i % 3 ? 'id' + i : null, '2026-12-0' + (i % 9) + 'T10:00:00.000Z', 1 + (i % 7), 'build' + (i % 13)]);
  planCase('id25', rows(50), hist(200, i => [i, 'b' + i]), [[300, 'new']]);
  planCase('id25', rows(50), hist(5000, i => [i, 'b' + i]), [[9999, 'new']]);
  failedCase(4999, 'b4999', hist(5000, i => [i, 'b' + i]));
  suppCase(6, 'jid', 1, 'build1', '2026-12-01T00:00:00.000Z', rows(50).map(([id, at, r, b], i) => [id, at, r + 100, b]));
  shqCase("it's a 'quoted' 문장 ".repeat(200).slice(0, 4096));
  flagCase(0, '/data/dir');
  flagCase(2, '/a/./b/../c//d');
  checkCase(true, true, false);
} else {
  const E = [];
  for (const rowsN of [0, 1, 3, 49, 50, 51, 60, 100]) {
    const rows = hist(rowsN, i => [i % 4 === 0 ? null : 'i' + (i % 7), 't' + i, i % 3, 'b' + (i % 2)]);
    for (const id of [null, 'i1', 'zz', '']) {
      planCase(id, rows, [], []);
      planCase(id, rows, [[1, 'b1']], [[1, 'b1']]);
      planCase(id, rows, [[1, 'b1']], [[1, 'b2']]);
      planCase(id, rows, [[1, 'b1']], [[2, 'b1']]);
    }
  }
  for (const id of [null, 'a']) planCase(id, hist(60, i => ['a', 't' + i, 0, '']), [], [[0, '']]);
  planCase('a', hist(60, i => [i % 2 ? 'a' : 'b', 't' + i, 0, '']), [[0, ''], [0, 'x']], [[0, 'x']]);
  planCase(null, hist(50, i => [null, 't' + i, 0, '']), [], []);
  planCase(null, hist(49, i => [null, 't' + i, 0, '']), [], []);
  for (const build of [null, '', 'b1', 'b2', '가']) for (const release of [0, 1, 2, -1]) {
    failedCase(release, build, []);
    failedCase(release, build, [[1, 'b1']]);
    failedCase(release, build, [[2, 'b1'], [1, 'b2'], [1, 'b1'], [2, 'b2']]);
    failedCase(release, build, [[1, ''], [1, '가']]);
  }
  for (let phase = 0; phase < 9; phase++) for (const id of ['j', '']) {
    suppCase(phase, id, 2, 'c', 't5', []);
    suppCase(phase, id, 2, 'c', 't5', [['j', 't1', 9, 'z']]);
    suppCase(phase, id, 2, 'c', 't5', [['k', 't1', 2, 'c']]);
    suppCase(phase, id, 2, 'c', 't5', [[null, 't1', 2, 'c']]);
    suppCase(phase, id, 2, 'c', 't5', [[null, 't5', 2, 'c']]);
    suppCase(phase, id, 2, 'c', 't5', [[null, 't9', 2, 'c']]);
    suppCase(phase, id, 2, 'c', 't5', [[null, 't9', 3, 'c']]);
    suppCase(phase, id, 2, 'c', 't5', [[null, 't9', 2, 'd']]);
    suppCase(phase, id, 2, 'c', 't5', [[null, 't1', 2, 'c'], [null, 't9', 2, 'c']]);
    suppCase(phase, id, 2, 'c', '\u{1F600}', [[null, '�', 2, 'c']]);
    suppCase(phase, id, 2, 'c', '�', [[null, '\u{1F600}', 2, 'c']]);
    suppCase(phase, id, 2, 'c', 'a', [[null, '', 2, 'c'], [null, 'b', 2, 'c']]);
  }
  const vals = ['A', 'T', '', ' ', '/', '/a', ' /a', '/a ', ' /a ', 'a', 'a/b', '\t/a\n', ' /a', '/a　', '﻿/a', '/a/../b', '/a/./b//c/', '/..', '/../a', '/a/b/..',
    '//', '///a///b', '/a/..b/c', '/a/.../b', '/가/나', '/😀', '/a b', ' ', 'http://h/x', ' http://h/x ', '\u0085', '/\u0085'];
  for (const which of [0, 1, 2]) for (const v of vals) flagCase(which, v);
  for (let m = 0; m < 8; m++) checkCase(!!(m & 1), !!(m & 2), !!(m & 4));
  for (const s of ['', 'a', "'", "''", "a'b", "'a'", "it's", "a''b", '가나', "가'나", '😀', "😀'😀", ' ', '\\', "\\'", '"', '`', '$HOME']) shqCase(s);
  for (const d of ['/d', '', "/a'b", '가', "'"]) recoverCase(d);
  for (const n of [0, 1, 5]) for (const j of [0, 1, 2]) describeCase(n, j);
  for (const has of [0, 1]) for (const ea of [0, 1]) for (const fa of [0, 1]) sourceCase(has, ea, fa);
  for (let r = 0; r < 5; r++) await settleCase(r);
  for (const hb of [false, true]) for (const left of [false, true]) {
    for (const reason of ['', 'x', 'a'.repeat(199), 'a'.repeat(200), 'a'.repeat(201), '가'.repeat(200), '가'.repeat(201), '😀'.repeat(99), '😀'.repeat(100), '😀'.repeat(101),
      'a' + '😀'.repeat(100), 'a'.repeat(198) + '😀', 'a'.repeat(199) + '😀', 'a'.repeat(200) + '😀', 'a'.repeat(197) + '😀', '문제 · 이전 버전: x\n둘째'])
      await stuckCase(hb, left, reason);
  }
  for (const sub of [null, '', 'check', 'apply', 'recover', 'Check', 'check ', 'status', '가']) await subCase(sub);
  let st = seed >>> 0;
  const pick = max => { st = (Math.imul(st, 1664525) + 1013904223) >>> 0; return (st >>> 8) % max; };
  const many = (f, max = 8) => Array.from({ length: pick(max) }, f);
  const atoms = ['a', 'b', 'i', '1', '2', ' ', '/', '.', '..', "'", '가', '😀', ' ', '　', '﻿', ' ', '�', '\n', 'T', ':'];
  const text = n => many(() => atoms[pick(atoms.length)], n).join('');
  const ids = [null, '', 'a', 'b', 'c', 'i1'];
  const idOf = () => ids[pick(ids.length)];
  const stamp = () => ['2026-12-0' + pick(3), '', 'a', '😀', '�', '￿'][pick(6)];
  for (let i = 0; i < count; i++) {
    const rows = many(() => [idOf(), stamp(), pick(4), ['', 'x', 'y', '가'][pick(4)]], pick(8) ? 6 : 70);
    planCase(idOf(), rows, many(() => [pick(4), ['', 'x', 'y', '가'][pick(4)]], 5), pick(2) ? [[pick(4), ['', 'x', 'y', '가'][pick(4)]]] : []);
    failedCase(pick(5) - 1, pick(3) ? ['', 'x', 'y', '가'][pick(4)] : null, many(() => [pick(4), ['', 'x', 'y', '가'][pick(4)]], 6));
    suppCase(pick(9), ['j', '', 'a'][pick(3)], pick(3), ['', 'x', 'y'][pick(3)], stamp(), rows.map(([id, at, r, b]) => [id, at, r % 3, b]));
    flagCase(pick(3), pick(8) === 0 ? 'A' : pick(8) === 0 ? 'T' : text(8));
    shqCase(text(10));
    recoverCase(text(6));
    await stuckCase(pick(2) === 0, pick(2) === 0, text(pick(4) ? 20 : 260));
  }
}
process.stdout.write(JSON.stringify(cases));
