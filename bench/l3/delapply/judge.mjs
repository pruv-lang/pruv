// Lair 6abd85a4d. Runs the exact source lines of src/backend/delegation-write.ts (lineTotals, matches, hasSha, judgeAttempt,
// previewOf, applyPlan, pathBounds, undoPlan, reconcileInterrupted) with fakes for the host callees (readCurrent, the vault,
// sha256, safeParts, the wire texts). Usage: node judge.mjs <cases|perf> <lair copy dir or ''> <seed> <random count>
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '6abd85a4d';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 300);
const FILE = 'src/backend/delegation-write.ts';
const SHA = 'e70ae152aaa5429b60c3349f6d2c463b9a15d711d1277f21310d6d7e736cbba5';
const text = copy
  ? readFileSync(posix.join(copy, FILE), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${FILE}`], { encoding: 'utf8', maxBuffer: 1 << 26 });
if (createHash('sha256').update(text).digest('hex') !== SHA) throw Error(`Expected ${FILE} at ${commit}`);
const lines = text.split('\n');
function cut(first, last, starts) {
  const block = lines.slice(first - 1, last).join('\n');
  if (!block.trimStart().startsWith(starts)) throw Error(`Lair ${commit} ${FILE} cut changed at ${first}`);
  return block.replace(/^export /gm, '');
}
const lair = {
  totals: cut(479, 484, 'export function lineTotals'),
  matches: cut(511, 524, 'function matches'),
  judge: cut(550, 582, 'export async function judgeAttempt'),
  plan: cut(734, 753, 'export function applyPlan'),
  bounds: cut(761, 799, 'function pathBounds'),
  recon: cut(809, 859, 'export async function reconcileInterrupted'),
};

// Host callees (not ported): readCurrent, the vault reads, sha256, safeParts, the wire texts, WireError.
const fake = `
  const process = { platform: 'linux' };
  const sha = value => createHash('sha256').update(value).digest('hex');
  const reasonOf = error => String(error?.message ?? error);
  const wire = (key, args) => ({ key, args });
  const wireReason = error => ({ reason: reasonOf(error), inner: error instanceof WireError ? error.wired.key : undefined });
  const wireLocal = (i18n, text, lang) => text;
  class WireError extends Error { constructor(wired, message) { super(message); this.wired = wired; } }
  const safeParts = path => path.startsWith('!') ? undefined : path.split('/');
  const digestOfSnapshot = file => file ? file.kind + ':' + sha(file.bytes) : 'none';
  const digestOf = current => current.kind;
  let world = { currents: {}, vault: new Map() };
  async function readCurrent(root, parts) { return world.currents[parts.join('/')] ?? { kind: 'none' }; }
`;
const api = eval(stripTypeScriptTypes(`
  ${fake}
  ${lair.totals}
  ${lair.matches}
  ${lair.judge}
  ${lair.plan}
  ${lair.bounds}
  ${lair.recon}
  ({ lineTotals, judgeAttempt, previewOf, applyPlan, pathBounds, undoPlan, reconcileInterrupted,
     setWorld: w => { world = w; }, setPlatform: p => { process.platform = p; } })
`));
const vaultOf = w => ({ readFile: async (id, path) => {
  const value = w.vault.get(id + '|' + path);
  if (value === 'throw') throw new Error('boom');
  return value;
} });

// ---- packet words (the harness reads the same words) ----
const sha256 = v => createHash('sha256').update(v).digest('hex');
const hex = v => Buffer.from(v).toString('hex');
const str = v => 'x' + hex(v);
const opt = v => v == null ? '-' : 'x' + hex(v);
const flag = v => v ? 1 : 0;
const SNAPK = { file: 0, exec: 1, link: 2 };
const CURK = { none: 0, file: 1, exec: 2, link: 3, other: 4 };
const snapTok = s => s == null ? '-' : `${SNAPK[s.kind]} ${str(sha256(s.bytes))}`;
const curTok = c => c.kind === 'file' || c.kind === 'exec' ? `${CURK[c.kind]} ${str(sha256(c.bytes))}`
  : c.kind === 'link' ? `3 ${str(sha256(c.target))}` : `${CURK[c.kind]} x`;
const cases = [];
function emit(name, fields, answer, kd = '') { cases.push({ name, packet: [name.split('_')[0], ...fields].join(' '), answer, kd }); }

// ---- deterministic random ----
let state = seed >>> 0;
function rnd() { state = (state + 0x6D2B79F5) >>> 0; let t = state; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }
const pick = n => Math.floor(rnd() * n);
const one = list => list[pick(list.length)];
const chance = p => rnd() < p;
const many = (max, make) => Array.from({ length: pick(max + 1) }, make);
const BYTES = ['a', 'b', 'c', ''];
const snap = () => { const k = one(['file', 'file', 'exec', 'link']); return { kind: k, bytes: Buffer.from(one(BYTES)) }; };
const optSnap = () => chance(0.2) ? undefined : snap();
const curOf = () => {
  const k = one(['none', 'file', 'file', 'exec', 'link', 'other']);
  if (k === 'file' || k === 'exec') return { kind: k, bytes: Buffer.from(one(BYTES)) };
  if (k === 'link') return { kind: 'link', target: one(BYTES) };
  if (k === 'other') return { kind: 'other', reason: 'X', reasonI18n: wire('x') };
  return { kind: 'none' };
};
const wire = key => ({ key });

// ---- judgeAttempt + previewOf ----
const REASON = { '이미 같습니다.': 0, '쓸 수 없는 경로입니다.': 1, '위임을 맡긴 뒤 원래 폴더에서 바뀌었습니다.': 4 };
const reasonCode = r => r === undefined ? '-' : r in REASON ? REASON[r] : r.startsWith('스냅숏을 읽지 못했습니다.') ? 2 : 3;
async function judgeCase(files, windows, name = 'judge') {
  const w = { currents: {}, vault: new Map() };
  const attemptFiles = [];
  files.forEach((f, i) => {
    const path = (f.safe ? 'p' : '!p') + i;
    attemptFiles.push({ path, kind: f.kind });
    w.currents[path] = f.cur;
    w.vault.set('BASE|' + path, f.snapErr === 'base' ? 'throw' : f.base);
    w.vault.set('AFTER|' + path, f.snapErr === 'cand' ? 'throw' : f.cand);
  });
  api.setWorld(w);
  api.setPlatform(windows ? 'win32' : 'linux');
  const result = await api.judgeAttempt({ vault: vaultOf(w), root: '/r', base: { id: 'BASE' }, after: { id: 'AFTER' },
    attempt: { id: 'A', startCheckpoint: 'S', afterCheckpoint: 'AFTER', files: attemptFiles }, skipConflicts: false });
  const at = []; files.forEach((f, i) => { if (f.kind !== 'unknown') at.push(i); });
  const rows = result.items.map((item, k) => `${at[k]},${item.action === 'write' ? 0 : 1},${{ apply: 0, same: 1, conflict: 2 }[item.state]},${reasonCode(item.reason)}`);
  const packet = [windows ? 1 : 0, files.length, ...files.map(f => [{ added: 0, modified: 1, deleted: 2, unknown: 3 }[f.kind], flag(f.safe), flag(f.snapErr), curTok(f.cur), snapTok(f.base), snapTok(f.cand)].join(' '))];
  emit(name, packet, rows.join(';'));
  return result.items;
}
const randFiles = () => many(8, () => ({ kind: one(['added', 'modified', 'modified', 'deleted', 'unknown']), safe: chance(0.9), snapErr: chance(0.1) ? one(['base', 'cand']) : '',
  cur: curOf(), base: optSnap(), cand: optSnap() }));
function aligned(f) { // current equal to the base or the candidate often
  const r = pick(4);
  if (r === 0 && f.base) f.cur = f.base.kind === 'link' ? { kind: 'link', target: f.base.bytes.toString() } : { kind: f.base.kind, bytes: f.base.bytes };
  if (r === 1 && f.cand) f.cur = f.cand.kind === 'link' ? { kind: 'link', target: f.cand.bytes.toString() } : { kind: f.cand.kind, bytes: f.cand.bytes };
  return f;
}

// ---- items: preview / plan ----
const ACTS = ['write', 'delete'], STATES = ['apply', 'same', 'conflict'];
function itemsCase(items) {
  const packet = [items.length, ...items.map(i => `${ACTS.indexOf(i.action)} ${STATES.indexOf(i.state)} ${flag(i.merged)}`)];
  const preview = api.previewOf(items.map(i => ({ path: i.path, action: i.action, state: i.state })), 'v');
  emit('preview', packet, `${preview.write},${preview.remove},${preview.same},${preview.conflicts}`);
  const merged = new Map(items.filter(i => i.merged).map(i => [i.path, { from: { kind: 'file', bytes: Buffer.from('f') }, to: { kind: 'file', bytes: Buffer.from('t') } }]));
  const plan = api.applyPlan(items.map(i => ({ path: i.path, action: i.action, state: i.state, reason: 'r', reasonI18n: wire('r') })), 'B', 'A', merged);
  const code = file => file.merged === true ? 0 : file.result === 'pending' ? 1 : file.skip === 'same' ? 2 : 3;
  emit('plan', packet, plan.files.map(code).join(','));
}
const randItems = () => many(10, (_, i) => ({ path: 'p' + i, action: one(ACTS), state: one(STATES), merged: chance(0.4) }));

// ---- undo bounds / undo rows / reconcile worlds ----
const RES = { pending: 0, written: 1, deleted: 2, skipped: 3, failed: 4 };
const WK = { file: 0, exec: 1 };
function opsPacket(ops) {
  return [ops.length, ...ops.map(op => [flag(op.beforeCheckpoint), flag(op.after), op.files.length,
    ...op.files.map(f => [str(f.path), RES[f.result], flag(f.merged), opt(f.writtenSha), f.writtenKind ? WK[f.writtenKind] : '-'].join(' '))].join(' '))];
}
const randOps = (maxOps = 5, maxFiles = 4, paths = 5) => many(maxOps, (_, i) => ({ attemptId: 'A' + i, beforeCheckpoint: chance(0.7) ? 'B' + i : undefined, after: chance(0.8) ? 'R' + i : undefined,
  files: many(maxFiles, () => {
    const result = one(['written', 'written', 'deleted', 'skipped', 'failed', 'pending']);
    const merged = chance(0.3);
    return { path: 'q' + pick(paths), result, merged, ...(merged && chance(0.7) ? { writtenSha: sha256(one(BYTES)) } : {}), ...(merged && chance(0.5) ? { writtenKind: one(['file', 'exec']) } : {}) };
  }) }));
async function boundsCase(ops, name = 'bounds') {
  const w = { currents: {}, vault: new Map() };
  api.setWorld(w);
  const sources = ops.map(op => ({ kind: 'apply', attemptId: op.attemptId, beforeCheckpoint: op.beforeCheckpoint, files: op.files }));
  const afterOf = id => ops.find(op => op.attemptId === id)?.after;
  const bounds = api.pathBounds(sources, 'BASE', afterOf);
  // every vault read answers "existed" so the undo plan shows the pick of each path
  const vault = { readFile: async () => ({ kind: 'file', bytes: Buffer.from('z') }) };
  const plan = await api.undoPlan(vault, sources, 'BASE', afterOf);
  const rows = [];
  let k = 0;
  for (const [path, bound] of bounds) {
    const lastOp = Number(bound.attemptId.slice(1));
    let fileIdx = -1;
    ops[lastOp].files.forEach((f, i) => { if (f.path === path && (f.result === 'written' || f.result === 'deleted')) fileIdx = i; });
    const act = plan.files[k].result === 'failed' ? 0 : plan.files[k].result === 'skipped' ? 1 : 2;
    rows.push(`${lastOp},${fileIdx},${bound.beforeId === 'BASE' ? '-' : Number(bound.beforeId.slice(1))},${act}`);
    k += 1;
  }
  emit(name, opsPacket(ops), rows.join(';'));
}
async function undoCase(rows, name = 'undo') {
  const ops = rows.map((r, i) => {
    const file = r.act === 0 ? { path: 'p', result: 'written', merged: true }
      : r.act === 1 ? { path: 'p', result: 'written', merged: false }
      : r.written ? { path: 'p', result: 'written', merged: r.merged, ...(r.merged ? { writtenSha: sha256('s') } : {}) } : { path: 'p', result: 'deleted', merged: r.mergedFlag };
    return { attemptId: 'A' + i, beforeCheckpoint: 'B' + i, after: r.act === 1 ? undefined : 'R' + i, files: [file] };
  });
  const out = [];
  for (const [i, r] of rows.entries()) {
    const w = { currents: {}, vault: new Map([[`B${i}|p`, r.before === 0 ? { kind: 'file', bytes: Buffer.from('b') } : r.before === 1 ? undefined : 'throw']]) };
    api.setWorld(w);
    const op = ops[i];
    const plan = await api.undoPlan(vaultOf(w), [op], 'BASE', id => op.after);
    const f = plan.files[0], step = plan.steps[0];
    const reason = f.reasonI18n?.key;
    const rcode = reason === 'wireWork.deleg.change.undoMergedUnknown' ? 0 : reason === 'wireWork.deleg.change.skipResultMissing' ? 1 : reason === 'wireWork.deleg.change.beforeReadFailed' ? 2 : '-';
    out.push(`${RES[f.result]},${f.action === 'write' ? 0 : 1},${rcode},${step?.fromSha !== undefined ? 2 : step?.fromId !== undefined ? 1 : 0},${flag(step && step.toId !== undefined)}`);
  }
  emit(name, [rows.length, ...rows.map(r => `${r.act} ${r.before} ${flag(r.written)} ${flag(r.merged)}`)], out.join(';'));
}
const randUndoRows = () => many(8, () => {
  const act = pick(3);
  const written = act === 2 ? chance(0.6) : true;
  const merged = act === 0 ? true : act === 1 ? false : written && chance(0.4);
  return { act, before: one([0, 0, 1, 2]), written, merged, mergedFlag: chance(0.5) };
});

// reconcile: one op, pending files, a vault and the current state per path
const RK = { notWritten: 0, unsafePath: 1, confirmed: 2, differs: 3, beforeMissing: 4, resultMissing: 5, applyMissing: 6, inspectFailed: 7 };
async function recCase(kind, wasWriting, windows, files, hasBefore, hasAfter, name = 'rec') {
  const w = { currents: {}, vault: new Map() };
  const pend = files.map((f, i) => ({ path: (f.safe ? 'p' : '!p') + i, action: f.action, result: 'pending', merged: f.merged,
    ...(f.writtenSha !== undefined ? { writtenSha: f.writtenSha } : {}), ...(f.writtenKind ? { writtenKind: f.writtenKind } : {}) }));
  const sources = [];
  const packet = [kind === 'apply' ? 0 : 1, flag(wasWriting), flag(windows), files.length];
  files.forEach((f, i) => {
    const path = pend[i].path;
    w.currents[path] = f.cur;
    // snapshots by id: R (candidate), B (before), per undo bound B<i> / R<i>
    for (const id of ['R', 'B', 'B' + i, 'R' + i]) w.vault.set(`${id}|${path}`, f.snaps[id] ?? undefined);
    for (const id of f.throws) w.vault.set(`${id}|${path}`, 'throw');
    if (kind === 'undo' && f.bound) {
      sources.push({ kind: 'apply', attemptId: 'U' + i, beforeCheckpoint: 'B' + i, files: [{ path, result: f.bound.result, merged: f.bound.merged, ...(f.bound.writtenSha !== undefined ? { writtenSha: f.bound.writtenSha } : {}), ...(f.bound.writtenKind ? { writtenKind: f.bound.writtenKind } : {}) }] });
    }
  });
  api.setWorld(w);
  api.setPlatform(windows ? 'win32' : 'linux');
  const afterOf = id => id === 'A' ? (hasAfter ? 'R' : undefined) : id.startsWith('U') ? 'R' + id.slice(1) : undefined;
  const op = { kind, attemptId: 'A', beforeCheckpoint: hasBefore ? 'B' : undefined, files: pend };
  await api.reconcileInterrupted({ vault: vaultOf(w), root: '/r', baseId: 'BASE', afterOf }, op, wasWriting, sources);
  // the host reads each snapshot the TS asks for (replicated here): a throw anywhere on the path = read_err
  const read = (id, path) => { const v = w.vault.get(`${id}|${path}`); return v; };
  files.forEach((f, i) => {
    const path = pend[i].path;
    let intended, original, before, readErr = false, merged = f.merged, wsha = f.writtenSha, wkind = f.writtenKind, boundPresent = false;
    const tryRead = (id) => { const v = read(id, path); if (v === 'throw') { readErr = true; return undefined; } return v; };
    if (kind === 'apply') {
      if (f.merged) before = hasBefore ? tryRead('B') : undefined;
      else {
        intended = f.action === 'write' && hasAfter ? tryRead('R') : undefined;
        original = hasBefore ? tryRead('B') : undefined;
      }
    } else if (f.bound) {
      boundPresent = true;
      merged = f.bound.result === 'written' && f.bound.merged;
      wsha = merged ? f.bound.writtenSha : undefined; wkind = merged ? f.bound.writtenKind : undefined;
      intended = f.action === 'write' ? tryRead('B' + i) : undefined;
      if (!merged) original = f.bound.result === 'written' ? tryRead('R' + i) : undefined;
    }
    packet.push([flag(f.safe), ACTS.indexOf(f.action), flag(merged), flag(hasBefore), flag(hasAfter), flag(boundPresent), opt(wsha), wkind ? WK[wkind] : '-',
      flag(readErr), curTok(f.cur), snapTok(intended), snapTok(original), snapTok(before)].join(' '));
  });
  emit(name, packet, pend.map(p => `${RES[p.result]}:${p.reasonI18n ? RK[(p.reasonI18n.args?.inner ?? p.reasonI18n.key).split('.').pop()] : '-'}`).join(';'));
}
const REC_KEYS = {};
const randRec = () => {
  const kind = one(['apply', 'undo']);
  const merged = chance(0.3);
  const files = many(6, () => {
    const cur = curOf();
    const wb = one(BYTES), bb = one(BYTES);
    const f = { safe: chance(0.9), action: one(ACTS), merged, cur, snaps: {}, throws: chance(0.1) ? [one(['R', 'B'])] : [], wb, bb, writtenSha: merged && chance(0.7) ? sha256(wb) : undefined,
      writtenKind: merged && chance(0.5) ? one(['file', 'exec']) : undefined,
      bound: chance(0.8) ? { result: one(['written', 'deleted']), merged: chance(0.4), writtenSha: chance(0.7) ? sha256(bb) : undefined, writtenKind: chance(0.5) ? one(['file', 'exec']) : undefined } : undefined };
    for (const id of ['R', 'B']) f.snaps[id] = optSnap();
    return f;
  });
  // align the current state with a snapshot or the written digest often
  files.forEach((f, i) => {
    f.snaps['B' + i] = optSnap(); f.snaps['R' + i] = optSnap();
    const pool = [f.snaps.R, f.snaps.B, f.snaps['B' + i], f.snaps['R' + i]].filter(Boolean);
    if (chance(0.4) && pool.length) { const s = one(pool); f.cur = s.kind === 'link' ? { kind: 'link', target: s.bytes.toString() } : { kind: s.kind, bytes: s.bytes }; }
    else if (chance(0.5)) {
      const bytes = kind === 'apply' ? (f.writtenSha ? f.wb : undefined) : (f.bound?.writtenSha ? f.bb : undefined);
      if (bytes !== undefined) f.cur = { kind: chance(0.5) ? 'file' : 'exec', bytes: Buffer.from(bytes) };
    }
  });
  return { kind, wasWriting: chance(0.8), windows: chance(0.4), files, hasBefore: chance(0.85), hasAfter: chance(0.85) };
};

// ---- totals ----
function totalsCase(files, name = 'totals', kd = '', spec) {
  const out = api.lineTotals(files.map(f => ({ ...(f.hasAdded ? { added: f.added } : {}), ...(f.hasRemoved ? { removed: f.removed } : {}) })));
  const packet = [files.length, ...files.map(f => `${BigInt(f.added)} ${BigInt(f.removed)} ${flag(f.hasAdded)} ${flag(f.hasRemoved)}`)];
  emit(name, packet, spec ?? `${out.added},${out.removed}`, kd);
}
const randTotals = () => many(10, () => ({ added: pick(2000) - 100, removed: pick(2000) - 100, hasAdded: chance(0.8), hasRemoved: chance(0.8) }));

// ---- build ----
async function build() {
  // hand-picked
  await judgeCase([], false);
  await judgeCase([{ kind: 'unknown', safe: true, snapErr: '', cur: { kind: 'none' }, base: undefined, cand: undefined }], false);
  const k = (kind, cur, base, cand, safe = true, snapErr = '') => ({ kind, safe, snapErr, cur, base, cand });
  const F = (b = 'a') => ({ kind: 'file', bytes: Buffer.from(b) });
  const E = (b = 'a') => ({ kind: 'exec', bytes: Buffer.from(b) });
  const L = (b = 'a') => ({ kind: 'link', bytes: Buffer.from(b) });
  for (const windows of [false, true]) {
    await judgeCase([
      k('added', { kind: 'none' }, undefined, F()), k('added', { kind: 'file', bytes: Buffer.from('a') }, undefined, F()),
      k('modified', { kind: 'exec', bytes: Buffer.from('a') }, F(), F('b')), k('modified', { kind: 'file', bytes: Buffer.from('a') }, E(), F('b')),
      k('modified', { kind: 'link', target: 'a' }, L(), L('b')), k('modified', { kind: 'link', target: 'b' }, F(), F('b')),
      k('deleted', { kind: 'none' }, F(), undefined), k('deleted', { kind: 'file', bytes: Buffer.from('a') }, F(), undefined),
      k('modified', { kind: 'other', reason: 'X', reasonI18n: wire('x') }, F(), F('b')), k('modified', { kind: 'file', bytes: Buffer.from('c') }, F(), F('b')),
      k('modified', { kind: 'file', bytes: Buffer.from('a') }, F(), F('b'), false), k('modified', { kind: 'file', bytes: Buffer.from('a') }, F(), F('b'), true, 'base'),
      k('modified', { kind: 'file', bytes: Buffer.from('a') }, F(), F('b'), true, 'cand'),
    ], windows, 'judge');
  }
  for (const sha of [undefined, sha256('x')]) await recCase('undo', true, false, [{ safe: true, action: 'write', merged: false, cur: { kind: 'none' }, snaps: { B0: F('x') }, throws: [],
    bound: { result: 'written', merged: true, writtenSha: sha, writtenKind: undefined } }], true, true);
  itemsCase([]);
  for (let i = 0; i < 3; i += 1) for (const action of ACTS) for (const state of STATES) itemsCase([{ path: 'p', action, state, merged: i === 1 }, { path: 'q', action: 'write', state: 'conflict', merged: i === 2 }]);
  await boundsCase([]);
  await boundsCase([{ attemptId: 'A0', beforeCheckpoint: undefined, after: 'R0', files: [{ path: 'q0', result: 'written', merged: false }, { path: 'q0', result: 'deleted', merged: false }] },
    { attemptId: 'A1', beforeCheckpoint: 'B1', after: undefined, files: [{ path: 'q0', result: 'written', merged: true, writtenSha: sha256('a'), writtenKind: 'exec' }, { path: 'q1', result: 'skipped', merged: false }] }]);
  await undoCase([]);
  totalsCase([]);
  totalsCase([{ added: 2 ** 62, removed: 5, hasAdded: true, hasRemoved: true }, { added: 2 ** 62, removed: 5, hasAdded: true, hasRemoved: true }, { added: 2 ** 62, removed: 5, hasAdded: true, hasRemoved: true }],
    'totals', 'KD-1', `${BigInt.asIntN(64, 3n * (2n ** 62n))},15`);
  // random
  for (let i = 0; i < count; i += 1) {
    await judgeCase(randFiles().map(aligned), chance(0.3));
    itemsCase(randItems());
    await boundsCase(randOps());
    await undoCase(randUndoRows());
    totalsCase(randTotals());
    const r = randRec();
    await recCase(r.kind, r.wasWriting, r.windows, r.files, r.hasBefore, r.hasAfter);
  }
}

async function buildPerf() {
  const big = n => Array.from({ length: n }, () => aligned({ kind: one(['added', 'modified', 'modified', 'deleted']), safe: chance(0.97), snapErr: chance(0.02) ? 'base' : '', cur: curOf(), base: optSnap(), cand: optSnap() }));
  await judgeCase(big(500), false, 'judge_M');
  await judgeCase(big(5000), false, 'judge_L');
  itemsCase(Array.from({ length: 500 }, (_, i) => ({ path: 'p' + i, action: one(ACTS), state: one(STATES), merged: chance(0.4) })));
  cases.splice(cases.length - 2, 2, ...cases.slice(-2).map(c => ({ ...c, name: c.name + '_M' })));
  const ops = (n, m, paths) => Array.from({ length: n }, (_, i) => ({ attemptId: 'A' + i, beforeCheckpoint: 'B' + i, after: 'R' + i,
    files: Array.from({ length: m }, (_, j) => ({ path: 'q' + (chance(0.3) ? pick(paths) : i * m + j), result: one(['written', 'written', 'deleted']), merged: chance(0.2), ...(chance(0.2) ? { writtenSha: sha256('a') } : {}) })) }));
  await boundsCase(ops(20, 100, 50), 'bounds_M');
  await boundsCase(ops(100, 200, 400), 'bounds_L');
  const r = randRec();
  const files = Array.from({ length: 500 }, () => { let one1; do one1 = randRec().files[0]; while (!one1); return one1; });
  await recCase('apply', true, false, files, true, true, 'rec_M');
  totalsCase(Array.from({ length: 5000 }, () => ({ added: pick(500), removed: pick(500), hasAdded: chance(0.9), hasRemoved: chance(0.9) })), 'totals_M');
}
if (mode === 'cases') await build(); else await buildPerf();
process.stdout.write(JSON.stringify(cases));
