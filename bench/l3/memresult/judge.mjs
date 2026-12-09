// LMAP-WK judge: Lair src/remote/phone-shapes.ts at f049c81ab (put, putI18n, memorySourceOf, memoryItemOf, ownedByHidden, memoryOwnerOf,
// memorySessionIdsOf, memorySessionIds, memoryResultOf) and src/shared/i18n/wire.ts (isWireText), exact line cuts run as Lair.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>".
// Shaper rows (kind L list, G list-log, V read-revisions, C list-candidates, H changed, F ok:false): the answer is the JSON.stringify text of
// memoryResultOf(result, hidden). Id rows (kind l, g, v, c, h, f, the same result kinds): the answer is memorySessionIds(result) as
// space separated hex tokens `x<hex>` (an empty list is the empty text). Texts are UTF-8 (no lone surrogates are generated), so the spec lane
// (toWellFormed) and the lair lane agree on every row; a difference would be tagged KD-TN1 as in the sibling judges.
// Host scope (both lanes alike): the record field types of src/shared/common-memory-types.ts. `expiresAt?: string | null` null and undefined
// are both `-` (put skips both); `*?: true` flags and `deleted` are booleans (false is absent); numbers are integers (no f64 on rs/llvm: LG-26);
// the usage.projects ids are not integer-like (JS reorders those keys: KD, not generated); `error` / `errorI18n` as in the phonequeue judge.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join as pathJoin } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = 'f049c81ab';
const SHA = {
  [PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PS, WT].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 1358, 'function memorySourceOf('); expect(PS, 1364, '}');
expect(PS, 1366, 'function memoryItemOf('); expect(PS, 1378, '}');
expect(PS, 1381, 'function ownedByHidden('); expect(PS, 1383, '}');
expect(PS, 1386, 'function memoryOwnerOf('); expect(PS, 1388, '}');
expect(PS, 1391, 'function memorySessionIdsOf('); expect(PS, 1393, '}');
expect(PS, 1396, 'export function memorySessionIds('); expect(PS, 1404, '}');
expect(PS, 1407, 'export function memoryResultOf('); expect(PS, 1461, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 1358, 1461], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const LAIR = new Function(`${stripTypeScriptTypes(code)}\nreturn {memoryResultOf, memorySessionIds};`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OI = v => (v === undefined || v === null ? '-' : String(v));
const OB = v => (v === undefined || v === null ? '-' : B(v));
function wireTok(v) {
  if (!v || typeof v !== 'object' || Array.isArray(v)) return '-';
  const {key, args} = v;
  if (typeof key !== 'string') return '-';
  if (args === undefined) return `W ${T(key)} 0 0`;
  if (!args || typeof args !== 'object' || Array.isArray(args)) return '-';
  const entries = Object.entries(args).map(([name, x]) =>
    `${T(name)} ${typeof x === 'string' ? 'S ' + T(x) : typeof x === 'number' ? 'N ' + T(String(x)) : 'O'}`);
  return `W ${T(key)} 1 ${entries.length}${entries.map(e => ' ' + e).join('')}`;
}
const srcTok = s => (s ? `S ${T(s.sessionId)} ${OT(s.turnId)}` : '-');
const memTok = m => ['M', T(m.id), T(m.scope), OT(m.projectId), OT(m.sessionId), T(m.text), m.rev, T(m.createdAt), T(m.updatedAt), T(m.how), srcTok(m.source),
  OT(m.expiresAt), OB(m.expired)].join(' ');
const omemTok = m => (m ? memTok(m) : '-');
const logTok = e => ['E', e.seq, T(e.memoryId), e.rev, T(e.action), T(e.how), T(e.scope), OT(e.projectId), OT(e.sessionId), OT(e.text), OT(e.expiresAt),
  srcTok(e.source), T(e.at)].join(' ');
const revTok = r => ['R', T(r.id), r.rev, OT(r.scope), OT(r.sessionId), OT(r.text), OT(r.expiresAt), B(r.deleted)].join(' ');
const candTok = c => ['K', T(c.turnId), T(c.key), T(c.state), OT(c.memoryId), OI(c.rev), OT(c.how), OB(c.undoable), OT(c.blocked), OT(c.autoSkipped),
  OT(c.shownText), OT(c.edited), B(c.removed), OB(c.expired), OT(c.ownerSessionId)].join(' ');
const listTok = (items, tok) => `${items.length}${items.map(i => ' ' + tok(i)).join('')}`;
const resultTok = r => {
  if (!r.ok) return `F ${T(r.code)} ${T(r.error)} ${wireTok(r.errorI18n)} ${omemTok(r.current)} ${OI(r.usage)} ${OT(r.sensitive)}`;
  if (r.kind === 'list') return `L ${listTok(r.memories, memTok)} ${listTok(r.projects, p => `${T(p.id)} ${T(p.name)} ${B(p.registered)}`)} ${r.usage.global} ` +
    `${listTok(Object.entries(r.usage.projects), ([k, v]) => `${T(k)} ${v}`)} ${r.limits.item} ${r.limits.scope} ${B(r.autoSave)} ${OT(r.currentProjectId)} ` +
    (r.session ? `U ${T(r.session.id)} ${r.session.usage}` : '-');
  if (r.kind === 'list-log') return `G ${listTok(r.entries, logTok)}`;
  if (r.kind === 'read-revisions') return `V ${listTok(r.items, revTok)}`;
  if (r.kind === 'list-candidates') return `C ${listTok(r.items, candTok)}`;
  return `H ${omemTok(r.memory)} ${OT(r.removedId)}`;
};
const KINDCH = r => (!r.ok ? 'F' : {list: 'L', 'list-log': 'G', 'read-revisions': 'V', 'list-candidates': 'C', changed: 'H'}[r.kind]);

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '\\', '/', '<', '&', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', ' ', '﻿'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'a', '메모 하나', 'x"y\\z\n', '😀', word(int(8)), word(int(40)), word(int(200))]);
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const SIDS = ['s1', 's2', 's3', 's4', '', '😀', '가나', 'a b', '"q"', 'c\\d', 'line\nbreak'];
const sid = () => pick(SIDS);
const optSid = () => (rnd() < 0.4 ? undefined : sid());
const stamp = () => pick(['2026-12-09T03:04:05.000Z', '2026-01-01T00:00:00.000Z', '', 't😀']);
const num = () => pick([0, 1, 2, 7, 42, 1500, 9007199254740991, 1234567890123]);
const SCOPES = ['global', 'project', 'session', 'session', 'x', '', 'Session', 'session '];
const HOWS = ['manual', 'candidate', 'auto', 'imported'];
const hiddenSet = () => {
  const r = rnd();
  if (r < 0.15) return new Set();
  const s = new Set(SIDS.filter(() => rnd() < 0.4));
  if (rnd() < 0.3) s.add(word(1 + int(6)));
  return s;
};
const WIRE_KEYS = ['memory.stale', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200), '가'.repeat(201)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined];
const wireValue = () => {
  const r = rnd();
  if (r < 0.4) return undefined;
  if (r < 0.46) return pick([null, 'k', 3, ['k'], {args: {}}, {key: 5}, {key: 'k', args: null}, {key: 'k', args: ['x']}, {key: 'k', args: 'x'}]);
  const v = {key: pick(WIRE_KEYS)};
  if (rnd() < 0.65) {
    const args = {};
    for (let i = 0, n = int(4); i < n; i++) args[pick(['n', 'path', '2', '0', 'b"', '😀', 'x' + i])] = pick(ARG_VALUES);
    v.args = args;
  }
  if (rnd() < 0.1) v.extra = 'dropped';
  return v;
};
const optSet = (o, k, v) => { if (v !== undefined) o[k] = v; };
const srcOf = () => { const s = {sessionId: sid()}; if (rnd() < 0.5) s.turnId = pick(['t1', '', 'turn-😀"']); return s; };
// TS field order of CommonMemory; `expiresAt: null` is allowed by the type and skipped by put.
const mem = () => {
  const m = {id: pick(['m1', 'm2', '', 'mem-😀"', word(int(6))]), scope: pick(SCOPES)};
  if (rnd() < 0.4) m.projectId = pick(['p1', '', 'p-😀']);
  if (rnd() < 0.6) m.sessionId = sid();
  m.text = text(); m.rev = num(); m.createdAt = stamp(); m.updatedAt = stamp(); m.how = pick(HOWS);
  if (rnd() < 0.5) m.source = srcOf();
  if (rnd() < 0.4) m.expiresAt = pick([null, stamp()]);
  if (rnd() < 0.3) m.expired = rnd() < 0.7;
  return m;
};
const logEntry = () => {
  const e = {seq: num(), memoryId: pick(['m1', '', 'm-😀']), rev: num(), action: pick(['add', 'edit', 'move', 'delete']), how: pick(HOWS), scope: pick(SCOPES)};
  optSet(e, 'projectId', rnd() < 0.4 ? pick(['p1', '']) : undefined);
  optSet(e, 'sessionId', rnd() < 0.6 ? sid() : undefined);
  optSet(e, 'text', rnd() < 0.7 ? text() : undefined);
  optSet(e, 'source', rnd() < 0.5 ? srcOf() : undefined);
  optSet(e, 'expiresAt', rnd() < 0.3 ? stamp() : undefined);
  if (rnd() < 0.2) e.cleared = true;
  e.at = stamp();
  return e;
};
const rev = () => {
  const r = {id: pick(['m1', '', 'm-😀']), rev: num()};
  optSet(r, 'scope', rnd() < 0.7 ? pick(SCOPES) : undefined);
  optSet(r, 'sessionId', rnd() < 0.6 ? sid() : undefined);
  optSet(r, 'text', rnd() < 0.7 ? text() : undefined);
  optSet(r, 'expiresAt', rnd() < 0.3 ? stamp() : undefined);
  if (rnd() < 0.3) r.deleted = true;
  if (rnd() < 0.3) r.latest = true;
  return r;
};
const cand = () => {
  const c = {turnId: pick(['t1', '', 'turn-😀']), key: pick(['k1', '', 'k-"']), state: pick(['pending', 'saved', 'dismissed', 'duplicate'])};
  optSet(c, 'memoryId', rnd() < 0.7 ? pick(['m1', '', 'm-😀']) : undefined);
  optSet(c, 'rev', rnd() < 0.7 ? num() : undefined);
  optSet(c, 'how', rnd() < 0.6 ? pick(['candidate', 'auto', 'rules']) : undefined);
  optSet(c, 'undoable', rnd() < 0.5 ? rnd() < 0.6 : undefined);
  optSet(c, 'blocked', rnd() < 0.3 ? pick(['unsaved-result', 'temporary', 'session-off']) : undefined);
  optSet(c, 'autoSkipped', rnd() < 0.3 ? pick(['sensitive', 'limit', 'scope']) : undefined);
  if (rnd() < 0.3) c.expired = true;
  if (rnd() < 0.3) c.removed = true;
  optSet(c, 'shownText', rnd() < 0.5 ? text() : undefined);
  optSet(c, 'edited', rnd() < 0.3 ? pick(['at-save', 'later']) : undefined);
  optSet(c, 'ownerSessionId', rnd() < 0.7 ? sid() : undefined);
  if (rnd() < 0.2) c.changesAt = stamp();
  if (rnd() < 0.2) c.similar = {id: 'x', scope: 'global', text: 'sim'};
  return c;
};
const list = (make, max) => Array.from({length: int(max)}, make);
const PROJ_IDS = ['p1', 'p2', 'proj-😀', 'a b', '', '"q"', 'x.y', '-1', '01', '1.5', '1e3', '4294967295', '4294967296'];
const projUsage = () => {
  const o = {};
  for (const id of PROJ_IDS.filter(() => rnd() < 0.4)) o[id] = num();
  return o;
};
const result = kind => {
  if (kind === 'fail') {
    const r = {ok: false, code: pick(['stale', 'limit', 'sensitive', 'invalid', 'not-found', 'blocked']), error: text()};
    optSet(r, 'errorI18n', wireValue());
    optSet(r, 'current', rnd() < 0.5 ? mem() : undefined);
    optSet(r, 'usage', rnd() < 0.4 ? num() : undefined);
    optSet(r, 'sensitive', rnd() < 0.3 ? pick(['api key', '']) : undefined);
    return r;
  }
  if (kind === 'list') {
    const r = {ok: true, kind: 'list', memories: list(mem, 6), projects: list(() => ({id: pick(PROJ_IDS), name: text(), registered: rnd() < 0.5}), 3),
      usage: {global: num(), projects: projUsage()}};
    if (rnd() < 0.4) r.session = {id: sid(), usage: num()};
    r.limits = {item: num(), scope: num()}; r.autoSave = rnd() < 0.5;
    if (rnd() < 0.5) r.currentProjectId = pick(['p1', '']);
    if (rnd() < 0.3) r.now = 1234;
    if (rnd() < 0.2) r.origins = {m1: {tool: 't', at: 'a'}};
    return r;
  }
  if (kind === 'log') return {ok: true, kind: 'list-log', entries: list(logEntry, 6)};
  if (kind === 'revisions') return {ok: true, kind: 'read-revisions', items: list(rev, 6)};
  if (kind === 'candidates') { const r = {ok: true, kind: 'list-candidates', items: list(cand, 6)}; if (rnd() < 0.3) r.now = 5; return r; }
  const r = {ok: true, kind: 'changed'};
  optSet(r, 'memory', rnd() < 0.6 ? mem() : undefined);
  optSet(r, 'removedId', rnd() < 0.4 ? pick(['m1', '', 'm-😀"']) : undefined);
  return r;
};

// ---- rows ----
const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const tagOf = (spec, lair) => (spec === lair ? '-' : /\\ud[89a-f][0-9a-f]{2}/i.test(lair) ? 'KD-TN1' : 'KD-?');
function shaped(r, hidden) {
  const out = LAIR.memoryResultOf(r, hidden);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: tagOf(spec, lair), packet: `${KINDCH(r)} ${hidden.size}${[...hidden].map(h => ' ' + T(h)).join('')} ${resultTok(r).slice(2)}`};
}
function idrow(r) {
  const ids = LAIR.memorySessionIds(r);
  const s = ids.map(T).join(' ');
  return {spec: s, lair: s, tag: '-', packet: `${KINDCH(r).toLowerCase()} ${resultTok(r).slice(2)}`};
}
const KINDS = ['list', 'log', 'revisions', 'candidates', 'changed', 'fail'];
const both = (r, hidden) => { emit(shaped(r, hidden)); emit(idrow(r)); };

// fixed cases
const m0 = {id: 'm1', scope: 'global', text: 't', rev: 1, createdAt: 'c', updatedAt: 'u', how: 'manual'};
const H = (...ids) => new Set(ids);
const memCases = [
  m0, {...m0, scope: 'session', sessionId: 's1'}, {...m0, scope: 'project', sessionId: 's1'}, {...m0, scope: 'global', sessionId: 's1'},
  {...m0, scope: 'session'}, {...m0, scope: 'session', sessionId: 's1', source: {sessionId: 's1'}}, {...m0, source: {sessionId: 's2', turnId: 't'}},
  {...m0, source: {sessionId: 's1', turnId: 't'}}, {...m0, scope: 'session', sessionId: 's2', source: {sessionId: 's1', turnId: ''}},
  {...m0, expiresAt: null}, {...m0, expiresAt: 'e'}, {...m0, expired: false}, {...m0, expired: true}, {...m0, projectId: ''}, {...m0, text: ''},
  {...m0, scope: 'Session', sessionId: 's1'}, {...m0, scope: 'session', sessionId: ''}, {...m0, rev: 0}, {...m0, rev: 9007199254740991},
];
for (const m of memCases) for (const hidden of [H(), H('s1'), H('s2'), H('s1', 's2'), H('')]) {
  both({ok: true, kind: 'changed', memory: m}, hidden);
  both({ok: false, code: 'stale', error: 'e', current: m}, hidden);
  both({ok: true, kind: 'list', memories: [m, m], projects: [], usage: {global: 0, projects: {}}, limits: {item: 1, scope: 2}, autoSave: true}, hidden);
}
for (const hidden of [H(), H('s1')]) {
  both({ok: true, kind: 'changed'}, hidden);
  both({ok: true, kind: 'changed', removedId: 'm1'}, hidden);
  both({ok: true, kind: 'changed', removedId: '', memory: m0}, hidden);
  both({ok: true, kind: 'list', memories: [], projects: [], usage: {global: 0, projects: {}}, limits: {item: 0, scope: 0}, autoSave: false}, hidden);
  both({ok: true, kind: 'list', memories: [], projects: [{id: 'p', name: 'n', registered: true}, {id: '', name: '', registered: false}],
    usage: {global: 5, projects: {p: 1, q: 2, '': 3, '😀': 4}}, session: {id: 's1', usage: 9}, limits: {item: 100, scope: 200}, autoSave: true, currentProjectId: '', now: 7},
    hidden);
  both({ok: true, kind: 'list-log', entries: []}, hidden);
  both({ok: true, kind: 'read-revisions', items: []}, hidden);
  both({ok: true, kind: 'list-candidates', items: []}, hidden);
  both({ok: false, code: 'limit', error: ''}, hidden);
  both({ok: false, code: 'limit', error: 'e', usage: 0, sensitive: ''}, hidden);
}
const logs = [
  {seq: 1, memoryId: 'm', rev: 1, action: 'add', how: 'auto', scope: 'session', sessionId: 's1', at: 'a'},
  {seq: 2, memoryId: 'm', rev: 2, action: 'edit', how: 'manual', scope: 'session', sessionId: 's2', text: 'x', source: {sessionId: 's1'}, at: 'a'},
  {seq: 3, memoryId: 'm', rev: 3, action: 'delete', how: 'manual', scope: 'project', projectId: 'p', sessionId: 's1', text: '', expiresAt: 'e', cleared: true, at: 'a'},
  {seq: 4, memoryId: 'm', rev: 4, action: 'move', how: 'candidate', scope: 'global', source: {sessionId: 's2', turnId: 't'}, at: ''},
  {seq: 5, memoryId: 'm', rev: 5, action: 'add', how: 'imported', scope: 'session', at: 'a'},
];
for (const hidden of [H(), H('s1'), H('s2'), H('s1', 's2')]) for (const entries of [logs, [logs[0]], [logs[1], logs[3]], [logs[2], logs[0], logs[4]]])
  both({ok: true, kind: 'list-log', entries}, hidden);
const revs = [
  {id: 'm', rev: 1}, {id: 'm', rev: 2, scope: 'session', sessionId: 's1', text: 'x', expiresAt: 'e', deleted: true, latest: true},
  {id: 'm', rev: 3, scope: 'session', sessionId: 's2', text: 't'}, {id: 'm', rev: 4, scope: 'project', sessionId: 's1', text: 't', expiresAt: 'e'},
  {id: 'm', rev: 5, sessionId: 's1', text: 't'}, {id: 'm', rev: 6, scope: 'session', text: 't', deleted: true},
];
for (const hidden of [H(), H('s1'), H('s2'), H('s1', 's2')]) for (const items of [revs, [revs[1]], [revs[2], revs[3]], [revs[4], revs[5], revs[0]]])
  both({ok: true, kind: 'read-revisions', items}, hidden);
const c0 = {turnId: 't', key: 'k', state: 'saved'};
const full = {...c0, memoryId: 'm', rev: 3, how: 'auto', undoable: true, blocked: 'temporary', autoSkipped: 'limit', shownText: 's', edited: 'later', expired: true, removed: true};
const cands = [c0, full, {...full, ownerSessionId: 's1'}, {...full, ownerSessionId: 's2', undoable: false}, {...c0, ownerSessionId: 's1', memoryId: 'm', rev: 0},
  {...full, expired: undefined, removed: undefined, undoable: undefined, ownerSessionId: ''}];
for (const hidden of [H(), H('s1'), H('s2'), H('')]) for (const items of [cands, [cands[2]], [cands[3], cands[4]], [cands[5], cands[1], cands[0]]])
  both({ok: true, kind: 'list-candidates', items}, hidden);
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null}, {key: 'k', args: {}},
  {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}}, {key: 'k', args: {a: NaN}},
  {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: null}}, {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {a: -0}},
  {key: 'k', args: {a: 1e21}}, {key: 'k', extra: 1}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)}, {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'},
  {key: '"\\\n\u0001'}])
  both({ok: false, code: 'invalid', error: 'e', errorI18n: v}, H());
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) { const kind = pick(KINDS); both(result(kind), hiddenSet()); }
process.stdout.write(rows.join('\n') + '\n');
