// LMAP-UR judge: Lair src/backend/file-restore.ts at f332d96f1 (judgeApply), exact line cuts, run as Lair with fake host facts
// (lstat / vault / store / session titles / matchesSnapshot are scenario tables). Output rows: spec<TAB>lair<TAB>packet.
// Known difference KD-2: items and paths sort by UTF-16 code units in Lair; the port sorts bytes (U+E000..U+FFFF next to astral characters).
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
const FR = 'src/backend/file-restore.ts', PIN = 'f332d96f1';
const read = path => source
  ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const lines = read(FR).split('\n');
const cut = (a, b) => lines.slice(a - 1, b).join('\n');
const CUTS = [[101, 114], [116, 116], [121, 142], [144, 167], [170, 172], [188, 193], [617, 736], [738, 738], [740, 740], [655, 655], [656, 656]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [FR, cut(a, b)])));
  process.exit(0);
}
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`line ${n} is not ${text}`); };
expect(101, 'const REASON_ORDER'); expect(116, 'const APPLY_PATHS'); expect(121, 'function ownerSlot'); expect(144, 'function reasonNote');
expect(170, 'export function excludedAt'); expect(188, 'function safeParts'); expect(617, 'private async judgeApply('); expect(655, 'const paths = [...new Set(');
expect(656, 'APPLY_PATHS'); expect(738, 'items.sort'); expect(740, 'const base = [...chain]');

// ---- stubs ----
const wire = (key, args) => ({key, args});
class WireError { constructor(i18n, text) { this.i18n = i18n; this.text = text; } }
const wireReason = () => ({reason: '', reasonEn: ''});
let facts = null;
const lstat = async abs => { if (!facts.exists.has(abs)) throw new Error('ENOENT'); return {}; };
const matchesSnapshot = async (abs, wanted) => facts.same.has(abs);
const within = (root, cand) => cand === root || cand.startsWith(root.endsWith('/') ? root : root + '/');
const code = stripTypeScriptTypes('(function () {\n' + [cut(101, 114), cut(116, 116), cut(121, 142), cut(144, 167), cut(170, 172), cut(188, 193)].join('\n').replace(/^export /gm, '') + `
class Core {
${cut(617, 736).replace('private async judgeApply', 'async judgeApply')}
${cut(738, 738)}
${cut(740, 740)}
    return { items, base: base ? chain.indexOf(base) : -1, others: [...others.keys()], unknownAll };
  }
}
return { sharedPeer, sharedWithMe, Core };
})`);
const mod = new Function('wire', 'WireError', 'wireReason', 'lstat', 'matchesSnapshot', 'within', 'join', 'isAbsolute', 'sep',
  'return ' + code)(wire, WireError, wireReason, lstat, matchesSnapshot, within, join, isAbsolute, '/')();
const lairSort = new Function('items', cut(738, 738));
const byteLess = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));
const unionLair = new Function('apply', 'branchChanges', cut(655, 655) + '\nreturn paths;');
const limitLair = new Function('paths', 'APPLY_PATHS', 'wire', 'WireError', cut(656, 656) + '\nreturn false;');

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
const SIDS = ['O', 'G', 'A', 'B'], TIDS = ['t1', 't2', 't3', 't4'];
const PATHS = ['a', 'b/c', 'd.txt', 'e/f', 'ü', 'g/h', '한', 'dir/x', 'k', 'm/n/o', '😀', '～', 'x y'];
const UNSAFE = ['../up', '.git/cfg', 'a//b', '/abs', 'q\\r'];

function slotOf(table, r) {
  const key = r.sessionId + '|' + r.turnId;
  if (!table.has(key)) table.set(key, {concurrent: chance(cp(0.25)) ? subset(SIDS, 0.4).map(sessionId => ({sessionId})) : [], concurrentOverflow: chance(cp(0.1))});
  return table.get(key);
}


let calm = false;
const cp = p => (calm ? p / 12 : p);
const sortLair = list => [...list].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const sortSpec = list => [...list].sort(byteLess);

function applyCase(extreme) {
  calm = !extreme && chance(0.5);
  const slots = new Map();
  const slotAny = (sessionId, turnId) => slotOf(slots, {sessionId, turnId});
  const nBody = Math.floor(rnd() * 5);
  const body = [];
  let prevId = 'T';
  const ops = {o1: chance(0.7) ? {id: 'o1', sessionId: pick(SIDS)} : undefined, o2: chance(0.5) ? {id: 'o2', sessionId: pick(SIDS)} : undefined};
  for (let i = 0; i < nBody; i++) {
    const id = 'R' + (i + 1);
    const r = {id, prev: chance(1 - cp(0.12)) ? prevId : (chance(0.5) ? undefined : 'Z'), owner: calm ? (chance(0.85) ? 'request' : pick(owners)) : pick(owners), stage: pick(stages),
      sessionId: calm ? (chance(0.8) ? 'O' : pick(SIDS)) : pick(SIDS), turnId: calm ? (chance(0.8) ? 't1' : pick(TIDS)) : pick(TIDS),
      opId: chance(0.5) ? pick(['o1', 'o2', 'o3']) : undefined, broken: chance(cp(0.08)), changesOverflow: chance(cp(0.06)), mixed: chance(calm ? 0.12 : 0.15), unconfirmed: chance(calm ? 0.1 : 0.12),
      interleaved: chance(cp(0.12)), peersOverflow: chance(cp(0.08)), peers: chance(cp(0.25)) ? subset(chance(0.2) ? [...SIDS, ''] : SIDS, 0.4) : [], changes: []};
    r.madeSession = r.opId && ops[r.opId] ? ops[r.opId].sessionId : undefined;
    for (const path of subset(extreme ? [...PATHS, ...UNSAFE] : PATHS, 0.3)) r.changes.push({path, status: pick(['M', 'D', 'A', 'MD'])});
    if (chance(0.1) && r.changes.length) r.changes.push({...r.changes[0], status: pick(['D', 'M'])});
    body.push(r);
    slotAny(r.sessionId, r.turnId);
    prevId = id;
  }
  const judgeRec = {id: 'J', prev: chance(1 - cp(0.1)) ? prevId : undefined, broken: chance(cp(0.08)), changesOverflow: chance(cp(0.06)), changes: subset(PATHS, 0.25).map(path => ({path, status: 'M'}))};
  const sessions = [...SIDS, ...(chance(0.5) ? [''] : [])].map(id => ({id, title: chance(0.6) ? pick(['Alpha', '안녕', 'T 2', '😀 x', '  Alpha  ', '  ']) : '', temporary: chance(0.3)}));
  const peerRecord = id => { const r = {id, prev: undefined, owner: 'request', stage: 'after', sessionId: pick(SIDS), turnId: pick(TIDS), opId: undefined, madeSession: undefined, broken: false, changesOverflow: false,
    mixed: false, unconfirmed: false, interleaved: chance(cp(0.2)), peersOverflow: chance(cp(0.15)), peers: chance(cp(0.35)) ? subset(chance(0.2) ? [...SIDS, ''] : SIDS, 0.4) : [], changes: [], excluded: [], excludedTruncated: false};
    slotAny(r.sessionId, r.turnId); return r; };
  const originAfter = peerRecord('OA'), branchAfter = peerRecord('BA'), diffBase = peerRecord('DB');
  const branchPaths = subset(extreme ? [...PATHS, ...UNSAFE] : PATHS, 0.4);
  const cands = branchPaths.map(path => ({path, status: pick(['D', 'A', 'M', 'MD'])}));
  const originChanges = subset(extreme ? [...PATHS, ...UNSAFE] : PATHS, 0.4).map(path => ({path}));
  const excludedOf = () => subset([...PATHS, 'e/', 'b/', 'zz/'], 0.2).map(path => ({path, reason: 'x'}));
  branchAfter.excluded = excludedOf(); branchAfter.excludedTruncated = chance(cp(0.15));
  const target = {kind: 'apply', target: {id: 'T', key: '/w', at: '2026-12-08', excluded: excludedOf(), excludedTruncated: false}, session: {id: 'G'}, origin: {id: 'O'}, key: '/w', turnId: 'tg',
    apply: {diffBase, branchAfter, originAfter, originChanges, originTurn: {id: 't1'}, worktreeId: undefined, prepMixed: false}};
  facts = {exists: new Set(), same: new Set(), readable: new Set()};
  for (const path of [...PATHS, ...UNSAFE]) {
    const abs = join('/w', ...path.split('/'));
    if (chance(0.4)) facts.exists.add(abs);
    if (chance(0.4)) facts.same.add(abs);
    if (chance(0.7)) facts.readable.add(path);
  }
  const other = [];
  for (let i = 0; i < (calm ? 0 : Math.floor(rnd() * 3)); i++) other.push({key: pick(['/w/sub', '/', '/zz', '/w']), changesOverflow: chance(0.1), broken: chance(0.1), changes: subset(PATHS, 0.3).map(path => ({path}))});
  const deps = {
    store: {checkpointsSince: () => [...body, judgeRec], checkpointsOfOtherKeysSince: () => other, readRestoreOp: id => ops[id]},
    vault: {diffSnapshots: async () => cands.map(c => ({...c})), readFile: async (id, path) => (facts.readable.has(path) ? Buffer.from('x') : undefined)},
    session: id => sessions.find(s => s.id === id) && {...sessions.find(s => s.id === id)},
  };
  const find = id => ({turns: TIDS.map(t => ({id: t, checkpoint: slotAny(id, t)}))});
  return {body, judgeRec, target, deps, find, sessions, cands, originChanges, other, slots, originAfter, branchAfter, diffBase, ops};
}

const itemText = i => [i.path, i.group, i.wouldDo ?? '-', i.reason ?? '-', i.sessionTitle ?? '-', i.temporary ? 1 : 0, i.source ?? '-', i.branchStatus ?? '-', i.note ?? ''].join('\t');
async function runApply(c) {
  const core = new mod.Core();
  core.deps = c.deps;
  core.find = c.find;
  const out = await core.judgeApply(c.target, c.judgeRec);
  const base = out.base < 0 ? '-' : String(out.base);
  const tail = '|' + base + '|' + out.others.join(',') + '|' + (out.unknownAll ? 1 : 0);
  const lairItems = [...out.items]; lairSort(lairItems);
  const specItems = [...out.items].sort((a, b) => byteLess(a.path, b.path));
  const lair = lairItems.map(itemText).join('\n') + tail, spec = specItems.map(itemText).join('\n') + tail;
  return {lair, spec, kd: lair !== spec, out};
}

function applyPacket(c, order) {
  const slot = r => slotOf(c.slots, r);
  const t = c.target;
  const overlapAbs = [];
  let overlapAll = false;
  for (const item of c.other) {
    if (!within(t.key, item.key) && !within(item.key, t.key)) continue;
    if (item.changesOverflow || item.broken) overlapAll = true;
    for (const change of item.changes) overlapAbs.push(join(item.key, ...change.path.split('/')));
  }
  const branchMap = new Map(c.cands.map(x => [x.path, x.status[0]]));
  const originPaths = new Set(c.originChanges.map(x => x.path));
  const paths = order([...new Set([...c.originChanges.map(x => x.path), ...branchMap.keys()])]);
  const statusIx = s => (s === undefined ? -1 : 'AMD'.indexOf(s));
  const fact = path => { const abs = join(t.key, ...path.split('/'));
    return `${T(path)} ${B(isAbsolute(path))} ${statusIx(branchMap.get(path))} ${B(facts.exists.has(abs))} ${B(facts.readable.has(path))} ${B(facts.same.has(abs))} ${B(overlapAll || overlapAbs.includes(abs) ? overlapAbs.includes(abs) : false)} ${B(originPaths.has(path))}`; };
  const peerTok = r => recTokens(r, slot(r));
  return [
    L(c.body, r => recTokens(r, slot(r))), recTokens({...c.judgeRec, owner: 'request', stage: 'judge', sessionId: '', turnId: '', changes: c.judgeRec.changes}, {concurrent: [], concurrentOverflow: false}),
    T('T'), L(paths, fact),
    T('O'), T('G'), T('t1'), B(overlapAll), L(c.judgeRec.changes, x => T(x.path)), L(t.target.excluded, e => T(e.path)), L(t.apply.branchAfter.excluded, e => T(e.path)),
    B(t.apply.branchAfter.excludedTruncated), L(c.sessions, s => `${T(s.id)} ${T(s.title.trim())} ${B(s.temporary)}`),
    peerTok(c.originAfter), peerTok(c.branchAfter), peerTok(c.diffBase),
  ].join(' ');
}

// ---- other cases ----
function peerRec() {
  const r = {sessionId: pick(SIDS), turnId: pick(TIDS), peers: chance(0.5) ? subset(['A', 'B', 'O', 'G'], 0.4) : [], peersOverflow: chance(0.15), interleaved: chance(0.15)};
  const slot = {concurrent: chance(0.5) ? subset(['A', 'B', 'O', 'G'], 0.4).map(sessionId => ({sessionId})) : [], concurrentOverflow: chance(0.15)};
  if (chance(0.15)) slot.concurrent.push(...slot.concurrent);
  return {r, slot, find: id => (id === r.sessionId ? {turns: [{id: r.turnId, checkpoint: slot}]} : undefined)};
}
const peerTokens = (r, slot) => recTokens({id: 'p', prev: undefined, owner: 'request', stage: 'before', sessionId: r.sessionId, turnId: r.turnId, opId: undefined, madeSession: undefined,
  broken: false, changesOverflow: false, mixed: false, unconfirmed: false, interleaved: r.interleaved, peersOverflow: r.peersOverflow, changes: [], peers: r.peers}, slot);
function peerCase() {
  const {r, slot, find} = peerRec();
  const mine = subset(['A', 'B', 'O', 'G'], 0.4);
  const peer = mod.sharedPeer(r, find);
  const lair = (peer === undefined ? 'N' : 'S:' + peer) + '|' + (mod.sharedWithMe(r, mine, find) ? 1 : 0);
  return {spec: lair, lair, kd: false, packet: `peer ${peerTokens(r, slot)} ${L(mine, T)}`};
}
async function chainCase() {
  const c = applyCase(false);
  c.cands = []; c.originChanges = [];
  const link = l => `${T(l.id)} ${O(l.prev)} ${B(l.changesOverflow)} ${B(l.broken)}`;
  const core = new mod.Core();
  core.deps = c.deps; core.find = c.find;
  const out = await core.judgeApply(c.target, c.judgeRec);
  const v = out.unknownAll ? '1' : '0';
  return {spec: v, lair: v, kd: false, packet: `chain ${L(c.body, link)} ${T('T')} ${link(c.judgeRec)}`};
}
const WORDS = ['a', 'b', 'c/d', 'ü', '한', '😀', '～', 'e/f', 'a', 'b'];
function pathsCase() {
  const origin = Array.from({length: Math.floor(rnd() * 6)}, () => pick(WORDS) + (chance(0.3) ? pick(WORDS) : ''));
  const branch = Array.from({length: Math.floor(rnd() * 6)}, () => pick(WORDS) + (chance(0.3) ? pick(WORDS) : ''));
  const lair = unionLair({originChanges: origin.map(path => ({path}))}, new Map(branch.map(p => [p, 'M']))).join('\n');
  const spec = [...new Set([...origin, ...branch])].sort(byteLess).join('\n');
  return {spec, lair, kd: lair !== spec, packet: `paths ${L(origin, T)} ${L(branch, T)}`};
}
function limitCase() {
  const count = pick([0, 1, 2999, 3000, 3001, 3002, 5000, Math.floor(rnd() * 10000)]);
  let lair = 'N';
  try { limitLair(new Array(count), 3000, wire, WireError); } catch (e) { if (e instanceof WireError) lair = 'S:' + count; else throw e; }
  return {spec: lair, lair, kd: false, packet: `limit ${count} 3000`};
}

const rows = [];
const push = (c, kind) => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.kd ? kind : '-'} ${c.packet}`].join('\t'));
const total = Number(values.random);
for (let i = 0; i < total; i++) {
  const r = rnd();
  if (r < 0.06) push(limitCase(), 'KD');
  else if (r < 0.14) push(pathsCase(), 'KD2');
  else if (r < 0.26) push(peerCase(), 'KD');
  else if (r < 0.36) push(await chainCase(), 'KD');
  else {
    const c = applyCase(i % 7 === 0);
    const res = await runApply(c);
    rows.push([JSON.stringify(res.spec), JSON.stringify(res.lair), `${res.kd ? 'KD2' : '-'} apply ${applyPacket(c, sortSpec)}`].join('\t'));
  }
}
process.stdout.write(rows.join('\n') + '\n');
