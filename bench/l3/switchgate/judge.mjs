import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

// Judge for bench/l3/switchgate. The oracle is the real createWindowSwitch of Lair 54e1878a src/desktop/targets/window-switch.ts
// (whole-file SHA-256 asserted, key lines asserted). Only its two value imports (electron BrowserWindow, i18n t) are replaced by a
// fake window class and an identity `t`; every case drives switchTargetOutcome / openTargetWindowReported with fake deps and reads
// the observable effects (throw / outcome, notices, discard / setEnabled / announce calls, the timer delay).
const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const f = 'src/desktop/targets/window-switch.ts';
const text = readFileSync(join(source, f), 'utf8');
assert.equal(createHash('sha256').update(text).digest('hex'), '2909fa2e0ffdb47a0a4d77a3248d384d53ff3d71c518b6d01aac9293f517bfdb', f);
const lines = text.split('\n');
const at = (n, re) => assert.match(lines[n - 1], re, `line ${n}`);
at(1, /^import \{ BrowserWindow, type WebContents \} from 'electron';/);
at(2, /^import \{ t \} from '..\/..\/shared\/i18n\/desktop';/);
at(62, /typeof targetId === 'string' && \(targetId === 'local' \|\| deps\.connections\.host\(targetId\) !== null\)/);
at(107, /!job\.cancelled && !window\.isDestroyed\(\) && !deps\.ending\(\) && deps\.registry\.byWindow\(window\)\?\.ctx\.pageId === current\.pageId/);
at(116, /if \(!alive\(\)\) return 'superseded';/);
at(125, /if \(!alive\(\)\) \{ discard\(\); return 'superseded'; \}/);
at(127, /painted === 'cancelled' \|\| !alive\(\)/);
at(143, /if \(!ready \|\| !alive\(\)\) \{/);
at(146, /if \(!ready && alive\(\)\) notify/);
at(147, /return ready \? 'superseded' : 'cancelled';/);
at(153, /if \(!alive\(\)\) \{ discard\(\); unlock\(\); return 'superseded'; \}/);
at(166, /if \(!known\(targetId\)\) throw/);
at(171, /front\.ctx\.pageId !== from\.pageId\) return 'ignored'/);
at(174, /if \(older\?\.preparing\) return 'ignored';/);
at(178, /if \(older\) notify\(front\.ctx, targetId, 'failed'/);
at(186, /if \(!job\.cancelled\) throw error;/);
at(226, /if \(isMainFrame !== false\) finish\('load-failed'\)/);
at(228, /Math\.max\(0, Math\.min\(waitMs, deps\.loadLimitMs\)\)/);
at(253, /waitMs === undefined \|\| waitMs <= 0/);
const runnable = ['const BrowserWindow = {[Symbol.hasInstance]: x => x instanceof globalThis.__BW};', 'const t = key => key;', ...lines.slice(2)].join('\n');
const {createWindowSwitch} = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(runnable)).toString('base64'));

// ---- fakes
class Emitter {
  constructor() { this.l = {}; }
  on(ev, fn) { (this.l[ev] ??= []).push({fn, orig: fn}); return this; }
  once(ev, fn) { const w = (...a) => { this.removeListener(ev, fn); fn(...a); }; (this.l[ev] ??= []).push({fn: w, orig: fn}); return this; }
  removeListener(ev, fn) { this.l[ev] = (this.l[ev] ?? []).filter(e => e.orig !== fn); return this; }
  emit(ev, ...a) { for (const e of [...(this.l[ev] ?? [])]) e.fn(...a); }
}
class FakeWindow extends Emitter {
  constructor(w) { super(); this.w = w; }
  isDestroyed() { return this.w.destroyed; }
  setEnabled(v) { assert.equal(v, true); this.w.enables++; }
}
globalThis.__BW = FakeWindow;
class FakeContents extends Emitter { isDestroyed() { return false; } }

const tick = () => new Promise(r => setImmediate(r));
function world() { return {destroyed: false, enables: 0, discards: 0, activates: 0, announces: 0, notices: [], alive: true}; }
function makeDeps(w, over) {
  const win = new FakeWindow(w);
  const contents = new FakeContents();
  const hosts = new Set(over.hosts ?? ['H0', 'H1']);
  const deps = {
    registry: {
      byWindow: x => (x === win && w.hasFront !== false ? {ctx: {pageId: w.alive ? 'p1' : 'p2', targetId: 'H0', contentsId: 1}} : null),
      entry: () => (w.hasEntry === false ? undefined : {window: win}),
    },
    connections: {host: id => (hosts.has(id) ? {} : null), open: async () => {}},
    send: {toOwner: (ctx, ch, payload) => { assert.equal(ch, 'lair:window-switch-state'); w.notices.push(payload); }},
    stage: async () => ({ctx: {pageId: 'p9'}, contents, activate: () => { w.activates++; }, discard: () => { w.discards++; }}),
    spawn: async () => null,
    onFirstPaint: () => () => {},
    prepareClose: async () => true,
    setClosing: () => {},
    announceReplace: async () => { w.announces++; },
    ending: () => false,
    loadLimitMs: 60000,
    log: () => {},
    ...over.deps,
  };
  return {deps, win, contents};
}
const pageCtx = {pageId: 'p1', contentsId: 1, targetId: 'H0'};

// ---- wire rows
const rows = [];
const counts = {};
const push = (tag, fields, expected) => { counts[tag] = (counts[tag] ?? 0) + 1; rows.push([tag, ...fields, expected].join(' ')); };
const flag = b => (b ? 1 : 0);
const list = a => (a.length ? a.join(',') : '-');
let state = (Number(seed) >>> 0) || 1;
const rnd = n => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state % n; };
const pick = a => a[rnd(a.length)];

async function attempt(promise) {
  try { return {value: await promise}; } catch (error) { return {error}; }
}

// K: known_verdict, observed as "unknown target throws computer-unknown" (from a stale page, so a known target ends 'ignored').
async function kCase(target, hosts, isText, isLocal, hostReg) {
  const w = world();
  const {deps} = makeDeps(w, {hosts});
  const r = await attempt(createWindowSwitch(deps).switchTargetOutcome({pageId: 'zz', contentsId: 1, targetId: 'H0'}, target));
  const known = !r.error;
  if (known) assert.equal(r.value, 'ignored'); else assert.equal(r.error.code, 'computer-unknown', String(r.error.stack));
  push('K', [flag(isText), flag(isLocal), flag(hostReg)], flag(known));
}

// P: switch_precheck. An older job is left hanging at stage (not preparing) or at prepareClose (preparing); the second request
// reaches 'start' when its connect throws 'second-start'.
async function pCase(c, variant) {
  const w = world();
  w.mode = 'first';
  const {deps, win, contents} = makeDeps(w, {deps: {}});
  let stagedCount = 0;
  deps.connections.open = async () => { if (w.mode === 'second') throw new Error('second-start'); };
  deps.stage = async () => {
    if (w.mode === 'hang') return new Promise(() => {});
    return {ctx: {pageId: 'p9'}, contents, activate() {}, discard() {}};
  };
  deps.onFirstPaint = listener => { if (w.mode === 'prepare') queueMicrotask(listener); return () => {}; };
  deps.prepareClose = () => new Promise(() => {});
  const sw = createWindowSwitch(deps);
  if (c.older) {
    w.mode = c.preparing ? 'prepare' : 'hang';
    sw.switchTargetOutcome(pageCtx, 'H1');
    for (let i = 0; i < 4; i++) await tick();
  }
  w.mode = 'second';
  w.hasEntry = c.hasWindow;
  w.hasFront = c.hasFront;
  w.destroyed = !c.hasFront && variant === 1;
  if (w.destroyed) w.hasFront = true;
  w.alive = c.samePage;
  if (c.fromWin) assert.ok(c.hasWindow);
  const from = c.fromWin ? win : {pageId: 'p1', contentsId: 1, targetId: 'H0'};
  const target = !c.known ? 'bad' : c.same ? 'H0' : 'H1';
  w.notices.length = 0;
  const r = await attempt(sw.switchTargetOutcome(from, target));
  let code;
  if (r.error) {
    if (r.error.code === 'computer-unknown') code = 0;
    else if (r.error.message === 'desktop.switch.noWindow') code = 1;
    else { assert.equal(r.error.message, 'second-start'); code = 5; }
  } else if (r.value === 'ignored') code = 2;
  else {
    assert.equal(r.value, 'same');
    const failed = w.notices.filter(n => n.phase === 'failed');
    assert.ok(failed.length <= 1);
    code = failed.length ? 4 : 3;
    if (failed.length) assert.equal(failed[0].message, 'desktop.switch.cancelled');
  }
  push('P', [flag(c.known), flag(c.hasWindow), flag(c.hasFront), flag(c.fromWin), flag(c.samePage), flag(c.older), flag(c.preparing), flag(c.same)], code);
}

// R: run_verdict. Each fake awaits sets alive() for the next check; paint kinds: 0 first paint, 1 timeout / did-fail-load / render gone, 2 window closed.
async function rCase(c, kind) {
  const w = world();
  const {deps, win, contents} = makeDeps(w, {deps: {}});
  deps.connections.open = async () => { w.alive = c.a; if (!c.connectOk) throw new Error('boom'); };
  deps.stage = async () => {
    w.alive = c.b;
    if (!c.stageOk) throw new Error('stage');
    return {ctx: {pageId: 'p9'}, contents, activate: () => { w.activates++; }, discard: () => { w.discards++; }};
  };
  deps.loadLimitMs = c.paint === 1 && kind === 0 ? 1 : 60000;
  deps.onFirstPaint = (listener, accepts) => {
    queueMicrotask(() => {
      w.alive = c.c;
      if (c.paint === 0) { assert.equal(accepts(contents), true); assert.equal(accepts({}), false); listener(); }
      else if (c.paint === 2) win.emit('closed');
      else if (kind === 1) contents.emit('did-fail-load', {}, -1, 'x', 'u', true);
      else if (kind === 2) contents.emit('render-process-gone');
    });
    return () => {};
  };
  deps.prepareClose = async () => { w.alive = c.d; return c.ready; };
  deps.announceReplace = async () => { w.announces++; w.alive = c.e; };
  const r = await attempt(createWindowSwitch(deps).switchTargetOutcome(pageCtx, c.remote ? 'H1' : 'local'));
  assert.equal(win.l.closed?.length ?? 0, 0);
  const failed = w.notices.filter(n => n.phase === 'failed');
  assert.ok(failed.length <= 1);
  const notice = failed.length ? {boom: 1, 'desktop.switch.loadFailed': 2, 'desktop.switch.loadTimeout': 3, 'desktop.switch.cancelled': 4}[failed[0].message] : 0;
  assert.notEqual(notice, undefined);
  let outcome;
  if (r.error) { assert.ok(['boom', 'stage', 'desktop.switch.loadTimeout'].includes(r.error.message)); outcome = 3; }
  else outcome = {switched: 0, superseded: 1, cancelled: 2}[r.value];
  assert.ok(w.discards <= 1);
  assert.equal(w.activates, outcome === 0 ? 1 : 0);
  assert.ok(w.enables <= 1);
  push('R', [flag(c.remote), flag(c.connectOk), flag(c.a), flag(c.stageOk), flag(c.b), c.paint, flag(c.c), flag(c.ready), flag(c.d), flag(c.e)],
    [outcome, notice, flag(w.discards > 0), flag(w.enables > 0), flag(w.announces > 0)].join(','));
}

// S: settle. A newer request for the page's own target cancels the running job (precheck 'same'); the run then fails or ends.
async function sCase(connectOk) {
  const w = world();
  const {deps} = makeDeps(w, {deps: {}});
  const sw = createWindowSwitch(deps);
  deps.connections.open = async () => {
    assert.equal(await sw.switchTargetOutcome(pageCtx, 'H0'), 'same');
    if (!connectOk) throw new Error('boom');
  };
  const r = await attempt(sw.switchTargetOutcome(pageCtx, 'H1'));
  assert.equal(r.value, 'superseded');
  push('S', [connectOk ? 1 : 3, 1], 1);
}
async function sPlain(outcomeCode, error) {
  // cancelled = false: the outcome of a plain run passes through (the R rows cover each code); one real throw for code 3.
  const w = world();
  const {deps} = makeDeps(w, {deps: {}});
  deps.connections.open = async () => { throw new Error('boom'); };
  const r = await attempt(createWindowSwitch(deps).switchTargetOutcome(pageCtx, 'H1'));
  assert.equal(r.error.message, 'boom');
  push('S', [3, 0], 3);
}

// W / C / T: openTargetWindowReported -> waitWindowPaint with a spawned fake window.
const EV = ['painted', 'closed', 'render-gone', 'fail-main', 'fail-undef', 'fail-sub', 'destroyed', 'timeout'];
const wait = ms => new Promise(r => setTimeout(r, ms));
async function windowRun(events, waitMsArg, limit, hasSpawned = true) {
  const w = world();
  let listener = null;
  const {deps, win, contents} = makeDeps(w, {deps: {}});
  deps.loadLimitMs = limit;
  deps.spawn = async () => (hasSpawned ? {window: win, contents, slot: 7} : null);
  deps.onFirstPaint = l => { listener = l; return () => { listener = null; }; };
  const sw = createWindowSwitch(deps);
  const delays = [];
  const realSet = globalThis.setTimeout;
  const real = events === null ? null : realSet;
  const promise = sw.openTargetWindowReported('local', waitMsArg);
  await tick();
  return {w, win, contents, promise, getListener: () => listener, delays, realSet, real};
}
async function wCase(events) {
  const hasTimeout = events.includes(7);
  const run = await windowRun(events, hasTimeout ? 2 : 100000, 100000);
  for (const e of events) {
    if (e === 0) run.getListener()?.();
    else if (e === 1) run.win.emit('closed');
    else if (e === 2) run.contents.emit('render-process-gone');
    else if (e === 3) run.contents.emit('did-fail-load', {}, -1, 'x', 'u', true);
    else if (e === 4) run.contents.emit('did-fail-load', {}, -1, 'x', 'u');
    else if (e === 5) run.contents.emit('did-fail-load', {}, -1, 'x', 'u', false);
    else if (e === 6) run.contents.emit('destroyed');
    else await wait(6);
  }
  let result = await Promise.race([run.promise, wait(8).then(() => 'none')]);
  if (result === 'none') { run.win.emit('closed'); await run.promise; }
  const code = result === 'none' ? -1 : ['painted', 'closed', 'load-failed', 'timeout'].indexOf(result.state);
  if (result !== 'none') assert.equal(result.windowSlot, 7);
  push('W', [list(events)], code);
}
async function cCase(waitMs, limit) {
  const delays = [];
  const realSet = globalThis.setTimeout;
  globalThis.setTimeout = (fn, ms) => { delays.push(ms); return 0; };
  let run;
  try { run = await windowRun(null, waitMs, limit); } finally { globalThis.setTimeout = realSet; }
  assert.equal(delays.length, 1);
  run.win.emit('closed');
  assert.equal((await run.promise).state, 'closed');
  assert.equal(delays[0], Math.max(0, Math.min(waitMs, limit)));
  push('C', [waitMs, limit], delays[0]);
}
function cMirror(waitMs, limit) { push('C', [waitMs, limit], Math.max(0, Math.min(waitMs, limit))); }
async function tCase(hasSpawned, waitMsArg, eventKind) {
  const run = await windowRun(null, waitMsArg, 100000, hasSpawned);
  const positive = hasSpawned && waitMsArg !== undefined && waitMsArg > 0;
  if (positive) {
    if (eventKind === 0) run.getListener()?.();
    else if (eventKind === 1) run.win.emit('closed');
    else if (eventKind === 2) run.contents.emit('render-process-gone');
    else run.win.emit('timeout-never');
  }
  if (positive && eventKind === 3) { /* timeout: restart with a short timer */ }
  let result;
  if (positive && eventKind === 3) {
    const short = await windowRun(null, 2, 100000, true);
    await wait(8);
    result = await short.promise;
    run.win.emit('closed');
    await run.promise;
  } else result = await run.promise;
  const state = {unavailable: 0, opened: 1, painted: 2, closed: 3, 'load-failed': 4, timeout: 5}[result.state];
  assert.notEqual(state, undefined);
  if (result.state !== 'unavailable') assert.equal(result.windowSlot, 7);
  const code = positive ? eventKind : 0;
  push('T', [flag(hasSpawned), waitMsArg === undefined ? 0 : waitMsArg, code], state);
}

// ---- cases
const hex = null;
for (const [target, hosts, isText, isLocal, hostReg] of [
  ['local', ['H0'], 1, 1, 0], ['local', ['local'], 1, 1, 1], ['H0', ['H0'], 1, 0, 1], ['H9', ['H0'], 1, 0, 0], ['', ['H0'], 1, 0, 0],
  ['LOCAL', ['H0'], 1, 0, 0], [' local', ['H0'], 1, 0, 0], [undefined, ['H0'], 0, 0, 0], [null, ['H0'], 0, 0, 0], [5, ['H0'], 0, 0, 0],
  [{}, ['H0'], 0, 0, 0], [['local'], ['H0'], 0, 0, 0], [true, ['H0'], 0, 0, 0], [undefined, [], 0, 0, 1], [null, [], 0, 0, 1],
]) await kCase(target, hosts, isText, isLocal, hostReg);

let pVariant = 0;
for (let m = 0; m < 256; m++) {
  const c = {known: !!(m & 1), hasWindow: !!(m & 2), hasFront: !!(m & 4), fromWin: !!(m & 8), samePage: !!(m & 16), older: !!(m & 32), preparing: !!(m & 64), same: !!(m & 128)};
  if (c.fromWin && !c.hasWindow) continue;
  await pCase(c, pVariant++ & 1);
  if (!c.hasFront && c.hasWindow) await pCase(c, 1 - ((pVariant - 1) & 1));
}

for (let m = 0; m < 1024; m++) {
  for (const paint of [0, 1, 2]) {
    const c = {remote: !!(m & 1), connectOk: !!(m & 2), a: !!(m & 4), stageOk: !!(m & 8), b: !!(m & 16), paint, c: !!(m & 32), ready: !!(m & 64), d: !!(m & 128), e: !!(m & 256)};
    if (m & 512) continue;
    for (const kind of paint === 1 ? [0, 1, 2] : [0]) await rCase(c, kind);
  }
}
await sCase(true);
await sCase(false);
await sPlain();

for (const a of [0, 1, 2, 3, 4, 5, 6, 7]) await wCase([a]);
await wCase([]);
for (const a of EV.keys()) for (const b of EV.keys()) await wCase([a, b]);
for (let i = 0; i < 160; i++) {
  const n = 3 + rnd(5);
  await wCase(Array.from({length: n}, () => (rnd(3) === 0 ? 5 : rnd(8))));
}
for (let i = 0; i < Number(randomCount) / 8; i++) await wCase(Array.from({length: 1 + rnd(8)}, () => pick([5, 5, 5, 4, 3, 2, 1, 6, 0, 7])));

for (const [w, l] of [[1, 1], [1, 0], [1, 100], [100, 1], [100, 100], [5000, 60000], [60000, 5000], [99999, 1], [1, 99999], [1, -5], [7, 0],
  [9007199254740991, 60000], [60000, 9007199254740991], [9007199254740991, 9007199254740991], [2, 3], [3, 2], [1000000000, 999999999]]) await cCase(w, l);
for (const [w, l] of [[0, 5], [-1, 5], [-5, -5], [-3, 4], [4, -3], [0, 0], [0, -1], [-9007199254740991, 9007199254740991], [9007199254740991, -9007199254740991]]) cMirror(w, l);

for (const spawned of [false, true]) for (const w of [undefined, 0, -1, -9, 1, 50, 100000]) {
  if (spawned && w !== undefined && w > 0) for (const k of [0, 1, 2, 3]) await tCase(spawned, w, k);
  else await tCase(spawned, w, 0);
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log('oracle cases ' + rows.length + ': ' + Object.entries(counts).map(([k, v]) => k + ' ' + v).join(', '));
