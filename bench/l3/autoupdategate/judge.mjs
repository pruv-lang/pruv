// LMAP-MV output judge. Usage: node judge.mjs <lair copy dir | ''> <seed> <random rounds>
// Runs the exact Lair lines of src/backend/engine-auto-update.ts at 417befa1 (LMAP-O form: key lines are asserted, then the
// types are stripped) inside a factory with fake deps and prints the fixtures as JSON: {label, input, expected} per case.
// Kinds: K constant, E eligible, S stopped by failures, N next failure count, B block, H hold code, C settle class, R replay.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, rounds] = process.argv.slice(2);
const path = 'src/backend/engine-auto-update.ts';
const commit = '417befa1';
const text = copy ? readFileSync(join(copy, path), 'utf8') : execFileSync(
  'git', ['-C', join(homedir(), 'Projects/lair'), 'show', `${commit}:${path}`], { encoding: 'utf8' });
const lines = text.split(/\r?\n/);
const at = n => lines[n - 1];
const expectedLines = {
  10: 'export const AUTO_UPDATE_INTERVAL_MS = 6 * 60 * 60 * 1000;',
  12: 'const STARTUP_DELAY_MS = 5 * 60 * 1000;',
  14: 'const SOON_MS = 1000;',
  16: 'const MAX_FAILURES = 2;',
  18: 'const RETRY_MS = 5 * 1000;',
  23: "const HELD_KEYS: ReadonlySet<string> = new Set(['wireEngine.update.busy', ...(process.platform === 'win32' ? ['wireEngine.update.permission'] : [])]);",
  77: '  const wanted = (id: EngineId): boolean => {',
  79: '    return setting.on && setting.engines[id] !== false;',
  83: '    if (!wanted(id) || !deps.engineOn(id)) return false;',
  85: "    return read.by === 'app' && read.compare === 'newer';",
  90: "    return Boolean(failed && failed.count >= MAX_FAILURES && failed.version === (deps.read(id).latest ?? ''));",
  94: "    if (deps.batchActive() || deps.busy(id)) return 'other-update';",
  96: "    if (lane !== undefined && ENGINE_IDS.some(other => other !== id && deps.lane(other) === lane && (deps.busy(other) || running.has(other)))) return 'other-update';",
  97: "    return deps.childCount(id) > 0 ? 'in-use' : undefined;",
  106: "  function hold(id: EngineId, waitReason: 'in-use' | 'other-update' | 'soon', carryFrom = items.get(id)): void {",
  109: "    if (item?.state === 'waiting' && item.waitReason === waitReason && (item.busyCount ?? 0) > 0 === count > 0) return;",
  110: "    const carried = carryFrom && (carryFrom.state === 'waiting' || carryFrom.state === 'failed' || carryFrom.state === 'held') && carryFrom.note ? { note: carryFrom.note } : {};",
  111: "    setItem(id, { state: 'waiting', ...carried, waitReason, ...(count > 0 ? { busyCount: count } : {}) });",
  114: '    waiting.delete(id);',
  115: "    if (items.get(id)?.state !== 'done' && items.delete(id) && !deps.closing()) deps.changed();",
  216: '  function settle(id: EngineId, target: string, note: EngineUpdateNote | undefined): void {',
  217: "    if (note?.ok && note.code === 'updated') {",
  220: "    } else if (note?.ok && note.code === 'latest') {",
  224: "    } else if (note?.code === 'cancelled') {",
  226: '    } else if (note && !note.ok && note.textI18n && HELD_KEYS.has(note.textI18n.key)) {',
  229: "    } else fail(id, target, note ? { note } : { code: 'no-result' });",
  234: '    failures.set(id, { version: target, count: before && before.version === target ? before.count + 1 : 1 });',
};
for (const [n, line] of Object.entries(expectedLines)) assert.equal(at(n), line, `${path}:${n}`);
assert.equal(lines.length >= 236, true);

const slice = (a, b) => lines.slice(a - 1, b).join('\n');
const constant = n => Function(`return ${at(n).replace(/^.*?= /, '').replace(/;$/, '')}`)();
const KONST = [constant(10), constant(12), constant(14), constant(16), constant(18)];
const factory = 'export function make(process, ENGINE_IDS, deps) {\n'
  + `const MAX_FAILURES = ${constant(16)};\n`
  + at(23) + '\n'
  + 'const items = new Map(); const waiting = new Set(); const failures = new Map(); const running = new Map();\n'
  + slice(77, 98) + '\n' + slice(100, 112) + '\n' + slice(113, 116) + '\n' + slice(216, 236) + '\n'
  + 'return { wanted, eligible, stoppedByFailures, blockOf, hold, settle, fail, items, failures, running, waiting };\n}\n';
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(factory)));

const IDS = ['claude', 'codex', 'grok'];
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const b = v => (v ? 1 : 0);
const fixtures = [];
const add = (label, input, expected) => fixtures.push({ label, input, expected: String(expected) });

function fakeDeps(over = {}) {
  let changed = 0;
  const deps = {
    settings: () => ({ on: true, engines: {} }), engineOn: () => true, read: () => ({ by: 'app', compare: 'newer', latest: 'v' }),
    batchActive: () => false, busy: () => false, lane: () => undefined, childCount: () => 0,
    closing: () => false, changed: () => { changed++; }, now: () => 1, ...over,
  };
  return { deps, changes: () => changed };
}
const make = (platform, over) => { const f = fakeDeps(over); return { ...f, api: m.make({ platform }, IDS, f.deps) }; };

for (let i = 0; i < KONST.length; i++) add(`constant ${i}`, `K ${i}`, KONST[i]);

function eligibleCase(f) {
  const [on, off, engineOn, byApp, newer] = f;
  const { api } = make('linux', {
    settings: () => ({ on: !!on, engines: off ? { claude: false } : {} }), engineOn: () => !!engineOn,
    read: () => ({ by: byApp ? 'app' : 'user', compare: newer ? 'newer' : 'same', latest: 'v' }),
  });
  add(`eligible ${f.join('')}`, `E ${f.join(' ')}`, b(api.eligible('claude')));
}
for (let mask = 0; mask < 32; mask++) eligibleCase(Array.from({ length: 5 }, (_, k) => (mask >> k) & 1));
{ // an engine absent from the per-engine map counts as on
  const { api } = make('linux', { settings: () => ({ on: true, engines: { codex: false } }) });
  assert.equal(api.eligible('claude'), true);
}

function stopCase(label, hasFailed, version, count, latest) {
  const { api } = make('linux', { read: () => ({ by: 'app', compare: 'newer', latest }) });
  if (hasFailed) api.failures.set('claude', { version, count });
  add(label, `S ${b(hasFailed)} ${hex(version)} ${count} ${hex(latest)}`, b(api.stoppedByFailures('claude')));
}
function nextCase(label, hasPrev, prev, count, target) {
  const { api } = make('linux');
  if (hasPrev) api.failures.set('claude', { version: prev, count });
  api.fail('claude', target, { code: 'x' });
  add(label, `N ${b(hasPrev)} ${hex(prev)} ${count} ${hex(target)}`, api.failures.get('claude').count);
}
{ // a missing latest reads as the empty string
  const { api } = make('linux', { read: () => ({ by: 'app', compare: 'newer' }) });
  api.failures.set('claude', { version: '', count: 2 });
  assert.equal(api.stoppedByFailures('claude'), true);
}
const VERS = [['v1', 'v1'], ['v1', 'v2'], ['v1', 'v'], ['', ''], ['', 'v1'], ['v1', ''], ['1.2.3', '1.2.4'], ['1.2.3', '1.2.3'],
  ['한국어😀', '한국어😀'], ['한국어😀', '한국어😁'], ['é', 'e']];
for (const hasFailed of [0, 1]) for (const [a, c] of VERS) for (const count of [0, 1, 2, 3, 10]) {
  stopCase(`stop ${hasFailed} ${a}|${c} ${count}`, hasFailed, a, count, c);
  nextCase(`next ${hasFailed} ${a}|${c} ${count}`, hasFailed, a, count, c);
}

// lane modes: 0 no lane, 1 lane and no conflict, 2 other busy, 3 other running, 4 lane undefined while another engine is busy,
// 5 other engine on a different lane is busy
function blockCase(batch, selfBusy, mode, children) {
  const lane = e => (mode === 0 || mode === 4 ? undefined : (mode === 5 && e !== 'claude' ? 'z' : 'L'));
  const busy = e => (e === 'claude' ? !!selfBusy : (mode === 2 || mode === 4 || mode === 5) && e === 'codex');
  const { api } = make('linux', { batchActive: () => !!batch, busy, lane, childCount: () => children });
  if (mode === 3) api.running.set('codex', { id: 'codex' });
  const conflict = mode === 2 || mode === 3;
  const got = api.blockOf('claude');
  add(`block ${batch}${selfBusy}m${mode}c${children}`, `B ${batch} ${selfBusy} ${b(conflict)} ${children}`,
    got === 'other-update' ? 2 : got === 'in-use' ? 1 : 0);
}
for (const batch of [0, 1]) for (const selfBusy of [0, 1]) for (let mode = 0; mode <= 5; mode++) for (const children of [0, 1, 5]) blockCase(batch, selfBusy, mode, children);

const STATES = [undefined, 'waiting', 'failed', 'held', 'done'];
const REASONS = [undefined, 'in-use', 'other-update', 'soon'];
function holdCase(is, ir, busy, reason, count, cs, note) {
  const { api, changes } = make('linux', { childCount: () => count });
  if (is) api.items.set('claude', { state: STATES[is], ...(ir ? { waitReason: REASONS[ir] } : {}), ...(busy ? { busyCount: busy } : {}) });
  const carry = cs === 0 ? null : { state: STATES[cs], ...(note ? { note: { ok: false, code: 'failed' } } : {}) };
  const before = api.items.get('claude');
  api.hold('claude', REASONS[reason], carry);
  const after = api.items.get('claude');
  let code = 0;
  if (after !== before) {
    assert.equal(after.state, 'waiting');
    assert.equal(after.waitReason, REASONS[reason]);
    assert.equal(after.busyCount, count > 0 ? count : undefined);
    code = 1 + ('note' in after ? 2 : 0) + ('busyCount' in after ? 4 : 0);
  } else assert.equal(changes(), 0);
  add(`hold ${is}${ir}${busy}${reason}${count}${cs}${note}`, `H ${is} ${ir} ${busy} ${reason} ${count} ${cs} ${note}`, code);
}
for (let is = 0; is <= 4; is++) for (let ir = 0; ir <= 3; ir++) for (const busy of [0, 2]) for (let reason = 1; reason <= 3; reason++)
  for (const count of [0, 1, 3]) for (let cs = 0; cs <= 4; cs++) for (const note of [0, 1]) holdCase(is, ir, busy, reason, count, cs, note);
{ // carryFrom defaults to the stored item
  const { api } = make('linux');
  api.items.set('claude', { state: 'failed', note: { ok: false, code: 'failed' } });
  api.hold('claude', 'soon');
  assert.equal('note' in api.items.get('claude'), true);
}

const NOTE = ['none', 'updated', 'latest', 'cancelled', 'failed'];
const KEYS = ['wireEngine.update.failed', 'wireEngine.update.busy', 'wireEngine.update.permission'];
function settleCase(nc, ok, text, kc, win) {
  const { api } = make(win ? 'win32' : 'linux');
  api.failures.set('claude', { version: 'v', count: 1 });
  api.items.set('claude', { state: 'waiting', waitReason: 'soon' });
  const note = nc === 0 ? undefined : { ok: !!ok, code: NOTE[nc], ...(text ? { textI18n: { key: KEYS[kc] } } : {}) };
  api.settle('claude', 'v', note);
  const item = api.items.get('claude');
  const count = api.failures.get('claude')?.count;
  let code;
  if (item?.state === 'done') { assert.equal(api.failures.has('claude'), false); code = 1; }
  else if (!item && !api.failures.has('claude')) code = 2;
  else if (!item) { assert.equal(count, 1); code = 3; }
  else if (item.state === 'held') { assert.equal(count, 1); code = 4; }
  else { assert.equal(item.state, 'failed'); assert.equal(count, 2); code = item.note ? 5 : 6; }
  add(`settle ${nc}${ok}${text}${kc}${win}`, `C ${nc} ${ok} ${text} ${kc} ${win}`, code);
}
for (let nc = 0; nc <= 4; nc++) for (const ok of [0, 1]) for (const text of [0, 1]) for (let kc = 0; kc <= 2; kc++) for (const win of [0, 1]) settleCase(nc, ok, text, kc, win);

// replay: one engine, rows "<version> <o>\n"; o = f failed, u updated, h held (file busy)
function replayCase(label, rows) {
  let current = '';
  const { api } = make('linux', { read: () => ({ by: 'app', compare: 'newer', latest: current }) });
  let skipped = 0;
  for (const [v, o] of rows) {
    current = v;
    if (api.stoppedByFailures('claude')) { skipped++; continue; }
    if (o === 'f') api.settle('claude', v, { ok: false, code: 'failed', text: 'x' });
    else if (o === 'u') api.settle('claude', v, { ok: true, code: 'updated' });
    else api.settle('claude', v, { ok: false, code: 'failed', text: 'x', textI18n: { key: 'wireEngine.update.busy' } });
  }
  add(label, `R ${hex(rows.map(([v, o]) => `${v} ${o}\n`).join(''))}`, skipped);
}
const R = s => s.split(' ').filter(Boolean).map(t => { const [v, o] = t.split(':'); return [v === '_' ? '' : v, o]; });
const handRows = ['', 'a:f', 'a:f a:f', 'a:f a:f a:f', 'a:f a:f a:f a:f a:f', 'a:f a:f a:u a:f a:f a:f', 'a:f b:f a:f b:f',
  'a:f a:f b:f a:f', 'a:f a:f b:f b:f b:f', 'a:f a:h a:f a:f', 'a:f a:h a:h a:f', 'a:f a:f a:h a:f', 'a:f a:u a:f a:u',
  '_:f _:f _:f', '_:f _:f v:f _:f _:f', 'ab:f a:f ab:f a:f', 'a:f ab:f ab:f ab:f', 'ab:f ab:f a:f a:f a:f',
  '1.2.3:f 1.2.3:f 1.2.4:f 1.2.4:f 1.2.4:f 1.2.3:f', '한국어😀:f 한국어😀:f 한국어😀:f 한국어😁:f', 'é:f é:f e:f é:f',
  'v10:f v10:f v1:f v10:f v1:f v1:f', 'a:u a:u a:h a:h', 'a:f a:f a:f a:u a:f a:f a:f a:f', 'a:f b:u a:f a:f a:f',
  'abcdefgh:f abcdefgh:f abcdefgh:f abcdefgi:f abcdefgi:f abcdefgi:f', 'x:f x:f x:f x:f x:u x:f x:f x:f'];
handRows.forEach((s, i) => replayCase(`replay hand ${i}`, R(s)));

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const VW = ['', 'a', 'b', 'ab', '1.0', '1.1', 'é', '한', '😀', 'v10', 'v1'];
for (let r = 0; r < Number(rounds); r++) {
  const rows = Array.from({ length: pick(r % 20 === 0 ? 60 : 14) }, () => [VW[pick(r % 3 === 0 ? 2 : VW.length)], 'ffffuh'[pick(6)]]);
  replayCase(`random replay ${r}`, rows);
  stopCase(`random stop ${r}`, pick(3) > 0, VW[pick(VW.length)], pick(5), VW[pick(VW.length)]);
  nextCase(`random next ${r}`, pick(3) > 0, VW[pick(VW.length)], pick(5), VW[pick(VW.length)]);
}
process.stdout.write(JSON.stringify(fixtures));
