// LMAP-VV judge: Lair src/remote/phone-push.ts at ef6c8adb0 (PROGRESS_STATE, clip, progressOf, cleanLanguage) and
// src/remote/phone-contract.ts PUSH_LANGUAGES, exact line cuts run as Lair with host stubs.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The spec lane is the same cuts with the one change
// named below.
// Known differences:
//   KD-1  `PROGRESS_STATE[turn.status]` is a plain-object lookup, so an inherited Object prototype name (toString,
//         constructor, __proto__, valueOf, ...) finds a function or Object.prototype and gives a "progress" whose state is
//         that value; the port only knows the seven own keys and gives no progress (spec lane: an own-key lookup).
// Host scope (both lanes alike): `new Date().toISOString()` (the host passes `now`; stubbed to the packet's now), reading the
// turn (progressOpen: the packet carries each field), `activityDropped ?? 0` (the host passes 0 for a missing count; the
// count is an integer within 2^52), and `cleanLanguage`'s non-string values (the host passes "" for them; "" is not a
// language either).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join as pathJoin } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const PP = 'src/remote/phone-push.ts', PC = 'src/remote/phone-contract.ts', PIN = 'ef6c8adb0';
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const files = Object.fromEntries([PP, PC].map(f => [f, read(f).split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PP, 57, 'const PROGRESS_STATE: Readonly<Record<string, ProgressState>> = {'); expect(PP, 59, '};');
expect(PP, 74, 'function clip(text: string): string {');
expect(PP, 188, 'function progressOf(turn: ProgressTurn)'); expect(PP, 197, '}');
expect(PP, 252, 'function cleanLanguage(raw: unknown): PushLanguage | undefined {'); expect(PP, 254, '}');
expect(PC, 508, "export const PUSH_LANGUAGES = ['ko', 'en'] as const;");
const CUTS = [[PC, 508], [PP, 57, 59], [PP, 74], [PP, 188, 197], [PP, 252, 254]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

// ---- host stubs ----
let NOW = '';
class FakeDate { toISOString() { return NOW; } }
const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const LOOKUP = 'PROGRESS_STATE[turn.status]';
if (code.split(LOOKUP).length !== 2) throw new Error('state lookup cut changed');
const specCode = code.replace(LOOKUP, '(Object.hasOwn(PROGRESS_STATE, turn.status) ? PROGRESS_STATE[turn.status] : undefined)');
const EXPORTS = 'return {progressOf, cleanLanguage};';
const lane = c => new Function('Date', `${stripTypeScriptTypes(c)}\n${EXPORTS}`)(FakeDate);
const LAIR = lane(code), SPEC = lane(specCode);

// ---- packet / answer tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (typeof v === 'string' ? T(v) : '-');
const progressText = p => (p === null ? 'N'
  : `P ${String(p.state)} ${T(p.turnId)} ${T(p.startedAt)} ${T(p.updatedAt)} ${'steps' in p ? String(p.steps) : '-'} ${'step' in p ? T(p.step) : '-'}`);
const langText = v => (v === undefined ? '-' : String(v));

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const STATUSES = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'unknown', 'interrupted', 'idle', '', 'Running',
  'running ', 'complete', 'toString', '__proto__', 'constructor', 'valueOf', 'hasOwnProperty', 'stopped', 'done'];
const ACT = ['running', 'running', 'done', 'failed', '', 'Running', 'waiting'];
const CH = ['a', 'b', ' ', '\t', '\n', '가', 'é', '😀', 'z', ' ', '　', '﻿', ' ', '​', '\u0085', 'Z', '1'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const titleOf = () => pick([() => '', () => ' ', () => word(int(6)), () => word(int(120)), () => ' '.repeat(int(4)) + 'x'.repeat(78 + int(5)),
  () => '😀'.repeat(79 + int(3)), () => '  ' + word(int(90)) + '  ', () => '　﻿'])();
const DROPPED = [undefined, 0, 1, 7, -1, 2 ** 52, -(2 ** 52), 2 ** 52 - 3, 1000];

function progressCase(t, now) {
  NOW = now;
  const spec = progressText(SPEC.progressOf(t)), lair = progressText(LAIR.progressOf(t));
  const own = Object.hasOwn({running: 1, 'waiting-approval': 1, stopping: 1, completed: 1, failed: 1, unknown: 1, interrupted: 1}, t.status);
  const tag = !own && lair !== 'N' ? 'KD-1' : '-';
  const list = t.activity ?? [];
  const fields = [T(t.id), T(t.status), T(t.createdAt), OT(t.completedAt), B(t.activity !== undefined), String(t.activityDropped ?? 0), T(now),
    String(list.length), ...list.map(a => `${T(a.title)} ${T(a.status)}`)];
  return {spec, lair, tag, packet: `prog ${fields.join(' ')}`};
}
function langCase(raw) {
  const spec = langText(SPEC.cleanLanguage(raw)), lair = langText(LAIR.cleanLanguage(raw));
  return {spec, lair, tag: '-', packet: `lang ${T(typeof raw === 'string' ? raw : '')}`};
}
const randomTurn = () => {
  const has = rnd() < 0.8;
  const t = {id: pick(['t1', '', 'turn-' + word(int(12))]), status: pick(STATUSES), createdAt: pick(['2026-12-09T00:00:00.000Z', '', word(int(8))])};
  if (rnd() < 0.6) t.completedAt = pick(['2026-12-09T01:00:00.000Z', '', word(int(5))]);
  if (has) t.activity = Array.from({length: int(7)}, () => ({title: titleOf(), status: pick(ACT)}));
  const d = pick(DROPPED);
  if (d !== undefined) t.activityDropped = d;
  return t;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const NOWS = ['2026-12-09T05:00:00.000Z', ''];
// fixed boundaries first
for (const status of STATUSES) for (const completedAt of [undefined, '', 'c-at']) for (const now of NOWS) {
  emit(progressCase({id: 'id', status, createdAt: 'made', ...(completedAt === undefined ? {} : {completedAt})}, now));
  emit(progressCase({id: 'id', status, createdAt: 'made', ...(completedAt === undefined ? {} : {completedAt}), activity: []}, now));
}
const A = (title, status) => ({title, status});
const lists = [
  [A('one', 'done')], [A('', 'done')], [A('one', 'running'), A('two', 'done')], [A('one', 'done'), A('two', 'running'), A('three', 'done')],
  [A('a', 'running'), A('b', 'running')], [A('', 'running'), A('last', 'done')], [A('   ', 'done')], [A(' 　x﻿ ', 'done')],
  [A('x'.repeat(80), 'done')], [A('x'.repeat(81), 'done')], [A('😀'.repeat(80), 'done')], [A('😀'.repeat(81), 'running')],
  [A('가'.repeat(100), 'running'), A('z', 'done')], [A('\u0085a\u0085', 'done')], [A('​zw​', 'done')], [A('a ', 'done')],
  [A('t', 'Running')], [A('t', 'running ')], [A(' ' + 'y'.repeat(79) + 'z ', 'done')],
];
for (const activity of lists) for (const status of ['running', 'completed', 'failed', 'interrupted'])
  for (const activityDropped of [undefined, 0, 3, -2, 2 ** 52, -(2 ** 52)])
    emit(progressCase({id: 'i', status, createdAt: 'c', completedAt: 'done-at', activity, ...(activityDropped === undefined ? {} : {activityDropped})}, NOWS[0]));
for (const raw of ['ko', 'en', '', 'KO', 'En', 'ko ', ' en', 'kor', 'fr', 'ja', 'k', 'e', 'en-US', 'ko\u0000', 1, null, undefined, true, ['ko'], {}])
  emit(langCase(raw));
for (let i = 0, total = Number(values.random); i < total; i++) {
  if (rnd() < 0.85) emit(progressCase(randomTurn(), pick(NOWS)));
  else emit(langCase(pick(['ko', 'en', '', word(int(3)), 'ko', 'en', 'de', 'EN'])));
}
process.stdout.write(rows.join('\n') + '\n');
