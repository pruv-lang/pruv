// LMAP-UY judge: Lair src/backend/sync-engine.ts at 8abc683d7 (`wanted`, `push`, `pull`, `fixFolderNames`, `canonical`, `SAFE_ID`), the exact methods run as Lair
// with fake host results (store rows, manifests, host folders are the scenario; consider / publish / pushBlobs / rename are recording stubs).
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The spec lane is a JS model of the port's rules (below).
// Known differences:
//   KD1  a counter at 2^53-1 stays there in the port (Lair adds 1 and leaves the safe range).
//   KD2  ids / keys / device ids compare in byte (UTF-8) order in the port; JS compares UTF-16 units (differs for astral vs U+E000..U+FFFF).
//   KD4  only ASCII white space is trimmed by `trimEnd` (JS also strips Unicode spaces and U+FEFF).
//   KD8  `slice(0, n)` by UTF-16 units: an astral character that would straddle the cut is dropped in the port (Lair keeps a lone surrogate).
//   KD9  a pull key without ':' is dropped in the port (Lair reads kind = key.slice(0, -1), so `settingX` is a setting).
//   KD10 folder names are lowered by ASCII only in the port (JS toLowerCase is full Unicode).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const SE = 'src/backend/sync-engine.ts', PIN = '8abc683d7';
const read = path => source
  ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const lines = read(SE).split('\n');
const cut = (a, b = a) => lines.slice(a - 1, b).join('\n');
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`line ${n} is not ${text}`); };
const endOf = (start, close = '  }') => { let i = start; while (lines[i - 1] !== close) i++; return i; };
expect(23, 'const SAFE_ID'); expect(32, 'export function canonical'); expect(362, 'private wanted'); expect(464, 'async push(keys'); expect(522, 'async pull(keys');
expect(563, 'private fixFolderNames'); expect(469, "row.kind !== 'session'"); expect(479, 'waiting.has'); expect(502, 'canonical(mine.excluded)'); expect(547, 'SAFE_ID.test(id)');
const CANON = [32, endOf(32, '}')], WANTED = [362, endOf(362)], PUSH = [464, endOf(464)], PULL = [522, endOf(522)], FIX = [563, endOf(563)];
const CUTS = [[23, 23], CANON, WANTED, PUSH, PULL, FIX];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [SE, cut(a, b)])));
  process.exit(0);
}

// ---- host stubs and the compiled Lair class ----
const strip = code => stripTypeScriptTypes(code);
const classSrc = strip(`${cut(...CANON).replace('export function', 'function')}\n${cut(23)}\nclass Px {\n${cut(...WANTED)}\n${cut(...PUSH)}\n${cut(...PULL)}\n${cut(...FIX)}\n}`) + '\nreturn Px;';
if (process.env.DBG) console.error(classSrc);
const CUR = {manifests: new Map(), mine: undefined};
class SyncFolder { readManifest(_keys, id) { return id === CUR.me ? CUR.mine : CUR.manifests.get(id); } }
const VALID_VV = {ok: 1};
const vvValid = v => v === VALID_VV;
const Px = new Function('SyncFolder', 'vvValid', classSrc)(SyncFolder, vvValid);

// ---- packet tokens ----
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const T = hex;
const B = v => (v ? '1' : '0');
const vvText = vv => Object.entries(vv).map(([d, n]) => `${T(d)}:${n}`).join(',');
const byteCmp = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));
const KINDS = ['setting', 'folder', 'session'];

// ---- push ----
async function pushLair(c) {
  const ev = [];
  let flushed = false, patched = false;
  const config = {deviceId: c.me, deviceName: c.name, excluded: c.excluded.length || c.excludedDefined ? c.excluded : undefined, reconciling: c.reconciling,
    items: {settings: c.settings, records: c.records, attachments: c.attachments}, manifestStale: c.stale};
  const rowOf = (kind, id) => c.rows.find(r => KINDS[r.kind] === kind && r.id === id);
  const px = new Px();
  CUR.me = c.me; CUR.mine = c.mine ? {deviceName: c.mine.name, excluded: c.mine.excluded} : undefined;
  px.config = () => config;
  px.assertVaultFormat = () => {};
  px.store = {
    syncDirtyList: () => c.rows.map(r => ({kind: KINDS[r.kind], id: r.id})),
    syncItem: (kind, id) => { const r = rowOf(kind, id); return r.cur ? {hash: r.cur.hash, vv: Object.fromEntries(r.cur.vv)} : undefined; },
    syncSetItem: () => {},
    syncClearDirty: done => { ev.push(`clear:${done.map(r => T(r.id)).join(',')}`); },
  };
  px.liveSession = id => { const r = c.rows.find(x => x.id === id && x.kind === 2); return r && r.live ? {id, sync: r.synced ? {owner: 'x'} : undefined} : undefined; };
  px.host = {stampOwner: id => { ev.push(`st:${T(id)}`); }};
  px.vaultItemKeys = () => new Set(c.rows.filter(r => r.vaultHas).map(r => `${KINDS[r.kind]}:${r.id}`));
  px.local = (kind, id) => { const r = rowOf(kind, id); return {exists: r.present, deleted: false, body: {}, hash: r.hash, updatedAt: ''}; };
  px.pushBlobs = async (_keys, _folder, session) => { ev.push(`b:${T(session.id)}`); };
  px.publish = (_keys, _config, _folder, _kind, id, vv) => { ev.push(`P:${T(id)}:${vvText(vv)}`); };
  px.markStale = () => {};
  px.flushManifest = () => { flushed = true; };
  px.patchConfig = () => { patched = true; };
  const n = await px.push({});
  const clear = ev.findIndex(e => e.startsWith('clear:'));
  const clearText = ev[clear];
  ev.splice(clear, 1);
  return [...ev, `m:${B(flushed)}`, clearText, `L:${B(patched)}`, `n:${n}`].join(' ');
}
function pushSpec(c) {
  const ev = [];
  const wantedKind = k => (k === 0 ? c.settings : c.records);
  for (const r of c.rows) if (r.kind === 2 && c.records && r.live && !r.synced) ev.push(`st:${T(r.id)}`);
  let bumped = 0;
  const cleared = [];
  for (const r of c.rows) {
    if (!wantedKind(r.kind)) continue;
    if (c.reconciling && r.vaultHas && !r.cur) continue;
    if (!r.present) { cleared.push(T(r.id)); continue; }
    const blobs = r.kind === 2 && c.attachments && r.live;
    if (r.cur && r.hash !== undefined && r.cur.hash === r.hash) { if (blobs) ev.push(`b:${T(r.id)}`); cleared.push(T(r.id)); continue; }
    const vv = r.cur ? r.cur.vv.map(([d, n]) => [d, n]) : [];
    const at = vv.findIndex(([d]) => d === c.me);
    if (at >= 0) { if (vv[at][1] < 9007199254740991) vv[at][1] += 1; } else vv.push([c.me, 1]);
    if (blobs) ev.push(`b:${T(r.id)}`);
    ev.push(`P:${T(r.id)}:${vv.map(([d, n]) => `${T(d)}:${n}`).join(',')}`);
    bumped += 1;
    cleared.push(T(r.id));
  }
  const same = c.mine && c.mine.name === c.name && c.mine.excluded.length === c.excluded.length && c.mine.excluded.every((x, i) => x === c.excluded[i]);
  const due = bumped > 0 || c.stale || !c.mine || !same;
  return [...ev, `m:${B(due)}`, `clear:${cleared.join(',')}`, `L:${B(bumped > 0 || cleared.length > 0)}`, `n:${bumped}`].join(' ');
}
const pushText = c => ['push', T(c.me), T(c.name), c.excluded.length, ...c.excluded.map(T), B(c.reconciling), B(c.settings), B(c.records), B(c.attachments), B(c.stale),
  c.mine ? [T(c.mine.name), c.mine.excluded.length, ...c.mine.excluded.map(T)].join(' ') : '-', c.rows.length,
  ...c.rows.map(r => [r.kind, T(r.id), B(r.live), B(r.synced), B(r.vaultHas), B(r.present),
    r.cur ? [T(r.cur.hash), r.cur.vv.length, ...r.cur.vv.flatMap(([d, n]) => [T(d), n])].join(' ') : '-', r.hash === undefined ? '-' : T(r.hash)].join(' '))].join(' ');

// ---- pull ----
async function pullLair(c) {
  const log = [];
  const config = {deviceId: 'me', items: {settings: c.settings, records: c.records}, manifestStale: false};
  const px = new Px();
  const self = {id: 'me', self: true, name: 'me'};
  CUR.manifests = new Map(c.devs.filter(d => d.manifest).map(d => [d.id, {items: Object.fromEntries(d.manifest.map(([key, ok], i) => [key, entryOf(ok, i)]))}]));
  CUR.me = 'me'; CUR.mine = undefined;
  px.config = () => config;
  px.devices = () => ({devices: [self, ...c.devs.map(d => ({id: d.id, self: d.self, name: 'n'}))], excluded: new Set(c.devs.filter(d => d.excluded).map(d => d.id))});
  px.consider = async (_keys, _config, _folder, kind, id, candidate) => { log.push(`c:${kind}:${T(id)}@${T(candidate.deviceId)}`); };
  px.host = {folders: () => new Map()};
  px.retryMissingBlobs = () => {};
  px.flushManifest = () => {};
  px.patchConfig = () => {};
  await px.pull({});
  return log.join(' ');
}
function entryOf(ok, i) {
  if (ok) return {vv: VALID_VV, hash: 'h', file: 'f'};
  return [null, {vv: {bad: -1}, hash: 'h', file: 'f'}, {vv: VALID_VV, hash: 5, file: 'f'}, {vv: VALID_VV, hash: 'h', file: 7}][i % 4];
}
function pullSpec(c) {
  const keys = [];
  const cands = new Map();
  for (const d of c.devs) {
    if (d.self || d.excluded || !d.manifest) continue;
    for (const [key, ok] of d.manifest) { if (!ok) continue; if (!cands.has(key)) { cands.set(key, []); keys.push(key); } cands.get(key).push(d.id); }
  }
  const out = [];
  for (const key of keys) {
    const at = key.indexOf(':');
    if (at < 0) continue;
    const kind = key.slice(0, at), id = key.slice(at + 1);
    const rank = KINDS.indexOf(kind);
    if (rank < 0 || !(rank === 0 ? c.settings : c.records)) continue;
    if (rank === 2 && !/^[A-Za-z0-9_-]{1,64}$/.test(id)) continue;
    out.push({rank, id, key});
  }
  out.sort((a, b) => a.rank - b.rank || byteCmp(a.id, b.id));
  const log = [];
  for (const k of out) for (const d of [...cands.get(k.key)].sort(byteCmp)) log.push(`c:${KINDS[k.rank]}:${T(k.id)}@${T(d)}`);
  return log.join(' ');
}
const pullText = c => ['pull', B(c.settings), B(c.records), c.devs.length, ...c.devs.map(d => [T(d.id), B(d.self), B(d.excluded),
  d.manifest ? [d.manifest.length, ...d.manifest.flatMap(([k, ok]) => [T(k), B(ok)])].join(' ') : '-'].join(' '))].join(' ');

// ---- folders ----
async function foldersLair(c) {
  const px = new Px();
  const renames = [];
  px.host = {folders: () => new Map(c.folders.map(f => [f.id, {...f}])), renameFolder: f => { renames.push(`${T(f.id)}=${T(f.name)}`); }};
  px.fixFolderNames();
  return renames.join(' ');
}
const unitsOf = ch => (ch.codePointAt(0) > 0xffff ? 2 : 1);
const cutUnits = (text, max) => { let out = '', used = 0; for (const ch of text) { if (used + unitsOf(ch) > max) break; out += ch; used += unitsOf(ch); } return out; };
const lowerA = s => s.replace(/[A-Z]/g, ch => ch.toLowerCase());
const trimEndA = s => s.replace(/[ \t\n\v\f\r]+$/, '');
function foldersSpec(c) {
  const groups = new Map();
  const taken = new Set();
  for (const f of c.folders) {
    if (f.auto) continue;
    const low = lowerA(f.name);
    if (!groups.has(low)) groups.set(low, []);
    groups.get(low).push(f);
    taken.add(low);
  }
  const out = [];
  for (const list of groups.values()) {
    if (list.length < 2) continue;
    list.sort((a, b) => byteCmp(a.id, b.id));
    for (const f of list.slice(1)) {
      let n = 2, name = '';
      do { const suffix = ` ${n}`; name = `${trimEndA(cutUnits(f.name, 60 - suffix.length))}${suffix}`; n += 1; } while (taken.has(lowerA(name)));
      taken.add(lowerA(name));
      out.push(`${T(f.id)}=${T(name)}`);
    }
  }
  return out.join(' ');
}
const foldersText = c => ['folders', c.folders.length, ...c.folders.map(f => [T(f.id), T(f.name), B(f.auto)].join(' '))].join(' ');

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = list => list[Math.floor(rnd() * list.length)];
const chance = p => rnd() < p;
const int = n => Math.floor(rnd() * n);
const many = (n, f) => Array.from({length: n}, f);
const ASTRAL = '\u{1F600}', HIGH = '￮', BMPUP = '';
const hasNonAscii = s => /[^\x00-\x7f]/.test(s);
const hasAstral = s => /[\u{10000}-\u{10FFFF}]/u.test(s);

async function make(kind, c, text, lairFn, specFn, tagOf) {
  const spec = await specFn(c);
  const lair = await lairFn(c);
  let tag = '-';
  if (spec !== lair) {
    tag = tagOf(c);
    if (!tag) throw new Error(`unexplained difference ${kind}: ${spec} / ${lair}`);
  }
  return {spec, lair, tag, packet: `${kind} ${text}`};
}

const DEVICES = ['dev-a', 'dev-b', 'dev-c', 'phone', 'é-dev', '한글-dev', 'dev-' + ASTRAL, 'dev-' + HIGH];
const IDS = ['a1', 'b2', 'c3', 'd4', 'ü', '한', 'x y', 'z-9', ASTRAL, HIGH, BMPUP + 'q', '11111111-2222-3333-4444-555555555555'];
function pushCase(shape) {
  const me = pick(['me', 'dev-a', 'phone']);
  const excluded = pick([[], [], ['dev-x'], ['dev-x', 'dev-y'], ['a,b']]);
  const rowCount = shape?.rows ?? int(6);
  const ids = many(rowCount, (_, i) => `${pick(IDS)}${i}`);
  const rows = ids.map(id => {
    const hash = pick(['h1', 'h2', undefined]);
    const devs = many(int(4), () => pick(DEVICES)).filter((d, i, a) => a.indexOf(d) === i);
    const cur = chance(0.6) ? {hash: pick(['h1', 'h2']), vv: devs.map(d => [d, chance(0.03) ? pick([9007199254740991, 9007199254740990]) : 1 + int(9)])} : undefined;
    if (cur && chance(0.4) && !cur.vv.some(([d]) => d === me)) cur.vv.splice(int(cur.vv.length + 1), 0, [me, 1 + int(5)]);
    return {kind: int(3), id, live: chance(0.7), synced: chance(0.5), vaultHas: chance(0.4), present: chance(0.8), cur, hash};
  });
  const name = pick(['pc', 'phone', '노트']);
  const mine = chance(0.8) ? {name: chance(0.8) ? name : 'old', excluded: chance(0.8) ? [...excluded] : pick([[], ['dev-x'], ['dev-y', 'dev-x']])} : undefined;
  return {me, name, excluded, excludedDefined: chance(0.5), reconciling: chance(0.4), settings: chance(0.7), records: chance(0.8), attachments: chance(0.5), stale: chance(0.2), mine, rows};
}
const pushTag = c => (c.rows.some(r => r.cur && r.cur.vv.some(([d, n]) => d === c.me && n === 9007199254740991)) ? 'KD1' : null);
const pushRun = c => make('push', c, pushText(c).slice(5), pushLair, pushSpec, pushTag);

const KEYSET = {
  ok: () => `${pick(KINDS)}:${pick(IDS)}`,
  uuid: () => `session:${pick(['11111111-2222-3333-4444-555555555555', 'AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE'])}`,
  bad: () => pick(['session:AZaz09_-', 'session:bad id', 'session:', 'session:' + 'a'.repeat(65), 'session:' + 'a'.repeat(64), 'folder:', 'setting:', 'other:x', 'x:y', 'nocolon', 'session:é', 'Session:a', 'folder:a:b', ':x',
    'settingx', 'foldery', 'sessionz', 'settin:g']),
};
function pullCase() {
  const devs = many(1 + int(4), (_, i) => ({id: `${pick(DEVICES)}${i}`, self: chance(0.15), excluded: chance(0.15), manifest: chance(0.9)
    ? many(int(8), () => { const f = rnd(); return [f < 0.6 ? KEYSET.ok() : f < 0.75 ? KEYSET.uuid() : KEYSET.bad(), chance(0.85)]; }).filter(([k], i, a) => a.findIndex(([x]) => x === k) === i) : undefined}));
  return {settings: chance(0.8), records: chance(0.8), devs};
}
const pullTag = c => {
  const keys = c.devs.flatMap(d => (d.manifest ?? []).map(([k]) => k));
  if (keys.some(k => !k.includes(':'))) return 'KD9';
  if (keys.some(hasNonAscii)) return 'KD2';
  return null;
};
const pullRun = c => make('pull', c, pullText(c).slice(5), pullLair, pullSpec, pullTag);

const NAMES = ['Zeta', 'zeta', 'Work', 'work', 'WORK', 'Home', 'home 2', 'Home 2', 'Étude', 'étude', 'ÉTUDE', 'Αα', 'İstanbul', 'x', 'X', ' x', 'x ', 'a b', 'A B'];
function foldersCase(big) {
  const count = big ? 3 + int(10) : int(8);
  const long = chance(0.25) ? pick(['q', 'Q', '한', ASTRAL]).repeat(pick([57, 58, 59, 60, 61])) : undefined;
  const folders = many(count, (_, i) => {
    let name = pick(NAMES);
    if (long && chance(0.5)) name = long + pick(['', ' ', '\t', '\r', '\n', '\v', '\f', ' \r']);
    if (chance(0.1)) name = name + pick([' ', '　', '﻿', ASTRAL]);
    if (chance(0.06)) name = 'k'.repeat(55) + pick([' ', '  ', '   ', '\t ', '\r', '\r ', '\n', '\v', '\f', ASTRAL]) + 'tail';
    return {id: `${chance(0.12) ? pick([ASTRAL, HIGH, 'é', BMPUP]) : pick(['f', 'F', 'g'])}${i}`, name, auto: chance(0.15)};
  });
  if (chance(0.4)) { const base = pick(['Work', 'Home', 'x']); folders.push({id: 'zz1', name: base, auto: false}, {id: 'zz2', name: base + ' 2', auto: false}, {id: 'zz3', name: base + ' 3', auto: false}, {id: 'zz4', name: base.toUpperCase(), auto: false}); }
  if (chance(0.15)) { const exact = pick(['한'.repeat(58), 'q'.repeat(57) + 'é', 'é'.repeat(58), '한'.repeat(57) + 'q', 'q' + '한'.repeat(57)]); folders.push({id: 'e1', name: exact, auto: false}, {id: 'e2', name: exact, auto: false}); }
  return {folders};
}
const foldersTag = c => {
  if (c.folders.some(f => hasNonAscii(f.id))) return 'KD2';
  const names = c.folders.map(f => f.name);
  if (names.some(n => /[ 　﻿]/.test(n))) return 'KD4';
  if (names.some(hasAstral)) return 'KD8';
  if (names.some(hasNonAscii)) return 'KD10';
  return null;
};
const foldersRun = c => make('folders', c, foldersText(c).slice(8), foldersLair, foldersSpec, foldersTag);

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// exhaustive table of the per-row push decisions (every fact combination on one row), then manifest need combinations
for (const kind of [0, 1, 2]) for (const reconciling of [true, false]) for (const vaultHas of [true, false]) for (const present of [true, false]) for (const cur of [undefined, 'h1'])
  for (const hash of [undefined, 'h1', 'h2']) for (const live of [true, false]) for (const synced of [true, false]) for (const attachments of [true, false]) for (const settings of [true, false]) for (const records of [true, false]) {
    emit(await pushRun({me: 'me', name: 'pc', excluded: [], excludedDefined: false, reconciling, settings, records, attachments, stale: false, mine: {name: 'pc', excluded: []},
      rows: [{kind, id: 'r1', live, synced, vaultHas, present, cur: cur ? {hash: cur, vv: [['dev-a', 2], ['me', 3]]} : undefined, hash}]}));
  }
for (const stale of [true, false]) for (const mineKind of ['none', 'same', 'name', 'excl', 'excl-order', 'excl-len']) for (const rowSet of [[], ['bump'], ['done'], ['hold']]) {
  const excluded = ['dev-x', 'dev-y'];
  const mine = mineKind === 'none' ? undefined : {name: mineKind === 'name' ? 'old' : 'pc',
    excluded: mineKind === 'excl' ? ['dev-x', 'dev-z'] : mineKind === 'excl-order' ? ['dev-y', 'dev-x'] : mineKind === 'excl-len' ? ['dev-x'] : [...excluded]};
  const rowsOf = rowSet.map(k => ({kind: 2, id: 'r1', live: true, synced: true, vaultHas: k === 'hold', present: k !== 'done', cur: undefined, hash: 'h1'}));
  emit(await pushRun({me: 'me', name: 'pc', excluded, excludedDefined: true, reconciling: true, settings: true, records: true, attachments: false, stale, mine, rows: rowsOf}));
}
// pull key table: every kind / wanted combination over a fixed key set, then folder name edge table
for (const settings of [true, false]) for (const records of [true, false]) {
  const keys = ['setting:a', 'folder:a', 'session:11111111-2222-3333-4444-555555555555', 'session:' + 'a'.repeat(64), 'session:' + 'a'.repeat(65), 'session:', 'folder:', 'nocolon', 'setting:é', 'other:a', 'settingx', 'x:y'];
  emit(await pullRun({settings, records, devs: [{id: 'dev-b', self: false, excluded: false, manifest: keys.map(k => [k, true])}, {id: 'dev-a', self: false, excluded: false, manifest: keys.map(k => [k, true])},
    {id: 'dev-c', self: true, excluded: false, manifest: [['setting:a', true]]}, {id: 'dev-d', self: false, excluded: true, manifest: [['folder:b', true]]}]}));
}
const total = Number(values.random);
const kinds = [[0.5, () => pushRun(pushCase())], [0.75, () => pullRun(pullCase())], [1.01, () => foldersRun(foldersCase(chance(0.5)))]];
for (let i = 0; i < total; i++) {
  const r = rnd();
  emit(await kinds.find(([p]) => r < p)[1]());
}
process.stdout.write(rows.join('\n') + '\n');
