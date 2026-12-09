// LMAP-WL judge: Lair src/remote/phone-shapes.ts at 473016308 (cut, put, putI18n, scheduleRunOf, scheduleOf) and
// src/shared/i18n/wire.ts (isWireText), exact line cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet,
// packet = "<tag> <kind> <fields>". The answer is the JSON.stringify text of the shaped object. The spec lane makes every
// string well formed (toWellFormed); the lair lane is the raw Lair text. They differ only where `cut` slices inside a
// surrogate pair: Lair keeps the lone surrogate, Pruv texts are UTF-8 and write U+FFFD there (KD-TN1, as in bench/l3/delegview).
// Rows where the lanes differ carry the tag KD-TN1; every other row must agree.
// Host scope (both lanes alike): the record field types of src/shared/schedules.ts. The packet carries text fields as UTF-8,
// counts as integers, enums as codes, `*?: true` flags as booleans (false is absent), `run.start` as its `JSON.stringify` text,
// `scheduleRunEvent` / `scheduleFailureUnseen` as their answers (`picked`, a flag; both are fakes here, not cuts), and every
// `errorI18n` value as the host's typeof reads of isWireText (not an object, an array, a non-string key or `args` that is not
// a plain object is `-`); Pruv decides the empty key, the key length and the argument value types. The four `wireLocal` texts
// of the precheck failure branch are rendered by the host (a fake `wireLocal` here) and carried only when the run has a
// precheckFail, a non-empty errorTail and a typeof-clean errorI18n; Pruv decides the branch.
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = '473016308';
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
expect(PS, 37, 'const cut = (text: string, max = 200) =>');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 1546, 'function scheduleRunOf(run: ScheduleRun): Json {'); expect(PS, 1571, '}');
expect(PS, 1574, 'export function scheduleOf(view: ScheduleView): Json {'); expect(PS, 1621, '  return out;'); expect(PS, 1622, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 37, 37], [PS, 44, 46], [PS, 49, 52], [PS, 1546, 1571], [PS, 1574, 1622], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

// Fakes for what the cuts call and the port does not own: the host's wire / wireLocal renderer and the two schedule-details answers.
const FAKES = `
const wire = (key, params) => (params && Object.keys(params).length ? {key, args: {...params}} : {key});
const wireLocal = (text, fallback, lang) => (text && typeof text.key === 'string'
  ? lang + ':' + text.key + (text.args && typeof text.args === 'object' ? '(' + Object.entries(text.args).map(([k, v]) => k + '=' + String(v)).join(',') + ')' : '') + (fallback ? '|' + fallback : '')
  : fallback);
const scheduleFailureUnseen = view => view.fakeFailureUnseen === true;
const scheduleRunEvent = view => view.fakePicked;
const scrubWireArgs = args => args;
`;
const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {scheduleOf, scheduleRunOf, wireLocal, wire};';
const LAIR = new Function(`${FAKES}\n${stripTypeScriptTypes(code)}\n${EXPORTS}`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OI = v => (v === undefined || v === null ? '-' : String(v));
const OB = v => (v === undefined || v === null ? '-' : B(v));
// The host's isWireText typeof reads; the rest is Pruv's.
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
const PHASE = {starting: 'S', started: 'T', skipped: 'K', failed: 'F'};
const TRIGGER = {time: 't', 'catch-up': 'c', manual: 'm', event: 'e'};
const SKIP = {'app-off': 'a', 'not-checked': 'n', 'too-old': 'o', 'previous-running': 'p', 'other-schedules': 's', 'too-many': 'm', changed: 'c',
  'no-permission': 'r', partial: 'x', 'precheck-empty': 'e'};
const PREFAIL = {exit: 'e', signal: 's', timeout: 't', spawn: 'p', 'no-folder': 'n'};
const GHERR = {'not-github': 'n', 'no-git': 'g', detached: 'd', 'gh-missing': 'm', 'gh-old': 'o', 'logged-out': 'l', 'no-access': 'a'};
const GHEVENT = {'pr-opened': 'p', 'checks-failed': 'c', 'issue-labeled': 'i'};
const AUTO = {ok: 'o', empty: 'e', fail: 'f', timeout: 't'};
const CAUSE = {sleep: 's', 'app-off': 'a', stall: 't', busy: 'b'};
const DONE = {once: 'o', count: 'c', until: 'u', condition: 'n'};
const eventTok = e => (e ? ['E', GHEVENT[e.kind], e.number, T(e.title), B(e.ready), OT(e.label)].join(' ') : '-');
// The four wireLocal texts, carried when Lair would render them (a precheckFail, a non-empty errorTail, a typeof-clean errorI18n).
const precheckTok = run => {
  if (!run.precheckFail || !run.errorTail || wireTok(run.errorI18n) === '-') return '-';
  const tail = LAIR.wire('wireWork.schedule.precheckTail', {tail: run.errorTail});
  const f = (w, fb, lang) => LAIR.wireLocal(w, fb, lang);
  return ['P', T(f(run.errorI18n, run.error ?? '', 'ko')), T(f(run.errorI18n, run.error ?? '', 'en')), T(f(tail, '', 'ko')), T(f(tail, '', 'en'))].join(' ');
};
const runTok = run => [PHASE[run.phase], T(run.at), run.start === undefined || run.start === null ? '-' : T(JSON.stringify(run.start)), TRIGGER[run.trigger],
  run.skip ? SKIP[run.skip] : '-', OT(run.sessionId), OT(run.turnId), OI(run.count), eventTok(run.event), run.errorCode ? GHERR[run.errorCode] : '-',
  run.precheckFail ? PREFAIL[run.precheckFail] : '-', OT(run.error), OT(run.errorTail), wireTok(run.errorI18n), precheckTok(run)].join(' ');
const repeatTok = r => {
  switch (r.kind) {
    case 'once': return `O ${T(r.at)}`;
    case 'hourly': return `H ${r.minute}`;
    case 'daily': return `D ${T(r.time)}`;
    case 'weekdays': return `W ${T(r.time)}`;
    case 'weekly': return `K ${r.day} ${T(r.time)}`;
    case 'github': return `G ${GHEVENT[r.event]} ${OT(r.branch)} ${r.labels ? `L ${r.labels.length}${r.labels.map(l => ' ' + T(l)).join('')}` : '-'}`;
    case 'every': return `E ${r.seconds}`;
    default: throw new Error('repeat');
  }
};
const pickedTok = p => (p ? `P ${T(p.event.key)} ${p.event.number} ${T(p.event.title)} ${T(p.event.at)} ${B(p.pending)}` : '-');
const gapTok = g => (g ? `G ${T(g.from)} ${T(g.to)} ${CAUSE[g.cause]}` : '-');
const stateTok = s => (s ? `Q ${B(s.running)} ${OT(s.lastAt)} ${s.lastResult ? AUTO[s.lastResult] : '-'} ${s.gapCount} ${gapTok(s.lastGap)}` : '-');
const stopTok = s => (s ? `Z ${OI(s.maxRuns)} ${OT(s.until)} ${OT(s.when)}` : '-');
const viewTok = v => [T(v.id), T(v.name), T(v.prompt), repeatTok(v.repeat), T(v.engine), T(v.model), T(v.projectPath), B(v.paused === true), B(v.done === true),
  OI(v.startedRuns), B(v.running === true), String(v.runs.length), ...v.runs.map(runTok), B(v.fakeFailureUnseen === true), pickedTok(v.fakePicked),
  OT(v.engineAny?.tier), OT(v.account), OB(v.startFallback), v.doneReason ? DONE[v.doneReason] : '-', OT(v.doneAt), OT(v.doneNote), OT(v.nextAt),
  v.local ? `L ${v.local.timeoutSeconds}` : '-', v.script ? `S ${B(v.script.waiting)}` : '-', stateTok(v.localState), stopTok(v.stop)].join(' ');

function shaped(fn, item, packet) {
  const out = fn(item);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : /\\ud[89a-f][0-9a-f]{2}/i.test(lair) ? 'KD-TN1' : 'KD-?', packet};
}
const runCase = run => shaped(LAIR.scheduleRunOf, run, 'r ' + runTok(run));
const viewCase = view => shaped(LAIR.scheduleOf, view, 's ' + viewTok(view));

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', '#', '**', '가', '😀', 'é', '\u0000', '\u001f',
  '\u007f', ' ', ' ', ' ', '　', '﻿', '{', '}'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'plain', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'x"\\\n', '😀', 'a'.repeat(199), 'a'.repeat(200), 'a'.repeat(201),
  '가'.repeat(200), '가'.repeat(201), '😀'.repeat(99), '😀'.repeat(100), 'a'.repeat(198) + '😀😀', 'a'.repeat(199) + '😀', 'a'.repeat(197) + '😀😀', word(int(8)), word(int(40)), word(int(260))]);
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const optU = () => (rnd() < 0.5 ? undefined : text());
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991, 1234567890123]);
const ts = () => pick(['2026-12-10T03:04:05.000Z', '', 't😀', '2026-12-10T03:04']);
const WIRE_KEYS = ['wireWork.schedule.failed', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined, 'a'.repeat(150)];
const wireValue = () => {
  const r = rnd();
  if (r < 0.25) return undefined;
  if (r < 0.32) return pick([null, 'k', 3, ['k'], {args: {}}, {key: 5}, {key: 'k', args: null}, {key: 'k', args: ['x']}, {key: 'k', args: 'x'}]);
  const v = {key: pick(WIRE_KEYS)};
  if (rnd() < 0.65) {
    const args = {};
    for (let i = 0, n = int(4); i < n; i++) args[pick(['n', 'path', '2', '0', 'b"', '😀', 'x' + i])] = pick(ARG_VALUES);
    v.args = args;
  }
  if (rnd() < 0.1) v.extra = 'dropped';
  return v;
};
const GH = Object.keys(GHEVENT);
const start = () => pick([{kind: 'auto'}, {mode: 'x', n: 3, label: '😀"\\'}, {a: {b: [1, 2, {c: null}]}, d: 'é\n'}, {}, {k: 1e21, z: -0}]);
const event = () => {
  const e = {kind: pick(GH), repo: 'github.com/o/r', key: 'k', number: count(), title: text(), url: 'u', at: ts()};
  if (rnd() < 0.4) e.ready = true;
  if (rnd() < 0.5) e.label = optU();
  if (e.label === undefined) delete e.label;
  return e;
};
const run = () => {
  const r = {id: 'r', due: 'd', at: ts(), trigger: pick(Object.keys(TRIGGER)), phase: pick(Object.keys(PHASE))};
  if (rnd() < 0.3) r.start = start();
  if (rnd() < 0.3) r.skip = pick(Object.keys(SKIP));
  if (rnd() < 0.5) r.sessionId = pick(['s1', '', 's😀"']);
  if (rnd() < 0.5) r.turnId = pick(['t1', '', 't😀']);
  if (rnd() < 0.3) r.count = count();
  if (rnd() < 0.4) r.event = event();
  if (rnd() < 0.2) r.errorCode = pick(Object.keys(GHERR));
  if (rnd() < 0.5) r.precheckFail = pick(Object.keys(PREFAIL));
  if (rnd() < 0.5) r.error = text();
  if (rnd() < 0.5) r.errorTail = text();
  if (rnd() < 0.55) r.errorI18n = wireValue();
  return r;
};
const repeat = () => {
  switch (int(7)) {
    case 0: return {kind: 'once', at: pick(['2026-12-10T03:04', '', 't😀'])};
    case 1: return {kind: 'hourly', minute: pick([0, 5, 59])};
    case 2: return {kind: 'daily', time: pick(['09:00', '', '😀'])};
    case 3: return {kind: 'weekdays', time: pick(['09:00', ''])};
    case 4: return {kind: 'weekly', day: int(7), time: pick(['09:00', '', 'a"b'])};
    case 5: {
      const g = {kind: 'github', event: pick(GH)};
      if (rnd() < 0.5) g.branch = pick(['main', '', 'feat/😀']);
      if (rnd() < 0.6) g.labels = Array.from({length: int(4)}, () => pick(['bug', '', 'p1 "x"', '가']));
      if (rnd() < 0.2) { g.authors = ['a']; g.drafts = true; g.anyone = true; }
      return g;
    }
    default: return {kind: 'every', seconds: pick([1, 60, 86400])};
  }
};
const view = () => {
  const v = {id: pick(['s1', '', 'sch-😀"']), name: text(), prompt: text(), repeat: repeat(), engine: pick(['claude', 'codex', '']), model: pick(['opus', '', 'm"']),
    projectPath: pick(['/Users/me/proj', '', '/a b/ü']), runs: Array.from({length: int(4)}, run)};
  if (rnd() < 0.7) v.paused = rnd() < 0.5;
  if (rnd() < 0.7) v.done = rnd() < 0.5;
  if (rnd() < 0.7) v.running = rnd() < 0.5;
  if (rnd() < 0.7) v.startedRuns = count();
  if (rnd() < 0.5) v.fakeFailureUnseen = rnd() < 0.5;
  if (rnd() < 0.4) v.fakePicked = {event: {key: pick(['pr:o/r#1', '']), number: count(), title: text(), at: ts()}, pending: rnd() < 0.5};
  if (rnd() < 0.3) v.engineAny = pick([null, {tier: 'small'}, {tier: ''}, {tier: 'x"😀'}]);
  if (rnd() < 0.4) v.account = rnd() < 0.2 ? null : pick(['acc', '', 'a😀']);
  if (rnd() < 0.4) v.startFallback = pick([true, false, null]);
  if (rnd() < 0.4) v.doneReason = pick(Object.keys(DONE));
  for (const k of ['doneAt', 'doneNote', 'nextAt']) if (rnd() < 0.4) v[k] = rnd() < 0.15 ? null : text();
  if (rnd() < 0.3) v.local = {set: true, timeoutSeconds: pick([1, 60, 3600])};
  if (rnd() < 0.3) v.script = pick([{set: true}, {set: true, waiting: true}, {set: true, on: 'webhook'}]);
  if (rnd() < 0.4) {
    v.localState = {running: rnd() < 0.5, gapCount: count()};
    if (rnd() < 0.6) v.localState.lastAt = optU();
    if (rnd() < 0.5) v.localState.lastResult = pick(Object.keys(AUTO));
    if (rnd() < 0.4) v.localState.lastGap = {from: ts(), to: ts(), cause: pick(Object.keys(CAUSE))};
    if (v.localState.lastAt === undefined) delete v.localState.lastAt;
  }
  if (rnd() < 0.4) {
    v.stop = {};
    if (rnd() < 0.5) v.stop.maxRuns = pick([0, 1, 999]);
    if (rnd() < 0.5) v.stop.until = rnd() < 0.2 ? null : pick(['2026-12-31T00:00:00+09:00', '']);
    if (rnd() < 0.5) v.stop.when = rnd() < 0.2 ? null : text();
  }
  return v;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries: run ----
const r0 = {id: 'r', due: 'd', at: 'a', trigger: 'time', phase: 'starting'};
for (const phase of Object.keys(PHASE)) for (const trigger of Object.keys(TRIGGER)) emit(runCase({...r0, phase, trigger}));
for (const phase of Object.keys(PHASE)) for (const extra of [{sessionId: 's', turnId: 't'}, {sessionId: '', turnId: 't'}, {sessionId: 's'}, {turnId: 't'}, {sessionId: 's', turnId: ''},
  {sessionId: '', turnId: ''}, {count: 0}, {count: 3}, {skip: 'too-old'}, {errorCode: 'no-git'}, {start: {kind: 'x'}}, {start: {}}, {start: null}, {event: undefined}])
  emit(runCase({...r0, phase, ...extra}));
for (const kind of GH) for (const ready of [undefined, true]) for (const label of [undefined, '', 'bug', 'a'.repeat(300)]) for (const title of ['', 't', 'x'.repeat(200), 'x'.repeat(201)])
  emit(runCase({...r0, phase: 'started', event: {kind, repo: 'r', key: 'k', number: 7, title, url: 'u', at: 'a', ready, label}}));
for (const code of Object.keys(GHERR)) emit(runCase({...r0, phase: 'failed', errorCode: code}));
for (const phase of Object.keys(PHASE)) for (const precheckFail of [undefined, ...Object.keys(PREFAIL)]) for (const error of [undefined, '', 'e', 'e'.repeat(200), 'e'.repeat(201), 'e'.repeat(198) + '😀'])
  for (const errorTail of [undefined, '', 'tail', 't'.repeat(250)]) for (const errorI18n of [undefined, {key: 'k'}, {key: 'k', args: {a: 1}}, {key: ''}, {key: 'k', args: {a: NaN}}])
    emit(runCase({...r0, phase, precheckFail, error, errorTail, errorI18n}));
// cut inside the precheck reason (ko / en reason + one space + tail): a surrogate pair at the 199 / 200 mark (KD-TN1)
for (let n = 120; n <= 205; n++) {
  emit(runCase({...r0, phase: 'failed', precheckFail: 'exit', error: 'e'.repeat(n), errorTail: 't'.repeat(Math.max(1, 210 - n)), errorI18n: {key: 'k'}}));
  emit(runCase({...r0, phase: 'failed', precheckFail: 'exit', error: 'e', errorTail: '😀'.repeat(60) + 'x'.repeat(n - 120), errorI18n: {key: 'k', args: {p: '😀'.repeat(20)}}}));
  emit(runCase({...r0, phase: 'failed', error: 'e'.repeat(n - 6) + '😀😀', errorI18n: {key: 'k'}}));
}
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null}, {key: 'k', args: {}}, {key: 'k', args: []},
  {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}}, {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: null}},
  {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {a: -0}}, {key: 'k', args: {a: 1e21}}, {key: 'k', extra: 1}, {key: 'a'.repeat(200)},
  {key: 'a'.repeat(201)}, {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'}, {key: '"\\\n\u0001'}]) {
  emit(runCase({...r0, phase: 'failed', error: 'e', errorI18n: v}));
  emit(runCase({...r0, phase: 'failed', error: '', errorI18n: v}));
  emit(runCase({...r0, phase: 'failed', precheckFail: 'exit', error: 'e', errorTail: 'tail', errorI18n: v}));
  emit(runCase({...r0, phase: 'failed', precheckFail: 'timeout', errorTail: 'tail', errorI18n: v}));
  emit(runCase({...r0, phase: 'skipped', error: 'e', errorI18n: v}));
}
// ---- fixed boundaries: view ----
const v0 = {id: 'i', name: 'n', prompt: 'p', repeat: {kind: 'once', at: 'a'}, engine: 'e', model: 'm', projectPath: '/p', runs: []};
for (const rep of [{kind: 'once', at: '2026-12-10T03:04'}, {kind: 'hourly', minute: 0}, {kind: 'daily', time: '09:00'}, {kind: 'weekdays', time: '09:00'},
  {kind: 'weekly', day: 0, time: '09:00'}, {kind: 'weekly', day: 6, time: ''}, {kind: 'every', seconds: 60}, {kind: 'github', event: 'pr-opened'},
  {kind: 'github', event: 'checks-failed', branch: ''}, {kind: 'github', event: 'issue-labeled', labels: []}, {kind: 'github', event: 'issue-labeled', labels: ['a', '', '😀"']},
  {kind: 'github', event: 'pr-opened', branch: 'main', labels: ['x'], authors: ['u'], drafts: true, anyone: true}])
  emit(viewCase({...v0, repeat: rep}));
for (let n = 195; n <= 205; n++) for (const k of ['name', 'prompt']) {
  emit(viewCase({...v0, [k]: 'x'.repeat(n)}));
  emit(viewCase({...v0, [k]: 'x'.repeat(n - 2) + '😀'}));
  emit(viewCase({...v0, [k]: 'x'.repeat(n - 1) + '😀'}));
  emit(viewCase({...v0, [k]: '가'.repeat(n)}));
  emit(viewCase({...v0, [k]: 'x'.repeat(n - 4) + '😀😀'}));
}
for (let n = 195; n <= 205; n++) emit(viewCase({...v0, fakePicked: {event: {key: 'k', number: 5, title: 't'.repeat(n - 4) + '😀😀', at: 'a'}, pending: true}}));
for (const extra of [{}, {paused: true}, {paused: false}, {paused: undefined}, {done: true}, {running: true}, {startedRuns: 0}, {startedRuns: 3}, {startedRuns: null},
  {fakeFailureUnseen: true}, {fakeFailureUnseen: false}, {fakePicked: {event: {key: 'k', number: 5, title: 't', at: 'a'}, pending: false}},
  {fakePicked: {event: {key: '', number: 0, title: '', at: ''}, pending: true}}, {engineAny: {tier: 'small'}}, {engineAny: null}, {engineAny: {tier: ''}},
  {account: ''}, {account: 'a'}, {account: null}, {startFallback: true}, {startFallback: false}, {startFallback: null}, {startFallback: undefined},
  {doneReason: 'once'}, {doneReason: 'count'}, {doneReason: 'until'}, {doneReason: 'condition'}, {doneAt: '', doneNote: '', nextAt: ''}, {doneAt: 'a', doneNote: 'n', nextAt: 'x'},
  {doneAt: null, doneNote: null, nextAt: null},
  {local: {set: true, timeoutSeconds: 60}}, {local: {set: true, timeoutSeconds: 1}}, {script: {set: true}}, {script: {set: true, waiting: true}},
  {script: {set: true, on: 'task', judgeWait: 'chat', actionRev: 3}},
  {localState: {running: true, gapCount: 0}}, {localState: {running: false, gapCount: 2, lastAt: '', lastResult: 'ok'}},
  {localState: {running: false, gapCount: 2, lastAt: 'x', lastResult: 'timeout', lastGap: {from: 'a', to: 'b', cause: 'sleep'}}},
  {localState: {running: false, gapCount: 1, lastResult: 'empty', lastGap: {from: '', to: '', cause: 'busy'}}},
  {localState: {running: true, gapCount: 1, lastResult: 'fail', lastGap: {from: 'a', to: 'b', cause: 'stall'}}},
  {localState: {running: true, gapCount: 1, lastGap: {from: 'a', to: 'b', cause: 'app-off'}}},
  {stop: {}}, {stop: {maxRuns: 0}}, {stop: {maxRuns: 5, until: 'u', when: 'w'}}, {stop: {until: ''}}, {stop: {when: ''}}, {stop: {until: null, when: null, maxRuns: undefined}},
  {stop: {when: 'w'}}, {stop: {until: 'u', when: ''}}])
  emit(viewCase({...v0, ...extra}));
for (const n of [0, 1, 2, 5, 20]) emit(viewCase({...v0, runs: Array.from({length: n}, (_, i) => ({...r0, id: 'r' + i, phase: ['starting', 'started', 'skipped', 'failed'][i % 4], at: 'a' + i}))}));
emit(viewCase({...v0, runs: [{...r0, phase: 'failed', precheckFail: 'exit', error: 'e', errorTail: 'tail', errorI18n: {key: 'k', args: {p: 'x'}}}, {...r0, phase: 'started', sessionId: 's', turnId: 't'}]}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) emit(rnd() < 0.4 ? runCase(run()) : viewCase(view()));
process.stdout.write(rows.join('\n') + '\n');
