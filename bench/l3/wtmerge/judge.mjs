// LMAP-UX judge: Lair src/backend/worktrees.ts at 8abc683d7 (merge entry gates, merge result, merged list cut, step planned cut, recovery text cut,
// oid slice, reconcile stage table, settleMerging, recheck), exact line cuts run as Lair with fake host results (the host facts are the scenario).
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The spec lane is the same Lair cuts with the one change named.
// Known differences:
//   KD4 only ASCII white space is trimmed (JS trim also strips Unicode spaces and U+FEFF).
//   KD8 `slice` / `.slice(0, n)` by UTF-16 units: an astral character that would straddle the cut is dropped in the port (Lair keeps a lone surrogate).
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
const WT = 'src/backend/worktrees.ts', PIN = '8abc683d7';
const read = path => source
  ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const lines = read(WT).split('\n');
const cut = (a, b = a) => lines.slice(a - 1, b).join('\n');
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`line ${n} is not ${text}`); };
const endOf = start => { let i = start; while (lines[i - 1] !== '  }') i++; return i; };
expect(535, 'async reconcile'); expect(643, 'const message = input.message.trim()'); expect(644, "message.includes('\\0')"); expect(645, 'const blocked');
expect(646, 'isDirectory(record.dir)'); expect(647, "revParse(record.dir, 'HEAD')"); expect(648, 'input.expectHead'); expect(649, 'unresolved(record.dir)');
expect(650, 'statusLines(record.dir)'); expect(651, "refs/heads/${record.baseRef}"); expect(684, 'planned.length <= 500'); expect(708, 'const latest');
expect(709, 'if (failure) {'); expect(731, '.slice(-100)'); expect(732, 'resultOid.slice(0, 7)'); expect(735, "outcome: 'merged'"); expect(739, 'private async recoveryNeeded');
expect(742, '.slice(0, 1900)'); expect(741, 'const hint = '); expect(747, 'private async settleMerging'); expect(768, 'async recheck');
const RECONCILE = [535, endOf(535)], SETTLE = [747, endOf(747)], RECHECK = [768, endOf(768)];
const CUTS = [[643, 651], [684, 684], [708, 735], [739, 744], RECONCILE, SETTLE, RECHECK];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [WT, cut(a, b)])));
  process.exit(0);
}
if (!cut(783, 790).includes('.slice(-100)') || !cut(757, 761).includes('.slice(-100)')) throw new Error('merged list cut moved');

// ---- host stubs ----
class WireError extends Error { constructor(key) { super('wire'); this.key = key; } }
const wire = key => key;
const wireReason = () => ({reason: 'r', reasonEn: 'r'});
const withoutError = record => { const { error: _e, errorI18n: _i, ...rest } = record; return rest; };
const withError = (record, stage, error, errorI18n) => ({ ...record, stage, error, errorI18n });

// ---- lanes: the Lair cuts as written; the spec lane differs only in String.prototype.trim (KD4) and slice (KD8) ----
const asciiTrim = function () { return this.replace(/^[ \t\n\v\f\r]+/, '').replace(/[ \t\n\v\f\r]+$/, ''); };
const nativeTrim = String.prototype.trim;
const nativeSlice = String.prototype.slice;
const unitsOf = ch => (ch.codePointAt(0) > 0xffff ? 2 : 1);
const dropSlice = function (a, b) {
  const text = String(this);
  if (a === 0 && b !== undefined && b >= 0) {
    let out = '', used = 0;
    for (const ch of text) { if (used + unitsOf(ch) > b) break; out += ch; used += unitsOf(ch); }
    return out;
  }
  return nativeSlice.call(text, a, b);
};
const withSpec = async (spec, f) => {
  if (!spec) return await f();
  String.prototype.trim = asciiTrim; String.prototype.slice = dropSlice;
  try { return await f(); } finally { String.prototype.trim = nativeTrim; String.prototype.slice = nativeSlice; }
};
const strip = code => stripTypeScriptTypes(code);
const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;
const compile = (params, body) => {
  if (process.env.DBG) console.error(body);
  const code = strip(`async function f() {\n${body}\n}`);
  return new AsyncFunction(...params, code.slice(code.indexOf('{') + 1, code.lastIndexOf('}')));
};

// gate (643-651): throw -> message needed; blocked(text, i18n) -> outcome by wire key; else go
const gateFn = compile(['WireError', 'wire', 'isDirectory', 'revParse', 'unresolved', 'statusLines', 'isAncestor', 'input', 'record', 'facts'], `
  ${cut(643, 644).replace('throw new WireError(', 'return { outcome: "message" }; (')}
  const blockedOf = (text, i18n) => ({ outcome: i18n });
  ${cut(645).replace(/const blocked = .*/, 'const blocked = (text, i18n) => ({ outcome: i18n });')}
  ${cut(646).replace(/throw new WireError\(.*\);?$/, 'return { outcome: "dirmissing" };')}
  ${cut(647, 651)}
  return { outcome: 'go', message };
`);
const gateRun = async (spec, c) => {
  const facts = c;
  const answer = await (async () => {
    String.prototype.trim = spec ? asciiTrim : nativeTrim;
    try {
      return await gateFn(WireError, wire, async () => true, async () => (c.headSame ? 'H' : 'G'), async () => c.unresolved,
        async () => new Array(c.dirty), async () => c.ancestor, {expectHead: 'H', message: c.message}, {dir: 'd', baseRef: 'main'}, facts);
    } finally { String.prototype.trim = nativeTrim; }
  })();
  if (answer.outcome === 'go') return 'go ' + T(answer.message);
  return {'wireWork.worktree.mergeBlockedChanged': 'changed', 'wireWork.worktree.mergeBlockedUnresolved': 'unresolved', 'wireWork.worktree.mergeBlockedNothing': 'nochange',
    message: 'message'}[answer.outcome] ?? answer.outcome;
};

// finish (708-735)
const finishBody = cut(708, 735);
const finishFn = compile(['wire', 'wireReason', 'withError', 'revParse', 'undoSource', 'input', 'record', 'id', 'root', 'planned', 'check', 'dirty', 'lead', 'failure', 'blocked', 'worktreeHead', 'leadArgs', 'ctx'],
  `const self = ctx; ${finishBody.replace(/\bthis\./g, 'self.')}\n`);
const finishRun = async (spec, c) => {
  const ctx = {records: new Map(), settle() {}, async recoveryNeeded() { return {outcome: 'recovery-needed'}; }};
  const record = {id: 'w', baseRef: 'main', stage: 'merging', merge: {}};
  const failure = c.failed ? {reason: 'r', shown: {reason: 'r', reasonEn: 'r'}, conflicts: new Array(c.conflicts)} : undefined;
  const blocked = (text, i18n) => ({outcome: 'blocked', message: text});
  const r = await withSpec(spec, () => finishFn(wire, wireReason, withError, async () => c.oid, async () => ({ok: c.undone, why: 'w', whyI18n: () => 'k'}), {method: c.squash ? 'squash' : 'merge'}, record, 'w',
    '/src', [], {sourceHead: c.head}, c.dirty, 'lead ', failure, blocked, 'wh', {lead: '', leadEn: ''}, ctx));
  switch (r.outcome) {
    case 'recovery-needed': return 'recovery';
    case 'conflict': return `conflict ${r.conflicts.length}`;
    case 'failed': return 'failed';
    case 'blocked': return 'nochange';
    case 'merged': return 'merged';
    default: throw new Error('unexpected finish ' + r.outcome);
  }
};

// oid slice (732), merged list (731), planned (684), recovery text (739-744)
const oidFn = new Function('resultOid', 'record', `${cut(732)}\n return mergedArgs.oid;`);
const mergedFn = new Function('rest', 'worktreeHead', 'resultOid', 'input', 'now', 'let got; const self = { settle(v) { got = v; } };\n' +
  cut(731).replace(/\bthis\./g, 'self.') + '\n return got.merged;');
const plannedFn = new Function('planned', 'input', 'message', `const step = {${cut(684)}\n return step.planned;`);
const recoverFn = compile(['record', 'why', 'whyI18n', 'statusSummary', 'withError', 'ctx', 'HINT'], `
  const self = ctx; ${cut(740, 743).replace(/\bthis\./g, 'self.').replace(/const hint = '[^']*';/, 'const hint = HINT;')}`);
const oidRun = async (spec, c) => withSpec(spec, () => T(oidFn(c.oid, {baseRef: 'main'})));
const mergedRun = async (spec, c) => withSpec(spec, () => mergedFn({merged: c.prev.map(r => ({sourceOid: r.source, resultOid: r.result, method: r.squash ? 'squash' : 'merge', at: r.at}))},
  c.add.source, c.add.result, {method: c.add.squash ? 'squash' : 'merge'}, c.add.at).map(r => ['m', T(r.sourceOid), T(r.resultOid), B(r.method === 'squash'), T(r.at)].join(' ')).join('\n'));
const plannedRun = (spec, c) => { const p = plannedFn(c.paths, {method: 'squash'}, 'm'); return p === undefined ? 'none' : 'some ' + p.map(T).join(' '); };
const recoverRun = async (spec, c) => {
  let got;
  const ctx = {settle(v) { got = v; }};
  await withSpec(spec, () => recoverFn({sourceRoot: 'r'}, c.why, 'i', async () => [], (record, stage, error) => ({error}), ctx, c.hint));
  return T(got.error);
};

// reconcile (535-): the whole method on a one-record table
const reconcileSrc = strip(`class Rc {\n${cut(...RECONCILE).replace('async reconcile(', 'async run(')}\n}`.replace(/linked: \(.*?\) => boolean \| undefined\)/, 'linked)')) + '\nreturn Rc;';
const makeRc = new Function('stat', 'registered', 'withError', 'withoutError', 'wire', 'wireReason', reconcileSrc.replace(/^/, ''));
const reconcileRun = async (spec, c) => {
  const KIND = ['worktree', 'copy'], STAGE = ['creating', 'ready', 'preparing', 'merging', 'removed', 'broken', 'setup-failed', 'recovery-needed'];
  const record = {id: 'w', kind: KIND[c.kind], stage: STAGE[c.stage], dir: '/d', port: 7, sessionIds: ['s1'], setup: undefined};
  const stat = async () => { if (!c.dir) throw new Error('none'); return {isDirectory: () => true}; };
  const registered = async () => { if (c.reg === undefined) throw new Error('git'); return c.reg; };
  const Rc = makeRc(stat, registered, (r, stage, error, i18n) => ({...r, stage, why: i18n}), withoutError, wire, wireReason);
  const rc = new Rc();
  let next;
  rc.records = new Map([['w', record]]);
  rc.portClaims = {has: () => c.overlap};
  rc.update = v => { next = v; };
  rc.settleMerging = async () => ({stage: '__settle'});
  await rc.run(() => (c.link ? false : true));
  if (!next) return 'keep';
  if (next.stage === '__settle') return 'settle';
  if (next.stage === 'setup-failed') return 'setup-failed';
  if (next.stage === 'broken') return 'broken ' + next.why.replace('wireWork.worktree.err.', '').replace(/[A-Z]/g, ch => '-' + ch.toLowerCase());
  if (next.stage === 'ready') return record.stage === 'removed' ? `revive ${next.port === undefined ? 1 : 0}` : 'ready';
  throw new Error('unexpected reconcile ' + next.stage);
};

// settleMerging / recheck
const settleSrc = strip(`class Sm {\n${cut(...SETTLE)}\n}`) + '\nreturn Sm;';
const makeSm = new Function('withError', 'withoutError', 'statusSummary', 'mergeInProgress', 'trackedDirty', 'revParse', 'squashLanded', 'wire', 'wireReason', settleSrc);
const settleRun = async (spec, c) => {
  const fail = async () => { throw new Error('git'); };
  const Sm = makeSm(withError, withoutError, async () => [],
    async () => { if (c.leftover === undefined) throw new Error('git'); return c.leftover; }, async () => false,
    async () => { if (c.same === undefined) throw new Error('git'); return c.same ? 'S' : (c.hasHead ? 'X' : undefined); },
    async () => { if (c.landed === undefined) throw new Error('git'); return c.landed; }, wire, wireReason);
  const r = await new Sm().settleMerging({id: 'w', sourceRoot: '/s', stage: 'merging', merge: c.hasStep ? {sourceHead: 'S', worktreeHead: 'W', method: 'merge'} : undefined});
  void fail;
  if (r.stage === 'ready') return r.merged ? 'landed' : 'ready';
  return {'wireWork.worktree.err.mergeInterrupted': 'nostep', 'wireWork.worktree.err.mergeLeftover': 'leftover', 'wireWork.worktree.err.mergeHeadMoved': 'moved',
    'wireWork.worktree.err.mergeCheckFailed': 'checkfailed'}[r.errorI18n] ?? 'other ' + r.errorI18n;
};
const recheckSrc = strip(`class Rk {\n${cut(...RECHECK)}\n}`) + '\nreturn Rk;';
const makeRk = new Function('WireError', 'withoutError', 'statusSummary', 'mergeInProgress', 'trackedDirty', 'revParse', 'isAncestor', 'squashLanded', 'wire', recheckSrc);
const recheckRun = async (spec, c) => {
  const Rk = makeRk(WireError, withoutError, async () => [], async () => c.leftover, async () => false, async () => (c.same ? 'S' : (c.hasHead ? 'X' : undefined)),
    async () => c.ancestor, async () => c.squash, wire);
  const rk = new Rk();
  rk.records = new Map([['w', {id: 'w', sourceRoot: '/s', stage: 'recovery-needed', merge: c.hasStep ? {sourceHead: 'S', worktreeHead: 'W', method: 'merge'} : undefined}]]);
  rk.settle = () => {};
  const r = await rk.recheck('w');
  return {'wireWork.worktree.recheckNoRecord': 'norecord', 'wireWork.worktree.recheckLeftover': 'leftover', 'wireWork.worktree.recheckBefore': 'before',
    'wireWork.worktree.recheckLanded': 'landed', 'wireWork.worktree.recheckSquashLanded': 'squashlanded', 'wireWork.worktree.recheckMoved': 'moved'}[r.messageI18n?.key ?? r.messageI18n] ?? 'other ' + JSON.stringify(r.messageI18n);
};

// ---- packet tokens ----
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
function T(s) { return hex(s); }
function B(v) { return v ? '1' : '0'; }
const O = v => (v === undefined ? '-' : B(v));

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = list => list[Math.floor(rnd() * list.length)];
const chance = p => rnd() < p;
const int = n => Math.floor(rnd() * n);
const many = (n, f) => Array.from({length: n}, f);
const hexString = n => many(n, () => '0123456789abcdef'[int(16)]).join('');
const UNICODE_SPACE = [' ', ' ', '　', '﻿', ' ', ' ', ' '];
const WORDS = ['merge', 'fix', 'ü', '한글', '😀', 'a b', 'x\ny', 'feat/z', '"q"', 'é'];
const HEXN = [0, 1, 7, 8, 39, 40, 64, 100];
const unitsLen = s => { let n = 0; for (const ch of s) n += ch.codePointAt(0) > 0xffff ? 2 : 1; return n; };

const hasEdgeUnicode = s => /^[\s﻿]/.test(s) !== /^[ \t\n\v\f\r]/.test(s) || /[\s﻿]$/.test(s) !== /[ \t\n\v\f\r]$/.test(s)
  || s.trim() !== s.replace(/^[ \t\n\v\f\r]+/, '').replace(/[ \t\n\v\f\r]+$/, '');

async function make(kind, c, text) {
  const spec = await {gate: gateRun, finish: finishRun, oid7: oidRun, merged: mergedRun, planned: plannedRun, recover: recoverRun, reconcile: reconcileRun, settle: settleRun, recheck: recheckRun}[kind](true, c);
  const lair = await {gate: gateRun, finish: finishRun, oid7: oidRun, merged: mergedRun, planned: plannedRun, recover: recoverRun, reconcile: reconcileRun, settle: settleRun, recheck: recheckRun}[kind](false, c);
  let tag = '-';
  if (spec !== lair) {
    if (kind === 'oid7') tag = 'KD8';
    else if (kind === 'recover') tag = (c.why.trim() !== c.why.replace(/^[ \t\n\v\f\r]+/, '').replace(/[ \t\n\v\f\r]+$/, '')) ? 'KD4' : 'KD8';
    else if (kind === 'gate') tag = 'KD4';
    else throw new Error(`unexplained difference ${kind}: ${spec} / ${lair}`);
  }
  return {spec, lair, tag, packet: `${kind} ${text}`};
}

const messageText = () => {
  const parts = [];
  for (let i = int(4); i > 0; i--) parts.push(pick(WORDS));
  let m = parts.join(pick([' ', '  ', '\n']));
  if (chance(0.25)) m = pick([' ', '\t', '\n', '\r\n', '\v', '\f']) + m;
  if (chance(0.25)) m += pick([' ', '\t', '\n', '\r', '\v', '\f']);
  if (chance(0.12)) m = pick(UNICODE_SPACE) + m;
  if (chance(0.12)) m += pick(UNICODE_SPACE);
  if (chance(0.05)) m = pick(UNICODE_SPACE);
  if (chance(0.05)) m = m + '\0' + pick(WORDS);
  if (chance(0.08)) m = '';
  if (chance(0.08)) {
    const unit = pick(['a', '한', '😀']);
    const target = pick([3999, 4000, 4001, 3998]);
    let s = '';
    while (unitsLen(s) + unitsLen(unit) <= target) s += unit;
    while (unitsLen(s) < target) s += 'b';
    m = pick(['', ' ']) + s + (chance(0.3) ? pick(['😀', 'x', ' ']) : '');
  }
  return m;
};
async function gateCase() {
  const c = {message: messageText(), headSame: chance(0.8), unresolved: chance(0.3), dirty: pick([0, 0, 1, 3, 200]), ancestor: chance(0.5)};
  return make('gate', c, `${T(c.message)} ${B(c.headSame)} ${B(c.unresolved)} ${c.dirty} ${B(c.ancestor)}`);
}
async function finishCase() {
  const head = hexString(40);
  const oid = pick([head, hexString(40), undefined, head, hexString(7)]);
  const c = {failed: chance(0.5), conflicts: pick([0, 0, 1, 2, 17]), undone: chance(0.6), oid, head, dirty: chance(0.5), squash: chance(0.5)};
  return make('finish', c, `${B(c.failed)} ${c.conflicts} ${B(c.undone)} ${oid === undefined ? '-' : T(oid)} ${T(head)}`);
}
const oidText = () => {
  const n = pick(HEXN);
  let s = hexString(n);
  if (chance(0.3)) s = pick(['😀', 'é', '한', 'a']).repeat(int(10));
  if (chance(0.3)) s = hexString(pick([5, 6, 7])) + pick(['😀', 'x', 'é']) + hexString(int(5));
  if (chance(0.1)) s = hexString(6) + '😀';
  if (chance(0.1)) s = hexString(5) + '😀😀';
  return s;
};
async function oidCase() {
  const c = {oid: oidText()};
  return make('oid7', c, T(c.oid));
}
const mrow = () => ({source: hexString(40), result: hexString(40), squash: chance(0.5), at: pick(['2026-12-09T00:00:00.000Z', 'x', ''])});
const mrowText = r => `${T(r.source)} ${T(r.result)} ${B(r.squash)} ${T(r.at)}`;
async function mergedCase() {
  const n = pick([0, 1, 5, 98, 99, 100, 101, 150]);
  const c = {prev: many(n, mrow), add: mrow()};
  return make('merged', c, `${n} ${c.prev.map(mrowText).join(' ')}${n ? ' ' : ''}${mrowText(c.add)}`);
}
async function plannedCase() {
  const n = pick([0, 1, 5, 499, 500, 501, 502, 700]);
  const c = {paths: many(n, (_, i) => `p${i}/${pick(['a', 'é', 'x y'])}`)};
  return make('planned', c, `${n}${n ? ' ' : ''}${c.paths.map(T).join(' ')}`);
}
async function recoverCase() {
  let why = chance(0.5) ? messageText() : pick(WORDS).repeat(int(3));
  let hint = '원본 저장소에서 합치기를 마무리하거나 되돌려 줘(git merge --abort 등).';
  if (chance(0.3)) hint = pick(WORDS).repeat(int(4));
  if (chance(0.25)) {
    const unit = pick(['a', '한', '😀']);
    const target = pick([1850, 1880, 1890, 1895, 1899, 1900, 1901]);
    let s = '';
    while (unitsLen(s) + unitsLen(unit) <= target) s += unit;
    why = pick(['', ' ', '\n']) + s;
    hint = pick(['', 'x', '😀', 'xyz']);
  }
  if (chance(0.12)) { why = 'a'.repeat(pick([1896, 1897, 1898, 1899])) + '😀z'; hint = pick(['', 'q', '😀']); }
  if (why.includes('\0')) why = why.replace(/\0/g, '');
  const c = {why, hint};
  return make('recover', c, `${T(why)} ${T(hint)}`);
}
async function reconcileCase() {
  const c = {kind: int(2), stage: int(8), dir: chance(0.7), reg: pick([true, false, undefined]), link: chance(0.3), overlap: chance(0.4)};
  return make('reconcile', c, `${c.kind} ${c.stage} ${B(c.dir)} ${O(c.reg)} ${B(c.link)} ${B(c.overlap)}`);
}
async function settleCase() {
  const c = {hasStep: chance(0.85), leftover: pick([true, false, false, undefined]), same: pick([true, false, false, undefined]), hasHead: chance(0.7), landed: pick([true, false, undefined])};
  return make('settle', c, `${B(c.hasStep)} ${O(c.leftover)} ${O(c.same)} ${B(c.hasHead)} ${O(c.landed)}`);
}
async function recheckCase() {
  const c = {hasStep: chance(0.85), leftover: chance(0.3), same: chance(0.3), hasHead: chance(0.7), ancestor: chance(0.4), squash: chance(0.4)};
  return make('recheck', c, `${B(c.hasStep)} ${B(c.leftover)} ${B(c.same)} ${B(c.hasHead)} ${B(c.ancestor)} ${B(c.squash)}`);
}

const rows = [];
const total = Number(values.random);
// exhaustive tables first (every reconcile / settle / recheck combination), then random cases
const exhaustive = [];
for (let kind = 0; kind < 2; kind++) for (let stage = 0; stage < 8; stage++) for (const dir of [true, false]) for (const reg of [true, false, undefined]) for (const link of [true, false]) for (const overlap of [true, false]) {
  const c = {kind, stage, dir, reg, link, overlap};
  exhaustive.push(() => make('reconcile', c, `${kind} ${stage} ${B(dir)} ${O(reg)} ${B(link)} ${B(overlap)}`));
}
for (const hasStep of [true, false]) for (const leftover of [true, false, undefined]) for (const same of [true, false, undefined]) for (const hasHead of [true, false]) for (const landed of [true, false, undefined]) {
  const c = {hasStep, leftover, same, hasHead, landed};
  exhaustive.push(() => make('settle', c, `${B(hasStep)} ${O(leftover)} ${O(same)} ${B(hasHead)} ${O(landed)}`));
}
for (const hasStep of [true, false]) for (const leftover of [true, false]) for (const same of [true, false]) for (const hasHead of [true, false]) for (const ancestor of [true, false]) for (const squash of [true, false]) {
  const c = {hasStep, leftover, same, hasHead, ancestor, squash};
  exhaustive.push(() => make('recheck', c, `${B(hasStep)} ${B(leftover)} ${B(same)} ${B(hasHead)} ${B(ancestor)} ${B(squash)}`));
}
for (const make1 of exhaustive) {
  const c = await make1();
  rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
}
const kinds = [[0.28, gateCase], [0.38, finishCase], [0.50, oidCase], [0.60, mergedCase], [0.68, plannedCase], [0.88, recoverCase], [0.92, reconcileCase], [0.96, settleCase], [1.01, recheckCase]];
for (let i = 0; i < total; i++) {
  const r = rnd();
  const c = await kinds.find(([p]) => r < p)[1]();
  rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
}
void hasEdgeUnicode;
process.stdout.write(rows.join('\n') + '\n');
