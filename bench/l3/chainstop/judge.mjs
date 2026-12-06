// LMAP-MW output judge. Usage: node judge.mjs <lair copy dir | ''> <seed> <random rounds>
// Runs the exact Lair lines of src/backend/automation/event-ingest.ts at 417befa1 (LMAP-O form: key lines are asserted, then the
// types are stripped) inside a factory with fake deps and prints the fixtures as JSON: {label, input, expected} per case.
// Kinds: K constant, D next depth, P root pick, L chain limit, V limit value, U cut units, S is secret, W webhook precheck, T secret lines.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, rounds] = process.argv.slice(2);
const commit = '417befa1';
const load = path => (copy ? readFileSync(join(copy, path), 'utf8') : execFileSync(
  'git', ['-C', join(homedir(), 'Projects/lair'), 'show', `${commit}:${path}`], { encoding: 'utf8' })).split(/\r?\n/);
const lines = load('src/backend/automation/event-ingest.ts');
const shared = load('src/shared/task-actions.ts');
const at = n => lines[n - 1];
const expectedLines = {
  13: 'const EXCERPT_MAX = 8000;',
  14: 'const TITLE_MAX = 300;',
  15: 'const HOUR_MS = 3600_000;',
  43: "const isSecret = (value: string | undefined): value is string => typeof value === 'string' && /^[0-9a-f]{64}$/.test(value);",
  55: "  const quietly = (work: () => void): void => { try { work(); } catch (error) { deps.reportError(error); } };",
  84: "    const value = limit === 'depth' ? chain.maxDepth : limit === 'root' ? chain.maxPerRoot : chain.maxPerHour;",
  92: '  function push(task: IngestTask, data: TaskEventData, key: string, cause?: Cause): PushResult {',
  96: '    const depth = cause ? (cause.depth ?? 0) + 1 : 0;',
  97: '    const rootId = cause ? cause.rootId ?? cause.id : id;',
  102: "      const limit = depth > chain.maxDepth ? 'depth' as const",
  103: "        : cause && deps.tables.rootEventCount(rootId) + 1 > chain.maxPerRoot ? 'root' as const",
  117: '  function settleTo(task: IngestTask, info: Settled, cause: Cause | undefined): void {',
};
for (const [n, line] of Object.entries(expectedLines)) assert.equal(at(n), line, `event-ingest.ts:${n}`);
assert.match(at(104), /eventCountSince\(task\.id, new Date\(now - HOUR_MS\)\.toISOString\(\)\) \+ 1 > chain\.maxPerHour \? 'hour' as const : undefined;$/);
assert.match(at(121), /title: info\.title\.slice\(0, TITLE_MAX\).*excerpt: String\(info\.excerpt \?\? ''\)\.slice\(0, EXCERPT_MAX\)/);
assert.match(at(76), /^  function stopped\(/);
assert.equal(at(86), '  }');
assert.equal(at(114), '  }');
assert.equal(at(122), '  }');
assert.equal(shared[16], 'export const TASK_CHAIN_DEFAULTS = { maxDepth: 4, maxPerRoot: 10, maxPerHour: 30 } as const;');
assert.equal(lines.length >= 271, true);
const precheck = /if \((!isSecret\(stored\) \|\| given\.length !== stored\.length) \|\| !timingSafeEqual/.exec(at(200));
assert.ok(precheck, 'webhook precheck at line 200');
assert.equal(at(199), "        const given = Buffer.from(typeof secret === 'string' ? secret : '');");

const slice = (a, b) => lines.slice(a - 1, b).join('\n');
const TASK_CHAIN_DEFAULTS = { maxDepth: 4, maxPerRoot: 10, maxPerHour: 30 };
const factory = 'export function make(deps, randomUUID, prepareEffect, wire, TASK_CHAIN_DEFAULTS) {\n'
  + [at(13), at(14), at(15), at(43), at(55)].join('\n') + '\n'
  + slice(76, 86) + '\n' + slice(92, 114) + '\n' + slice(117, 122) + '\n'
  + 'return { push, settleTo, isSecret };\n}\n';
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(factory)));
const precheckOf = new Function('isSecret', 'Buffer', 'stored', 'text', `const given = Buffer.from(text); return !(${precheck[1]});`);

function world(chain, rc, hc, withSettings = true) {
  const w = { events: [], stops: [], notices: [], uuid: 0 };
  const deps = {
    settings: () => (withSettings ? { ...(chain ? { chain } : {}) } : undefined),
    tables: {
      hasEventKey: () => false, rootEventCount: () => rc, eventCountSince: () => hc, taskEvent: () => undefined,
      addTaskEvent: e => { w.events.push(e); return { fresh: true, id: e.id }; },
      stopTaskEvent: (id, key, effect) => { w.stops.push(effect); return true; },
    },
    wake: () => {}, notify: (id, notice) => { w.notices.push(notice); }, reportError: e => { throw e; },
  };
  w.api = m.make(deps, () => `id${++w.uuid}`, x => x, (key, args) => ({ key, args }), TASK_CHAIN_DEFAULTS);
  return w;
}
const task = { id: 't', enabled: true, on: { source: 'delegation' } };
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const b = v => (v ? 1 : 0);
const fixtures = [];
const add = (label, input, expected) => fixtures.push({ label, input, expected: String(expected) });
let kd = 0;

add('title_max', 'K 0', 300);
add('excerpt_max', 'K 1', 8000);

const CODE = { depth: 1, root: 2, hour: 3 };
function pushed(cause, chain, rc, hc, defaults = false) {
  const w = world(defaults ? undefined : chain, rc, hc);
  const res = w.api.push(task, { kind: 'x' }, 'k', cause);
  if (res.status === 'stopped') {
    assert.equal(w.stops.length, 1);
    const limit = w.stops[0].args.limit;
    const value = Number(w.notices[0].args.limit.split(' ')[1]);
    assert.equal(w.notices[0].args.limit, `${limit} ${value}`);
    return { code: CODE[limit], value, depth: w.stops[0].args.depth, event: undefined };
  }
  assert.equal(res.status, 'accepted');
  return { code: 0, value: undefined, depth: w.events[0].depth, event: w.events[0] };
}

// depth / root pick: the lineage written by the real push (accepted with huge limits)
const HUGE = { maxDepth: 1000000, maxPerRoot: 1000000, maxPerHour: 1000000 };
for (const has of [0, 1]) for (const known of [0, 1]) for (const cd of [0, 1, 4, 19, 1000]) {
  const cause = has ? { id: 'cid', ...(known ? { depth: cd } : {}) } : undefined;
  const r = pushed(cause, HUGE, 0, 0);
  add(`depth ${has}${known}${cd}`, `D ${has} ${known} ${cd}`, r.depth);
}
for (const has of [0, 1]) for (const hasRoot of [0, 1]) {
  const cause = has ? { id: 'cid', ...(hasRoot ? { rootId: 'rid' } : {}) } : undefined;
  const r = pushed(cause, HUGE, 0, 0);
  const got = r.event.rootId;
  add(`root ${has}${hasRoot}`, `P ${has} ${hasRoot}`, got === r.event.id ? 0 : got === 'rid' ? 1 : (assert.equal(got, 'cid'), 2));
}

// chain limit and the limit value: real push with a cause of depth - 1
function limitCase(label, has, depth, md, rc, mr, hc, mh) {
  const chain = { maxDepth: md, maxPerRoot: mr, maxPerHour: mh };
  const cause = has ? { id: 'cid', rootId: 'rid', depth: depth - 1 } : undefined;
  const r = pushed(cause, chain, rc, hc);
  assert.equal(r.depth, depth);
  add(label, `L ${b(has)} ${depth} ${md} ${rc} ${mr} ${hc} ${mh}`, r.code);
  if (r.code) add(`${label} value`, `V ${r.code} ${md} ${mr} ${mh}`, r.value);
  if (md === 4 && mr === 10 && mh === 30) { // chain absent: the defaults
    const d = pushed(cause, chain, rc, hc, true);
    assert.equal(d.code, r.code);
  }
}
const near = (x, lo = 0) => [x - 2, x - 1, x, x + 1].filter(v => v >= lo);
for (const has of [0, 1]) for (const depth of has ? [1, 2, 3, 4, 5, 6, 21] : [0])
  for (const md of [0, 1, 3, 4, 20]) for (const mr of [1, 2, 10]) for (const mh of [1, 5, 30])
    for (const rc of [...near(mr), 0]) for (const hc of [...near(mh), 0]) limitCase(`limit ${has}${depth}/${md} ${rc}/${mr} ${hc}/${mh}`, has, depth, md, rc, mr, hc, mh);
limitCase('limit big', 1, 5, 1000000000 - 1, 999999999, 1000000000, 999999999, 1000000000);
limitCase('limit big2', 1, 1000000000 - 1, 1000000000, 999999999, 1000000000, 999999999, 1000000000);

// cut: the UTF-16 slice; a cut inside a surrogate pair leaves a lone high surrogate in TS (KD, the port stops before the pair)
function cutCase(label, text, max) {
  const cut = text.slice(0, max);
  const code = cut.charCodeAt(cut.length - 1);
  const lone = cut.length > 0 && code >= 0xd800 && code <= 0xdbff && cut.length < text.length;
  if (lone) kd++;
  const kept = lone ? cut.slice(0, -1) : cut;
  add(`${label}${lone ? ' kd' : ''}`, `U ${hex(text)} ${max}`, Buffer.byteLength(kept, 'utf8'));
}
const checkSettleTo = (title, excerpt) => {
  const w = world(HUGE, 0, 0);
  w.api.settleTo({ ...task, on: { source: 'delegation' } }, { sessionId: 's', delegationId: 'd', state: 'done', title, excerpt }, undefined);
  return w.events[0].data;
};
const SAMPLES = ['', 'a', 'abc', 'é', '한국어', '😀', 'a😀b', '😀😀😀', 'aé한😀z', 'é한😀'.repeat(7), 'x'.repeat(40)];
for (const t of SAMPLES) {
  for (let max = 0; max <= 12; max++) cutCase(`cut ${max}`, t, max);
  cutCase('cut len', t, t.length);
  cutCase('cut len-1', t, Math.max(0, t.length - 1));
  cutCase('cut huge', t, 1000000000);
}
const longMix = 'aé한😀'.repeat(3000);
for (const max of [299, 300, 301, 7998, 7999, 8000, 8001, 100, 12000, 12001]) cutCase(`cut long ${max}`, longMix, max);
for (const max of [299, 300, 301]) cutCase(`cut astral ${max}`, '😀'.repeat(400), max);
for (const max of [7999, 8000, 8001]) cutCase(`cut astral ${max}`, '😀'.repeat(5000), max);
for (const t of [longMix, '😀'.repeat(400), 'é'.repeat(500)]) { // the real settleTo caps
  const d = checkSettleTo(t, t);
  assert.equal(d.title, t.slice(0, 300));
  assert.equal(d.excerpt, t.slice(0, 8000));
}

const hex64 = 'a'.repeat(32) + '0123456789abcdef'.repeat(2);
const SECRETS = ['', hex64, hex64 + '\n', '\n' + hex64, hex64.slice(1), hex64 + '0', hex64.toUpperCase(), 'g' + hex64.slice(1), hex64.slice(0, 63) + 'g',
  hex64.slice(0, 63) + '/', hex64.slice(0, 63) + ':', hex64.slice(0, 63) + '`', hex64.slice(0, 63) + 'G', '0'.repeat(64), 'f'.repeat(64), '9'.repeat(64),
  '0'.repeat(63) + '@', '0'.repeat(63) + 'é', 'é' + '0'.repeat(62), '0'.repeat(32) + ' ' + '0'.repeat(31), '한'.repeat(21) + '0', hex64.slice(0, 63) + '\n', ' ' + hex64.slice(1)];
const api = world(HUGE, 0, 0).api;
for (const [i, t] of SECRETS.entries()) {
  add(`secret ${i}`, `S ${hex(t)}`, b(api.isSecret(t)));
  for (const [j, g] of SECRETS.entries()) add(`webhook ${i} ${j}`, `W ${hex(t)} ${hex(g)}`, b(precheckOf(api.isSecret, Buffer, t, g)));
}
const secretLines = text => text.split('\n').filter(api.isSecret).length;
const tcase = (label, text) => add(label, `T ${hex(text)}`, secretLines(text));
tcase('lines empty', '');
tcase('lines one', hex64);
tcase('lines many', `${hex64}\n${hex64}\nxx\n${hex64}\n`);
tcase('lines blank', `\n\n${hex64}\n\n`);
tcase('lines near', `${hex64.slice(1)}\n${hex64}0\n${hex64}\n${'0'.repeat(63)}g`);
tcase('lines last', `x\n${hex64}`);
tcase('lines wide', `é\n${hex64}\n한${hex64.slice(3)}\n${hex64}`);

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const POOL = ['a', 'b', 'z', 'é', 'ß', '한', '😀', '😁', '\u0000', ' ', '\n', '0', 'f', 'g', '9', 'A'];
const rtext = n => Array.from({ length: pick(n + 1) }, () => POOL[pick(POOL.length)]).join('');
for (let r = 0; r < Number(rounds); r++) {
  const t = rtext(r % 10 === 0 ? 90 : 20);
  cutCase(`random cut ${r}`, t, pick(40));
  const has = pick(2);
  const md = pick(7), mr = 1 + pick(4), mh = 1 + pick(4);
  limitCase(`random limit ${r}`, has, has ? 1 + pick(8) : 0, md, pick(6), mr, pick(6), mh);
  const hexish = Array.from({ length: pick(3) === 0 ? 64 : 60 + pick(8) }, () => '0123456789abcdefg'[pick(pick(5) === 0 ? 17 : 16)]).join('');
  add(`random secret ${r}`, `S ${hex(hexish)}`, b(api.isSecret(hexish)));
  add(`random webhook ${r}`, `W ${hex(hexish)} ${hex(pick(2) ? hexish : rtext(70))}`, 0);
  const wf = fixtures[fixtures.length - 1];
  const [, hs, hg] = wf.input.split(' ');
  const dec = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
  wf.expected = String(b(precheckOf(api.isSecret, Buffer, dec(hs), dec(hg))));
  tcase(`random lines ${r}`, Array.from({ length: pick(6) }, () => (pick(2) ? hexish : hex64)).join('\n'));
}
process.stderr.write(`kd rows: ${kd}\n`);
process.stdout.write(JSON.stringify(fixtures));
