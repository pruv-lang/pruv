// LMAP-UO judge: Lair src/backend/file-restore.ts at b5bfc4fc3, exact line cuts, run as Lair with fake host facts
// (lstat / vault / store / session titles / matchesSnapshot are scenario tables). Output rows: spec<TAB>lair<TAB>packet.
// Two known differences: KD-1 (firstLine cuts 80 UTF-16 units; Lair keeps a lone surrogate, the port drops the pair)
// and KD-2 (items sort by UTF-16 code units; the port sorts bytes: they differ for U+E000..U+FFFF next to astral chars).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const FR = 'src/backend/file-restore.ts', PIN = 'b5bfc4fc3';
const read = path => source
  ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const lines = read(FR).split('\n');
const cut = (a, b) => lines.slice(a - 1, b).join('\n');
const CUTS = [[95, 99], [101, 114], [121, 142], [144, 167], [170, 172], [179, 186], [188, 193], [461, 601], [602, 602], [605, 605]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [FR, cut(a, b)])));
  process.exit(0);
}
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`line ${n} is not ${text}`); };
expect(95, 'export function firstLine'); expect(101, 'const REASON_ORDER'); expect(121, 'function ownerSlot');
expect(144, 'function reasonNote'); expect(170, 'export function excludedAt'); expect(179, 'export function compareDiffBase');
expect(188, 'function safeParts'); expect(461, 'private async judge('); expect(602, 'items.sort'); expect(605, 'const base =');

// ---- stubs ----
const wire = (key, args) => ({key, args});
class WireError { constructor(i18n, text) { this.i18n = i18n; this.text = text; } }
const wireReason = () => ({reason: '', reasonEn: ''});
const asyncReplyDisplay = text => text;
const copiedTurn = turn => Boolean(turn.copiedFrom || turn.imported);
let facts = null;
const lstat = async abs => { if (!facts.exists.has(abs)) throw new Error('ENOENT'); return {}; };
const matchesSnapshot = async (abs, wanted) => facts.same.has(abs);
const within = (root, cand) => cand === root || cand.startsWith(root.endsWith('/') ? root : root + '/');
const code = stripTypeScriptTypes('(function () {\n' + [cut(95, 99), cut(101, 114), cut(121, 142), cut(144, 167), cut(170, 172), cut(179, 186), cut(188, 193)].join('\n')
  .replace(/^export /gm, '') + `
class Core {
${cut(461, 601).replace('private async judge', 'async judge')}
    items.__order = [];
${cut(605, 605)}
    return { items, base: base ? body.indexOf(base) : -1, others: [...others.keys()] };
  }
}
return { firstLine, sharedPeer, sharedWithMe, compareDiffBase, Core };
})`);
const mod = new Function('wire', 'WireError', 'wireReason', 'asyncReplyDisplay', 'copiedTurn', 'lstat', 'matchesSnapshot', 'within', 'join', 'isAbsolute', 'sep',
  'return ' + code)(wire, WireError, wireReason, asyncReplyDisplay, copiedTurn, lstat, matchesSnapshot, within, join, isAbsolute, '/')();
const lairSort = new Function('items', cut(602, 602));
const byteLess = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));

// ---- packet tokens ----
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const T = s => hex(s), O = s => (s === undefined || s === null ? '-' : hex(s)), B = v => (v ? '1' : '0');
const L = (list, f) => [String(list.length), ...list.map(f)].join(' ');
const owners = ['request', 'outside', 'op'], stages = ['before', 'after', 'op', 'judge'];
const recTokens = (r, slot) => [T(r.id), O(r.prev), owners.indexOf(r.owner), stages.indexOf(r.stage), T(r.sessionId), T(r.turnId), O(r.opId), O(r.madeSession),
  B(r.broken), B(r.changesOverflow), B(r.mixed), B(r.unconfirmed), B(r.interleaved), B(r.peersOverflow), B(slot.concurrentOverflow),
  L(r.changes, c => `${T(c.path)} ${B(c.status[0] === 'D')}`), L(r.peers ?? [], T), L(slot.concurrent.map(c => c.sessionId), T)].join(' ');

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = list => list[Math.floor(rnd() * list.length)];
const chance = p => rnd() < p;
const subset = (list, p) => list.filter(() => chance(p));
const SIDS = ['S', 'A', 'B', 'C'], TIDS = ['t1', 't2', 't3', 't4'];
const PATHS = ['a', 'b/c', 'd.txt', 'e/f', 'ü', 'g/h', '한', 'dir/x', 'k', 'm/n/o', '😀', '～', 'x y'];
const UNSAFE = ['../up', '.git/cfg', 'a//b', '/abs', 'q\\r'];

function slotOf(table, r) {
  const key = r.sessionId + '|' + r.turnId;
  if (!table.has(key)) table.set(key, {concurrent: chance(cp(0.25)) ? subset(SIDS, 0.4).map(sessionId => ({sessionId})) : [], concurrentOverflow: chance(cp(0.1))});
  return table.get(key);
}

let calm = false;
const cp = p => (calm ? p / 12 : p);
function judgeCase(extreme) {
  calm = !extreme && chance(0.5);
  const slots = new Map();
  const nBody = Math.floor(rnd() * 5);
  const body = [];
  let prevId = 'T';
  for (let i = 0; i < nBody; i++) {
    const id = 'R' + (i + 1);
    const r = {id, prev: chance(1 - cp(0.12)) ? prevId : (chance(0.5) ? undefined : 'Z'), owner: calm ? (chance(0.85) ? 'request' : pick(owners)) : pick(owners), stage: pick(stages), sessionId: calm ? (chance(0.9) ? 'S' : 'A') : pick(SIDS), turnId: pick(TIDS),
      opId: chance(0.5) ? pick(['o1', 'o2']) : undefined, madeSession: undefined, broken: chance(cp(0.08)), changesOverflow: chance(cp(0.06)), mixed: chance(calm ? 0.12 : 0.15), unconfirmed: chance(calm ? 0.1 : 0.12),
      interleaved: chance(cp(0.12)), peersOverflow: chance(cp(0.08)), peers: chance(cp(0.25)) ? subset(chance(0.2) ? [...SIDS, ''] : SIDS, 0.4) : [], changes: []};
    for (const path of subset(extreme ? [...PATHS, ...UNSAFE] : PATHS, 0.3)) r.changes.push({path, status: pick(['M', 'D', 'A', 'MD'])});
    if (chance(0.1) && r.changes.length) r.changes.push({...r.changes[0], status: pick(['D', 'M'])});
    body.push(r);
    prevId = id;
  }
  const judgeRec = {id: 'J', prev: chance(1 - cp(0.1)) ? prevId : undefined, broken: chance(cp(0.08)), changesOverflow: chance(cp(0.06)), changes: subset(PATHS, 0.25).map(path => ({path, status: 'M'}))};
  const kind = chance(calm ? 0.9 : 0.7) ? 'rewind' : 'restore';
  const turnIds = subset(TIDS, calm ? 0.95 : 0.7);
  let turnId = chance(0.85) ? pick(TIDS) : undefined;
  const session = {id: 'S', turns: turnIds.map(id => ({id})), lastCanceled: chance(0.3) ? {id: pick(TIDS)} : undefined};
  if (session.lastCanceled && chance(0.5)) { session.turns = session.turns.filter(t => t.id !== session.lastCanceled.id); if (chance(0.7)) turnId = session.lastCanceled.id; }
  const sessions = SIDS.map(id => ({id, title: chance(0.6) ? pick(['Alpha', '안녕', 'T 2', '😀 x', '  Alpha  ', '  ']) : '', temporary: chance(0.3)}));
  const ops = {o1: chance(0.7) ? {id: 'o1', sessionId: pick(SIDS)} : undefined, o2: chance(0.5) ? {id: 'o2', sessionId: pick(SIDS)} : undefined};
  for (const r of body) r.madeSession = r.opId && ops[r.opId] ? ops[r.opId].sessionId : undefined;
  let op;
  if (chance(calm ? 0.1 : 0.4)) {
    const results = subset(extreme ? [...PATHS, ...UNSAFE] : PATHS, 0.5).map(path => ({path, outcome: pick(['ok', 'skipped', 'unknown']), action: pick(['write', 'trash'])}));
    op = {id: pick(['o1', 'o2']), results, after: chance(0.6) ? 'A' : undefined, target: chance(0.7) ? 'T2' : undefined,
      late: chance(0.4) ? {snapshot: chance(0.7) && body.length ? pick(body).id : 'zz', paths: subset(PATHS, 0.5)} : undefined, sessionId: 'S'};
  }
  const target = {kind, target: {id: 'T', key: '/w', at: '2026-12-08', excluded: [], excludedTruncated: chance(cp(0.15))}, session, key: '/w', turnId, op};
  for (const path of subset([...PATHS, 'e/', 'b/', 'zz/'], 0.2)) target.target.excluded.push({path, reason: 'x'});
  const cands = [];
  for (const path of subset(extreme ? [...PATHS, ...UNSAFE] : PATHS, 0.5)) cands.push({path, status: pick(['D', 'A', 'M', 'M'])});
  if (op) for (const r of op.results) if (r.outcome === 'unknown' && r.action === 'trash' && chance(0.5)) cands.push({path: r.path, status: 'D'});
  facts = {exists: new Set(), same: new Set(), readable: new Set()};
  for (const path of [...PATHS, ...UNSAFE]) {
    const abs = join('/w', ...path.split('/'));
    if (chance(0.4)) facts.exists.add(abs);
    if (chance(0.4)) facts.same.add(abs);
    if (chance(0.7)) facts.readable.add(path);
  }
  const other = [];
  for (let i = 0; i < (calm ? 0 : Math.floor(rnd() * 3)); i++) other.push({key: pick(['/w/sub', '/', '/zz', '/w']), changesOverflow: chance(0.1), broken: chance(0.1),
    changes: subset(PATHS, 0.3).map(path => ({path}))});
  const deps = {
    store: {
      checkpointsSince: () => [...body, {id: 'J', prev: 'x', changes: []}],
      checkpointsOfOtherKeysSince: () => other,
      readRestoreOp: id => ops[id],
    },
    vault: {
      diffSnapshots: async () => cands.map(c => ({...c})),
      readFile: async (id, path) => { if (!facts.readable.has(path)) throw new Error('none'); return Buffer.from('x'); },
    },
    session: id => sessions.find(s => s.id === id) && {...sessions.find(s => s.id === id), title: sessions.find(s => s.id === id).title},
  };
  const find = id => ({turns: body.filter(r => r.sessionId === id).map(r => ({id: r.turnId, checkpoint: slotOf(slots, r)}))});
  return {body, judgeRec, target, deps, find, sessions, cands, op, other, slots, turnIds, turnId, session, ops};
}

async function runJudge(c) {
  const core = new mod.Core();
  core.deps = {...c.deps, store: {...c.deps.store, checkpointsSince: () => [...c.body, c.judgeRec]}};
  core.find = c.find;
  const out = await core.judge(c.target, c.judgeRec);
  const text = items => items.map(i => [i.path, i.group, i.wouldDo ?? '-', i.reason ?? '-', i.sessionTitle ?? '-', i.temporary ? 1 : 0, i.note ?? ''].join('\t')).join('\n');
  const lairItems = [...out.items]; lairSort(lairItems);
  const specItems = [...out.items].sort((a, b) => byteLess(a.path, b.path));
  return {lair: text(lairItems) + '|' + out.base + '|' + out.others.join(','), spec: text(specItems) + '|' + out.base + '|' + out.others.join(','), kd: text(lairItems) !== text(specItems)};
}

function judgePacket(c) {
  const slot = r => slotOf(c.slots, r);
  const t = c.target, op = c.op, sess = c.session;
  const unknownTrash = op ? op.results.filter(i => i.outcome === 'unknown' && i.action === 'trash') : [];
  const written = op ? op.results.filter(i => i.outcome !== 'skipped').map(i => i.path) : [];
  const overlapAbs = [];
  let overlapAll = false;
  for (const item of c.other) {
    if (!within(t.key, item.key) && !within(item.key, t.key)) continue;
    if (item.changesOverflow || item.broken) overlapAll = true;
    for (const change of item.changes) overlapAbs.push(join(item.key, ...change.path.split('/')));
  }
  const cand = x => { const abs = join(t.key, ...x.path.split('/')); return `${T(x.path)} ${T(abs)} ${'DAM'.indexOf(x.status[0]) < 0 ? 2 : Math.min('DAM'.indexOf(x.status[0]), 2)} ${B(facts.exists.has(abs))} ${B(op?.target ? facts.same.has(abs) : false)}`; };
  const ut = x => { const abs = join(t.key, ...x.path.split('/')); const present = facts.exists.has(abs);
    return `${T(x.path)} ${T(abs)} ${B(isAbsolute(x.path))} ${B(present)} ${B(facts.readable.has(x.path))} ${B(present ? facts.same.has(abs) : (op.target ? facts.same.has(abs) : false))}`; };
  return [
    L(c.body, r => recTokens(r, slot(r))), recTokens({...c.judgeRec, owner: 'request', stage: 'judge', sessionId: '', turnId: '', changes: c.judgeRec.changes}, {concurrent: [], concurrentOverflow: false}),
    T(t.target.id), T(sess.id), B(t.kind === 'rewind'), L(sess.turns, x => T(x.id)), O(t.turnId), O(sess.lastCanceled?.id),
    B(Boolean(op)), T(op?.id ?? ''), B(Boolean(op && !op.after)), O(op?.late?.snapshot), L(op?.late?.paths ?? [], T), L(written, T),
    L(c.cands, cand), L(unknownTrash, ut), L(c.sessions, s => `${T(s.id)} ${T(s.title.trim())} ${B(s.temporary)}`),
    L(t.target.excluded, e => T(e.path)), B(t.target.excludedTruncated), B(overlapAll), L(overlapAbs, T),
  ].join(' ');
}

// ---- other cases ----
function textOf(extreme) {
  const parts = ['', ' ', 'hello', '  \t padded \r', '\n\nsecond', 'x'.repeat(80), 'y'.repeat(81), '가'.repeat(80), '가'.repeat(81), '😀'.repeat(40), '😀'.repeat(41),
    'a' + '😀'.repeat(40), '   mid ﻿', 'ä'.repeat(79) + '😀' + 'tail', '　\n  line', '\v\f z', 'line1\nline2', '\n', '\r\n'];
  const n = 1 + Math.floor(rnd() * 3);
  let s = '';
  for (let i = 0; i < n; i++) s += pick(parts) + (chance(0.5) ? '\n' : '');
  if (extreme && chance(0.3)) s += '😀'.repeat(Math.floor(rnd() * 90));
  return s;
}
const firstSpec = line => { // the port: whole code points only, then the ellipsis
  let units = 0, out = '';
  for (const ch of line) { const w = ch.length; if (units + w > 80) return out + '…'; units += w; out += ch; }
  return out;
};
function firstCase() {
  const prompt = textOf(chance(0.5));
  const lair = mod.firstLine({prompt});
  const first = prompt.split('\n').map(x => x.trim()).find(Boolean);
  let spec = lair;
  if (first && first.length > 80) spec = firstSpec(first);
  return {spec, lair, kd: spec !== lair, packet: `first ${T(prompt)}`};
}
function peerRec() {
  const r = {sessionId: pick(SIDS), turnId: pick(TIDS), peers: chance(0.5) ? subset(['A', 'B', 'C', 'S'], 0.4) : [], peersOverflow: chance(0.15), interleaved: chance(0.15)};
  const slot = {concurrent: chance(0.5) ? subset(['A', 'B', 'C', 'S'], 0.4).map(sessionId => ({sessionId})) : [], concurrentOverflow: chance(0.15)};
  if (chance(0.15)) slot.concurrent.push(...slot.concurrent);
  return {r, slot, find: id => (id === r.sessionId ? {turns: [{id: r.turnId, checkpoint: chance(0.0) ? undefined : slot}]} : undefined)};
}
const peerTokens = (r, slot) => recTokens({id: 'p', prev: undefined, owner: 'request', stage: 'before', sessionId: r.sessionId, turnId: r.turnId, opId: undefined, madeSession: undefined,
  broken: false, changesOverflow: false, mixed: false, unconfirmed: false, interleaved: r.interleaved, peersOverflow: r.peersOverflow, changes: [], peers: r.peers}, slot);
function peerCase() {
  const {r, slot, find} = peerRec();
  const mine = subset(['A', 'B', 'C', 'S'], 0.4);
  const peer = mod.sharedPeer(r, find);
  const lair = (peer === undefined ? 'N' : 'S:' + peer) + '|' + (mod.sharedWithMe(r, mine, find) ? 1 : 0);
  return {spec: lair, lair, kd: false, packet: `peer ${peerTokens(r, slot)} ${L(mine, T)}`};
}
function chainCase() {
  const n = Math.floor(rnd() * 5);
  const body = [];
  let prev = 'T';
  for (let i = 0; i < n; i++) { const id = 'R' + i; body.push({id, changes: [], owner: 'request', stage: 'before', sessionId: 'S', turnId: 't1', prev: chance(0.85) ? prev : pick([undefined, 'Z']), changesOverflow: chance(0.1), broken: chance(0.1)}); prev = id; }
  const judge = {id: 'J', changes: [], prev: chance(0.85) ? prev : pick([undefined, 'Z', 'T']), changesOverflow: chance(0.1), broken: chance(0.1)};
  const core = new mod.Core();
  core.deps = {store: {checkpointsSince: () => [...body, judge], checkpointsOfOtherKeysSince: () => [], readRestoreOp: () => undefined},
    vault: {diffSnapshots: async () => []}, session: () => undefined};
  core.find = () => undefined;
  return {body, judge, core};
}
function diffCase() {
  const baselineKey = pick(['k1', 'k2']);
  const hasBaseline = chance(0.8);
  const n = Math.floor(rnd() * 4);
  const turns = [], readable = new Map();
  for (let i = 0; i < n; i++) {
    const copied = chance(0.4), hasBefore = chance(0.8), unconfirmed = chance(0.2), key = pick(['k1', 'k2']);
    const turn = {id: 't' + i, ...(copied ? {copiedFrom: 'x'} : {}), checkpoint: hasBefore ? {before: 'b' + i} : {}};
    turns.push(turn); if (hasBefore) readable.set('b' + i, {id: 'b' + i, key, unconfirmed});
  }
  const branch = {turns, branch: hasBaseline ? {compare: {baseline: 'base'}} : {compare: {}}};
  readable.set('base', {id: 'base', key: baselineKey});
  const read = id => readable.get(id);
  const res = mod.compareDiffBase(branch, read);
  const code = res.record ? (res.prepMixed ? 1 : 0) : 2;
  const firstIdx = turns.findIndex(t => !copiedTurn(t));
  const col = (f, g) => L(turns, (t, i) => f(t, i));
  const rec = i => readable.get('b' + i);
  const packet = `diff ${B(hasBaseline && !!readable.get('base'))} ${T(baselineKey)} ${L(turns, t => copiedTurn(t) ? 1 : 0)} ${L(turns, (t, i) => rec(i) ? 1 : 0)} ${L(turns, (t, i) => T(rec(i)?.key ?? ''))} ${L(turns, (t, i) => rec(i)?.unconfirmed ? 1 : 0)}`;
  void firstIdx; void col;
  return {spec: String(code), lair: String(code), kd: false, packet};
}

const rows = [];
const push = (c, kind) => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.kd ? kind : '-'} ${c.packet}`].join('\t'));
const boundary = [];
const total = Number(values.random);
for (let i = 0; i < total; i++) {
  const r = rnd();
  if (r < 0.12) { const c = firstCase(); push(c, 'KD1'); }
  else if (r < 0.24) push(peerCase(), 'KD');
  else if (r < 0.36) {
    const {body, judge, core} = chainCase();
    facts = {exists: new Set(), same: new Set(), readable: new Set()};
    core.deps.vault.diffSnapshots = async () => [{path: 'p', status: 'M'}];
    core.find = () => undefined;
    const out = await core.judge({kind: 'restore', target: {id: 'T', key: '/w', at: 'x', excluded: [], excludedTruncated: false}, session: {id: 'S', turns: []}, key: '/w'}, judge);
    const unknownAll = out.items.length === 1 && out.items[0].reason === 'broken';
    const link = l => `${T(l.id)} ${O(l.prev)} ${B(l.changesOverflow)} ${B(l.broken)}`;
    rows.push([JSON.stringify(unknownAll ? '1' : '0'), JSON.stringify(unknownAll ? '1' : '0'), `- chain ${L(body, link)} ${T('T')} ${link(judge)}`].join('\t'));
  } else if (r < 0.46) push(diffCase(), 'KD');
  else {
    const c = judgeCase(i % 7 === 0);
    const res = await runJudge(c);
    rows.push([JSON.stringify(res.spec), JSON.stringify(res.lair), `${res.kd ? 'KD2' : '-'} judge ${judgePacket(c)}`].join('\t'));
  }
}
void boundary;
process.stdout.write(rows.join('\n') + '\n');
