// LMAP-VA judge: Lair src/backend/file-restore.ts at eaaf5fab3 (run, fail, write, settle, late, finish, view, updateSession, mark, recover),
// exact line cuts run as Lair with fake host deps (store, vault, claim, kept restore, the file write outcomes and path facts are the scenario).
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The spec lane is the same Lair cuts with the one change named.
// Known differences:
//   KD-8 `target.title.slice(0, 500)` in mark: the port cuts at a char boundary, so an astral char that would straddle unit 500 is
//        dropped whole; Lair keeps its lone high surrogate (written to the session file as U+FFFD by the UTF-8 encoder).
// Host scope: relative / join / isAbsolute are POSIX node:path; the per-file write outcomes, the late snapshot and disk facts, plan
// hashing and every text the port does not build (fail reasons, recover errors) are host facts given to both lanes alike.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join as pathJoin, posix } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const FR = 'src/backend/file-restore.ts', PIN = 'eaaf5fab3';
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const lines = read(FR).split('\n');
const cut = (a, b = a) => lines.slice(a - 1, b).join('\n');
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`line ${n} is not ${text}`); };
expect(22, 'const TRASH_WAIT_MS = 2 * 60 * 1000;'); expect(24, 'const BATCH = 25;'); expect(25, 'const MARKS = 20;');
expect(749, 'async run(input:'); expect(795, "const work = plan.items.filter(item => item.group !== 'protect'"); expect(821, '  }');
expect(823, 'private fail('); expect(829, '  }'); expect(832, 'private async write('); expect(850, "if (!rel || rel.split('/')[0] === '..'");
expect(860, '  }'); expect(933, 'private async settle('); expect(955, '  }'); expect(958, 'private async late('); expect(1004, '  }');
expect(1007, 'private async finish('); expect(1028, '  }'); expect(1030, 'private view(op'); expect(1034, '  }');
expect(1036, 'private updateSession('); expect(1042, '  }'); expect(1045, 'private mark(target'); expect(1055, 'title: target.title.slice(0, 500)');
expect(1060, '  }'); expect(1068, 'recover(): void {'); expect(1094, '  }');
const CONSTS = [22, 25];
const METHODS = [[749, 821], [823, 829], [832, 860], [933, 955], [958, 1004], [1007, 1028], [1030, 1034], [1036, 1042], [1045, 1060], [1068, 1094]];
if (values['print-cuts']) {
  console.log(JSON.stringify([CONSTS, ...METHODS].map(([a, b]) => [FR, cut(a, b)])));
  process.exit(0);
}

// ---- host stubs ----
class WireError extends Error { constructor(key, message) { super(message); this.key = key; } }
const FREE = ['WireError', 'wire', 'wireOf', 'randomUUID', 'createHash', 'setTimeout', 'relative', 'join', 'sep', 'isAbsolute', 'safeParts', 'lstat',
  'placeSnapshotFile', 'firstLine'];
const code = stripTypeScriptTypes(`${cut(...CONSTS)}\nclass C {\n${METHODS.map(([a, b]) => cut(a, b)).join('\n')}\n}`);
if (process.env.DBG) console.error(code);
const Klass = new Function(...FREE, `${code}\nreturn C;`);
const BASE = {WireError, wire: key => key, wireOf: () => undefined, randomUUID: () => 'op-new', createHash: () => ({update() { return this; }, digest: () => 'h'}),
  setTimeout: () => ({unref() {}}), relative: posix.relative, join: posix.join, sep: posix.sep, isAbsolute: posix.isAbsolute, safeParts: p => p.split('/'),
  lstat: async () => ({}), placeSnapshotFile: undefined, firstLine: () => ''};
const instance = (over = {}) => {
  const C = Klass(...FREE.map(name => over[name] ?? BASE[name]));
  const x = new C();
  x.waiting = new Map();
  x.deps = {store: {}, closing: () => false, claim: () => ({release() {}}), vault: {}, session: () => undefined, saveHead() {}, changed() {}};
  return x;
};
const outcome = async f => {
  try { return await f(); } catch (e) {
    if (e instanceof WireError) return {wire: e.key};
    if (e instanceof Error) return {error: e.message};
    throw e;
  }
};
// the rel Lair computes for a non-kept target (settle / late / write use the same expression)
const relOf = (kept, dir, key, path) => (kept ? path : posix.relative(dir, posix.join(key, ...path.split('/'))).split(posix.sep).join('/'));

// ---- packet / answer tokens ----
function T(s) { return 'x' + Buffer.from(s, 'utf8').toString('hex'); }
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined ? '-' : T(v));
const list = xs => [String(xs.length), ...xs.map(T)].join(' ');
const R = r => `${T(r.path)} ${r.action} ${r.outcome} ${OT(r.reason)}`;
const RS = rs => [String(rs.length), ...rs.map(R)].join(' ');
const V = v => `${v.stage} ${v.wrote} ${v.trashed} ${v.skipped} ${v.unknown ?? '-'} ${RS(v.results)}`;
const G = g => `${T(g.path)} ${B(g.trashed)} ${B(g.unknown)} ${OT(g.reason)}`;
const gotOf = g => ({path: g.path, trashed: g.trashed, ...(g.unknown ? {unknown: true} : {}), ...(g.reason !== undefined ? {reason: g.reason} : {})});

// reuse (749-757): view | refused
const reuseRun = async (spec, c) => {
  const x = instance();
  x.deps.store.restoreOpByRequest = () => ({id: 'o', sessionId: c.exSession, kind: c.exKind, stage: 'done', results: []});
  const r = await outcome(() => x.run({kind: c.kind, sessionId: c.session, requestId: 'q', planHash: 'h', overwrite: []}));
  if (r.wire === 'wireWork.restore.requestIdUsed') return 'refused';
  if (r.opId === 'o') return 'view';
  throw new Error('unexpected reuse ' + JSON.stringify(r));
};

// run + write (758-860): error <reason> | done <saves> <view> | trash <saves> <view> <rels>
const runRun = async (spec, c) => {
  const byPath = new Map(c.items.map(item => [item.path, item]));
  const writeOne = async (path, action) => {
    const it = byPath.get(path);
    if (it.out === 'throw') throw new Error(it.reason);
    return it.out === 'skipped' ? {path, action, outcome: 'skipped', reason: it.reason} : {path, action, outcome: it.out};
  };
  const plan = {ok: c.ok, ...(c.reason !== undefined ? {reason: c.reason} : {}), hash: c.hash,
    items: c.items.map(it => ({path: it.path, group: it.group, ...(it.wouldDo ? {wouldDo: it.wouldDo} : {})}))};
  const saves = [];
  let last;
  const x = instance();
  x.deps.store = {restoreOpByRequest: () => undefined, saveRestoreOp: op => { last = op; if (op.stage === 'writing') saves.push(RS(op.results)); }, readRestoreOp: () => last};
  x.deps.vault = {holdRepo: async (key, f) => f()};
  const target = {key: '/w', dir: c.dir, session: {id: 's'}, turnId: 't', title: 'x', ...(c.kept ? {kept: {plan: async () => plan, write: writeOne}} : {})};
  x.resolve = async () => ({ok: true, value: target});
  x.snapshotOutside = async () => ({ok: true, record: {id: 'b'}});
  x.judgeAny = async () => plan;
  x.writeOne = async (t, before, path, action) => writeOne(path, action);
  x.mark = () => {};
  x.finish = async (t, op) => x.view(op);
  const r = await outcome(() => x.run({kind: 'rewind', sessionId: 's', turnId: 't', requestId: 'q', planHash: c.planHash, overwrite: c.overwrite}));
  if (r.error !== undefined) return `error ${T(r.error)}`;
  const head = `${saves.length} ${saves.join(' ')} ${V(r)}`;
  if (r.pendingTrash) return `trash ${head} ${list(r.pendingTrash.map(p => p.path))}`;
  return `done ${head}`;
};

// settle (933-955): the view after the pending results are settled
const settleRun = async (spec, c) => {
  const op = {id: 'o', key: '/w', dir: c.dir, stage: 'writing', results: c.results.map(r => ({...r}))};
  const x = instance();
  x.deps.store = {readRestoreOp: () => op, saveRestoreOp() {}};
  x.waiting.set('o', {release() {}, timer: undefined, target: c.kept ? {kept: {}} : {}, lastCheck: new Map(c.changed.map(rel => [rel, 'changed']))});
  x.finish = async (t, o) => x.view(o);
  return V(await x.settle('o', c.got.map(gotOf), c.timedOut));
};

// late (958-1004): the view and op.late paths
const lateRun = async (spec, c) => {
  const op = {id: 'o', sessionId: 's', key: '/w', dir: c.dir, stage: 'done', results: c.results.map(r => ({...r})),
    ...(c.before ? {before: 'b'} : {}), ...(c.old ? {late: {snapshot: 'z', paths: c.old}} : {})};
  const gone = new Set(c.results.filter((r, i) => c.gone[i]).map(r => r.path));
  const x = instance({lstat: async abs => { if ([...gone].some(p => posix.join('/w', ...p.split('/')) === abs)) throw new Error('ENOENT'); return {}; }});
  x.deps.store = {readRestoreOp: () => op, saveRestoreOp() {}};
  x.deps.closing = () => c.closing;
  x.deps.claim = () => (c.claimOk ? {release() {}} : {blocked: 'busy'});
  x.deps.vault = {snapshot: async () => (c.snapOk ? {ok: true, record: {id: 'L', changes: c.results.map(r => ({path: r.path, status: gone.has(r.path) ? 'D' : 'M'}))}}
    : {ok: false, reason: 'r'})};
  const v = await x.settle('o', c.got.map(gotOf), false);
  return `${V(v)} ${op.late ? list(op.late.paths) : '-'}`;
};

// view (1030-1034): counts
const viewRun = async (spec, c) => {
  const v = instance().view({id: 'o', kind: 'rewind', stage: 'done', results: c.results});
  return `${v.wrote} ${v.trashed} ${v.skipped} ${v.unknown ?? '-'}`;
};

// finish (1007-1028, kept target): each mark row's resolved after
const finishRun = async (spec, c) => {
  const session = {restores: c.marks.map(m => ({id: m.id, kind: m.kind, stage: m.stage, ...(m.target !== undefined ? {targetTurnId: m.target} : {}),
    ...(m.resolved ? {resolved: m.resolved} : {})}))};
  const x = instance();
  x.deps.store = {saveRestoreOp() {}};
  x.deps.session = () => session;
  x.mark = () => {};
  const op = {id: c.opId, sessionId: 's', kind: c.kind, stage: 'writing', results: [], ...(c.undoOf !== undefined ? {undoOf: c.undoOf} : {}),
    ...(c.target !== undefined ? {targetTurnId: c.target} : {})};
  await x.finish({kept: {}, session: {id: 's'}}, op, c.stage);
  return session.restores.map(m => m.resolved ?? '-').join(' ') || '.';
};

// mark (1045-1060): the session rows after
const M = m => `${T(m.id)} ${m.kind} ${OT(m.targetTurnId)} ${T(m.title)} ${OT(m.afterTurnId)} ${OT(m.worktreeId)} ${m.stage} ${m.wrote} ${m.trashed} ${m.skipped} ${m.unknown}`;
// KD-8 spec: cut at a char boundary (an astral char straddling unit 500 is dropped whole)
const specCut = t => { let units = 0, out = ''; for (const ch of t) { units += ch.length; if (units > 500) break; out += ch; } return out; };
const markRun = async (spec, c) => {
  const session = {turns: c.turns.map(id => ({id})), restores: c.marks.map(m => ({...m}))};
  const x = instance();
  x.deps.session = () => session;
  const op = {id: c.opId, kind: c.kind, stage: c.stage, results: c.results, ...(c.target !== undefined ? {targetTurnId: c.target} : {}),
    ...(c.branch !== undefined ? {apply: {branchTurnId: c.branch, ...(c.worktree !== undefined ? {worktreeId: c.worktree} : {})}} : {})};
  x.mark({title: spec ? {slice: () => specCut(c.title)} : c.title}, op);
  return [String(session.restores.length), ...session.restores.map(M)].join(' ');
};

// recover (1068-1094): each op's stage and error after
const recoverRun = async (spec, c) => {
  const ops = c.stages.map((stage, i) => ({id: 'o' + i, sessionId: 's', kind: 'rewind', stage, results: []}));
  const x = instance();
  x.deps.store = {listRestoreOps: stages => ops.filter(op => stages.includes(op.stage)), saveRestoreOp() {}};
  x.recover();
  return ops.map(op => `${op.stage} ${OT(op.error)}`).join(' ') || '.';
};

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = xs => xs[Math.floor(rnd() * xs.length)];
const chance = p => rnd() < p;
const int = n => Math.floor(rnd() * n);
const many = (n, f) => Array.from({length: n}, f);

const KINDS = ['rewind', 'undo', 'apply'], STAGES = ['planned', 'writing', 'done', 'failed', 'interrupted'], OUTCOMES = ['written', 'trashed', 'skipped', 'pending', 'unknown'];
const PATHS = ['a.txt', 'dir/b.md', 'x y', '한글.txt', '😀', 'sub/c', 'sub/../d', '../out', '..', '...', '..x/y', '/abs', '', 'a/./b', 'sub', 'deep/sub/e'];
const DIRS = ['/w', '/w', '/w/sub', '/other'];
const REASONS = [undefined, undefined, '', 'EACCES', 'busy 한글', ' '];
const IDS = ['t1', 't2', 't3', 'b', '', 'op-new', 'o'];

async function make(kind, c, text) {
  const run = {reuse: reuseRun, run: runRun, settle: settleRun, late: lateRun, view: viewRun, finish: finishRun, mark: markRun, recover: recoverRun}[kind];
  const spec = await run(true, c), lair = await run(false, c);
  let tag = '-';
  if (spec !== lair) {
    if (kind === 'mark') tag = 'KD-8';
    else throw new Error(`unexplained difference ${kind}: ${spec} / ${lair}`);
  }
  return {spec, lair, tag, packet: `${kind} ${text}`};
}

const reuseCase = (exSession, exKind, session, kind) => make('reuse', {exSession, exKind, session, kind}, [T(exSession), exKind, T(session), kind].join(' '));

const runText = c => [B(c.kept), T(c.dir), B(c.ok), OT(c.reason), T(c.hash), T(c.planHash), list(c.overwrite), String(c.items.length),
  ...c.items.map(it => `${T(it.path)} ${it.group} ${it.wouldDo ?? '-'} ${it.out} ${OT(it.reason)} ${T(relOf(c.kept, c.dir, '/w', it.path))}`)].join(' ');
const runItem = path => ({path, group: pick(['restore', 'restore', 'trash', 'protect']), wouldDo: pick([undefined, undefined, 'write', 'trash']),
  out: pick(['written', 'written', 'skipped', 'pending', 'pending', 'throw']), reason: undefined});
const fixRun = c => { for (const it of c.items) if (it.out === 'skipped' || it.out === 'throw') it.reason = pick(['그사이 바뀌어 쓰지 않았어.', 'EACCES', '']); return c; };
async function runCase(n = pick([0, 1, 2, 5, 12, 24, 25, 26, 30, 51])) {
  const paths = [...new Set([...many(n, (_, i) => `f${i}/${pick(['a', 'b.txt', '한'])}`), ...many(int(4), () => pick(PATHS))])];
  const items = paths.map(runItem);
  const hash = pick(['h1', 'h2', '']);
  const c = fixRun({kept: chance(0.4), dir: pick(DIRS), ok: chance(0.93), reason: pick([undefined, 'no plan', '']), hash, planHash: chance(0.9) ? hash : 'h3',
    overwrite: [...items.filter(() => chance(0.5)).map(it => it.path), ...many(int(2), () => pick(PATHS))], items});
  return make('run', c, runText(c));
}

const rowOf = (path, outcome) => ({path, action: pick(['write', 'trash']), outcome, ...(chance(0.3) ? {reason: pick(['r', '', '한글 이유'])} : {})});
const resultText = (c, gone) => [String(c.results.length), ...c.results.map((r, i) => `${R(r)} ${T(relOf(c.kept, c.dir, '/w', r.path))}${gone ? ' ' + B(c.gone[i]) : ''}`)].join(' ');
const gotList = c => [String(c.got.length), ...c.got.map(G)].join(' ');
const gotFor = rels => many(int(rels.length + 2), () => ({path: chance(0.85) && rels.length ? pick(rels) : pick(PATHS), trashed: chance(0.5), unknown: chance(0.25),
  reason: pick(REASONS)}));
async function settleCase() {
  const kept = chance(0.4), dir = pick(DIRS);
  const results = many(pick([0, 1, 3, 6, 12]), () => rowOf(pick(PATHS), pick(['pending', 'pending', 'pending', ...OUTCOMES])));
  const rels = results.map(r => relOf(kept, dir, '/w', r.path));
  const c = {kept, dir, results, got: gotFor(rels), changed: rels.filter(() => chance(0.3)).concat(chance(0.2) ? ['zz'] : []), timedOut: chance(0.4)};
  return make('settle', c, [B(c.timedOut), resultText(c, false), gotList(c), list(c.changed)].join(' '));
}
const LATE_PATHS = ['a.txt', 'dir/b.md', 'x y', '한글.txt', '😀', 'sub/c', '../out', 'deep/sub/e', 'f1', 'f2'];
async function lateCase() {
  const before = chance(0.75), dir = pick(DIRS);
  const results = many(pick([0, 1, 3, 6, 12]), () => rowOf(pick(LATE_PATHS), pick(['unknown', 'unknown', ...OUTCOMES])));
  const goneOf = new Map(LATE_PATHS.map(p => [p, chance(0.6)]));
  const rels = results.map(r => relOf(!before, dir, '/w', r.path));
  const c = {kept: !before, before, dir, results, gone: results.map(r => goneOf.get(r.path)), got: gotFor(rels), closing: chance(0.1), claimOk: chance(0.85),
    snapOk: chance(0.85), old: chance(0.5) ? many(int(4), () => pick(LATE_PATHS)) : undefined};
  return make('late', c, [B(before), B(c.closing), B(c.claimOk), B(c.snapOk), c.old ? list(c.old) : '-', resultText(c, true), gotList(c)].join(' '));
}
async function viewCase(results = many(int(14), () => rowOf(pick(PATHS), pick(OUTCOMES)))) {
  return make('view', {results}, RS(results));
}
const markRow = () => ({id: pick(IDS), kind: pick(KINDS), stage: pick(STAGES), ...(chance(0.7) ? {target: pick(IDS)} : {}), resolved: pick([undefined, undefined, 'undone', 'redone'])});
const finishText = c => [c.stage, OT(c.undoOf), c.kind, OT(c.target), T(c.opId), String(c.marks.length),
  ...c.marks.map(m => `${T(m.id)} ${m.kind} ${m.stage} ${OT(m.target)} ${m.resolved ?? '-'}`)].join(' ');
async function finishCase() {
  const c = {stage: pick(['done', 'done', 'done', ...STAGES]), undoOf: pick([undefined, ...IDS]), kind: pick(KINDS), target: pick([undefined, ...IDS]), opId: pick(IDS),
    marks: many(int(8), markRow)};
  return make('finish', c, finishText(c));
}
const counts = () => ({wrote: int(4), trashed: int(4), skipped: int(4), unknown: int(3)});
const mark = () => ({id: pick(IDS), kind: pick(KINDS), ...(chance(0.6) ? {targetTurnId: pick(IDS)} : {}), title: pick(['t', '', '한글 제목']),
  ...(chance(0.7) ? {afterTurnId: pick(IDS)} : {}), ...(chance(0.2) ? {worktreeId: 'w'} : {}), stage: pick(STAGES), ...counts(), at: 'x'});
const ASTRAL = ['😀', '𝄞', '🀄'];
const title = () => {
  const n = pick([0, 5, 498, 499, 500, 501, 502, 700]);
  let t = many(Math.max(0, n - 2), () => pick(['a', '가', 'é'])).join('');
  if (chance(0.5)) t += pick(ASTRAL);
  return t + many(int(3), () => pick(['b', '😀', '나'])).join('');
};
const markText = c => [T(c.opId), c.kind, OT(c.target), OT(c.branch), OT(c.worktree), c.stage, T(c.title), list(c.turns), RS(c.results), String(c.marks.length),
  ...c.marks.map(m => `${T(m.id)} ${m.kind} ${OT(m.targetTurnId)} ${T(m.title)} ${OT(m.afterTurnId)} ${OT(m.worktreeId)} ${m.stage} ${m.wrote} ${m.trashed} ${m.skipped} ${m.unknown}`)].join(' ');
async function markCase(nMarks = pick([0, 1, 3, 19, 20, 21, 25]), t = title()) {
  const branch = chance(0.4) ? pick(IDS) : undefined;
  const c = {opId: pick(IDS), kind: pick(KINDS), target: pick([undefined, ...IDS]), branch, worktree: branch !== undefined && chance(0.5) ? pick(['w', '']) : undefined,
    stage: pick(STAGES), title: t, turns: many(int(5), () => pick(IDS)), results: many(int(6), () => rowOf('p', pick(OUTCOMES))), marks: many(nMarks, mark)};
  return make('mark', c, markText(c));
}
async function recoverCase(stages = many(int(6), () => pick(STAGES))) {
  return make('recover', {stages}, [String(stages.length), ...stages].join(' '));
}

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// fixed boundaries first: reuse grid, every rel shape on both target kinds, batch edges, protect grid, title cut edges, mark list edges, stages
for (const exSession of ['s', 't']) for (const exKind of KINDS) for (const kind of KINDS) emit(await reuseCase(exSession, exKind, 's', kind));
for (const kept of [true, false]) for (const dir of ['/w', '/w/sub']) for (const path of PATHS) {
  const c = {kept, dir, ok: true, reason: undefined, hash: 'h', planHash: 'h', overwrite: [], items: [{path, group: 'trash', wouldDo: undefined, out: 'pending', reason: undefined}]};
  emit(await make('run', c, runText(c)));
}
for (const n of [0, 1, 24, 25, 26, 49, 50, 51, 75]) for (const out of ['written', 'pending']) {
  const c = {kept: true, dir: '/w', ok: true, reason: undefined, hash: 'h', planHash: 'h', overwrite: [],
    items: many(n, (_, i) => ({path: `f${i}`, group: i % 3 ? 'restore' : 'trash', wouldDo: undefined, out, reason: undefined}))};
  emit(await make('run', c, runText(c)));
}
for (const kept of [true, false]) for (const wouldDo of [undefined, 'write', 'trash']) for (const listed of [true, false]) for (const group of ['restore', 'trash', 'protect']) {
  const c = {kept, dir: '/w', ok: true, reason: undefined, hash: 'h', planHash: 'h', overwrite: listed ? ['p'] : ['q'], items: [{path: 'p', group, wouldDo, out: 'written', reason: undefined}]};
  emit(await make('run', c, runText(c)));
}
for (const [ok, reason, planHash] of [[false, undefined, 'h'], [false, 'no plan', 'h'], [false, '', 'h'], [true, undefined, 'g'], [true, undefined, '']]) {
  const c = {kept: true, dir: '/w', ok, reason, hash: 'h', planHash, overwrite: [], items: []};
  emit(await make('run', c, runText(c)));
}
for (const kind of ['rewind', 'undo']) for (const mKind of ['rewind', 'apply']) for (const mStage of ['interrupted', 'done'])
  for (const [target, mTarget] of [[undefined, undefined], ['t1', 't1'], ['t1', 't2'], [undefined, 't1'], ['', undefined]])
    for (const id of ['o', 'm']) for (const undoOf of [undefined, id, '']) {
      const c = {stage: 'done', undoOf, kind, target, opId: 'o', marks: [{id, kind: mKind, stage: mStage, ...(mTarget !== undefined ? {target: mTarget} : {}), resolved: undefined}]};
      emit(await make('finish', c, finishText(c)));
    }
for (const n of [499, 500, 501, 502]) for (const tail of ['', ...ASTRAL]) emit(await markCase(1, 'a'.repeat(n - tail.length) + tail + 'zz'));
for (const n of [0, 19, 20, 21, 40]) emit(await markCase(n));
emit(await recoverCase(STAGES));
emit(await viewCase([]));
emit(await viewCase(OUTCOMES.map(o => ({path: 'p', action: 'write', outcome: o}))));
const kinds = [[0.04, () => reuseCase(pick(['s', 't']), pick(KINDS), 's', pick(KINDS))], [0.30, runCase], [0.50, settleCase], [0.66, lateCase], [0.72, viewCase],
  [0.84, finishCase], [0.96, markCase], [1.01, recoverCase]];
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  emit(await kinds.find(([p]) => r < p)[1]());
}
process.stdout.write(rows.join('\n') + '\n');
