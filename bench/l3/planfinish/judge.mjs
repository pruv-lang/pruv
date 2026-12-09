// LMAP-WU judge: Lair src/backend/app-actions.ts at dc75b4738 (runPlan finish block 2617-2661, smallSummary 2670, completedSteps 2680, and the callees tx 282,
// clip 298, planDefaultTitle 1041), src/backend/app-action-create-session.ts 13, src/shared/i18n/wire.ts (wire 31-34, isWireText 39-46, render 161-173,
// wireLocal 182-184) and src/shared/i18n/wire-work.ts (the planAcceptedNote lines ko 379 / en 2789; the five planLine key lines ko 312-316 / en 2723-2727 are
// asserted). The exact line cuts are placed in one function that supplies the inputs `runPlan` has at that point (`steps`, `live`, `outcomes`,
// `stopReason`, `failedAt`, `extra.givenTitle`, `planTitle`, `language`, `textLanguage`) and a capturing `note`; the spec lane is that function run as Lair.
// Rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". `f` rows: the object of every finish value; `s` rows: summaryIn(said) text;
// `m` rows: smallSummary (true / false). Host scope (both lanes alike): the step loop, `note` itself, `host.refresh`, the rows / answer build after 2662.
// The spec lane is the well-formed (toWellFormed) text; a cut inside a surrogate pair (the 300-unit `detail` clip) is KD-TN1 (Lair keeps a lone
// surrogate, UTF-8 text writes U+FFFD).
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
const AA = 'src/backend/app-actions.ts', WT = 'src/shared/i18n/wire.ts', WW = 'src/shared/i18n/wire-work.ts', CS = 'src/backend/app-action-create-session.ts', PIN = 'dc75b4738';
const SHA = {
  [AA]: '876a3fc923b2328fb6f0ec28c1855c4a3e2ef0cc1e771fb82022c6fab3973057',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
  [WW]: '1b77778446f9ec22967753e7d62b19bae0a3f58af7c403f29d2a5ea3608188cc',
  [CS]: 'a4567a1006273e1935e9d91905bd7fd37f2d195c113c3a73d8066b118f84e37e',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([AA, WT, WW, CS].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(AA, 282, 'const tx = (language: EngineLanguage, ko: string, en: string): string =>');
expect(AA, 298, 'const clip = (value: string, max: number): string =>');
expect(AA, 1041, 'const planDefaultTitle = (language: EngineLanguage): string =>');
expect(AA, 2617, '// ---- 마무리 ----');
expect(AA, 2618, 'for (let index = 0; index < live.steps.length; index += 1) {'); expect(AA, 2620, '}');
expect(AA, 2621, 'const doneCount ='); expect(AA, 2627, 'const acceptedCount =');
expect(AA, 2628, 'const summaryIn = (said: EngineLanguage): string => {'); expect(AA, 2637, '};');
expect(AA, 2638, 'const summary = summaryIn(language);'); expect(AA, 2640, 'live.summary = clip(shownSummary, 500);');
expect(AA, 2641, 'if (cardShown) this.host.refresh(session, turn);');
expect(AA, 2643, 'const overall: AppActionOutcome = allOk'); expect(AA, 2645, "'unknown' : 'partial';");
expect(AA, 2646, 'const auto = !cardShown;');
expect(AA, 2647, 'const names ='); expect(AA, 2648, 'const namesEn =');
expect(AA, 2650, 'const planEffect: AppActionDisplayEffect ='); expect(AA, 2652, 'const titleArgs ='); expect(AA, 2658, 'wireWork.appAction.planLineStopped');
expect(AA, 2659, 'const planLineText ='); expect(AA, 2661, "note('plan', planLineText");
expect(AA, 2670, 'const smallSummary ='); expect(AA, 2680, 'const completedSteps =');
expect(CS, 13, "export const CREATE_SESSION = 'request.create-session';");
expect(WT, 31, 'export function wire<Key extends WireKey>'); expect(WT, 34, '}');
expect(WT, 39, 'export function isWireText('); expect(WT, 46, '}');
expect(WT, 161, 'function render(language: UiLanguage, value: unknown)'); expect(WT, 173, '}');
expect(WT, 182, 'export function wireLocal('); expect(WT, 184, '}');
const KEYS = ['planLineAll', 'planLineAllSkipped', 'planLineUser', 'planLineAborted', 'planLineStopped'];
KEYS.forEach((k, i) => { expect(WW, 312 + i, `'wireWork.appAction.${k}':`); expect(WW, 2723 + i, `'wireWork.appAction.${k}':`); });
expect(WW, 379, "'wireWork.appAction.planAcceptedNote': '"); expect(WW, 2789, "'wireWork.appAction.planAcceptedNote': '");
const CUTS = [[AA, 282, 282], [AA, 298, 298], [AA, 1041, 1041], [CS, 13, 13], [WT, 31, 34], [WT, 39, 46], [WT, 161, 173], [WT, 182, 184],
  [AA, 2618, 2620], [AA, 2621, 2627], [AA, 2628, 2637], [AA, 2638, 2640], [AA, 2643, 2645], [AA, 2646, 2646], [AA, 2647, 2648], [AA, 2650, 2650],
  [AA, 2652, 2659], [AA, 2661, 2661], [AA, 2670, 2670], [AA, 2680, 2680], [WW, 379, 379], [WW, 2789, 2789]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const strip = text => stripTypeScriptTypes(text.replace(/^export /gm, ''));
const C = (f, a, b) => cut(f, a, b);
// The `ko` / `en` tables hold the planAcceptedNote line; `t.has` is a key lookup; `argsOf` is the identity for a key without legacy args.
const prelude = strip([C(WT, 31, 34), C(WT, 39, 46), C(WT, 161, 173), C(WT, 182, 184)].join('\n'));
const tables = `const ko = {${C(WW, 379, 379)}}; const en = {${C(WW, 2789, 2789)}};
const t = {has: key => Object.prototype.hasOwnProperty.call(ko, key)}; const argsOf = value => value.args ?? {}; const uiLanguage = () => 'ko';`;
const helpers = strip([C(AA, 282, 282), C(AA, 298, 298), C(AA, 1041, 1041), C(CS, 13, 13)].join('\n'));
const body = [C(AA, 2618, 2620), C(AA, 2621, 2627)].join('\n');
const FINISH = new Function(`${tables}\n${helpers}\n${stripTypeScriptTypes(prelude)}
return (steps, outcomes, stopReason, failedAt, extra, planTitle, language, textLanguage) => {
  const live = {steps: steps.map(s => ({status: s.status})), state: '', summary: ''};
  const cardShown = true;
  let noted;
  const note = (...args) => { noted = args; };
  ${strip([body, C(AA, 2628, 2637), C(AA, 2638, 2640), C(AA, 2643, 2645), C(AA, 2646, 2646), C(AA, 2647, 2648), C(AA, 2650, 2650), C(AA, 2652, 2659), C(AA, 2661, 2661), C(AA, 2680, 2680)].join('\n'))}
  return {statuses: live.steps.map(c => c.status), doneCount, skippedCount, acceptedCount, allOk, state: live.state, ...(failedStep ? {failedStep} : {}), summary, shownSummary,
    liveSummary: live.summary, overall, effect: noted[5].effect, planLine: noted[5].detailI18n, planLineText: noted[1], detail: noted[5].detail, completedSteps};
};`)();
const SUMMARY = new Function(`${tables}\n${helpers}\n${stripTypeScriptTypes(prelude)}
return (c, said) => {
  const {total, doneCount, skippedCount, acceptedCount, stopReason, failedStep} = c;
  const allOk = !stopReason && failedStep === undefined;
  ${strip(C(AA, 2628, 2637))}
  return summaryIn(said);
};`)();
const SMALL = new Function(`${helpers}
return (action, hasFollow, total, hasResult) => {
  const steps = [{follow: hasFollow ? {} : undefined}], index = 0, outcome = hasResult ? {result: 1} : undefined;
  ${strip(C(AA, 2670, 2670))}
  return smallSummary;
};`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const OO = v => (v === undefined ? '-' : v);
function shaped(out, packet) {
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-TN1', packet};
}
const plain = (text, packet) => ({spec: text.toWellFormed(), lair: text, tag: text === text.toWellFormed() ? '-' : 'KD-TN1', packet});
const finishCase = (input) => {
  const {steps, stopReason, failedAt, givenTitle, planTitle, language, textLanguage} = input;
  const outcomes = steps.map(s => s.outcome === undefined ? undefined : {outcome: s.outcome});
  const out = FINISH(steps, outcomes, stopReason, failedAt, {givenTitle}, planTitle, language, textLanguage);
  const stepTok = s => [s.status, OO(s.outcome), T(s.titleKo), T(s.titleEn), T(s.title), s.effect].join(' ');
  return shaped(out, `f ${steps.length}${steps.map(s => ' ' + stepTok(s)).join('')} ${OO(stopReason)} ${failedAt >= 0 ? failedAt : '-'} ${givenTitle ? 1 : 0} ${T(planTitle)} ${language} ${textLanguage}`);
};
const summaryCase = (c, said) => plain(SUMMARY(c, said), `s ${c.total} ${c.doneCount} ${c.skippedCount} ${c.acceptedCount} ${OO(c.stopReason)} ${OO(c.failedStep)} ${said}`);
const smallCase = (action, hasFollow, total, hasResult) => ({spec: String(SMALL(action, hasFollow, total, hasResult)), lair: String(SMALL(action, hasFollow, total, hasResult)), tag: '-',
  packet: `m ${T(action)} ${hasFollow ? 1 : 0} ${total} ${hasResult ? 1 : 0}`});

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '\\', '/', '.', '-', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', ' ', ' ', ' ', '</', '{', '}', ','];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'a', '대화 만들기', 'x"y\\z\n', '😀', word(int(8)), word(int(40)), word(int(120))]);
// A text of exactly `n` UTF-16 units; `at` puts a 😀 (2 units) so that its two units straddle index `at`.
const exact = (n, at = -1) => {
  if (at >= 0 && at + 2 <= n) return pick(['a', '가']).repeat(at) + '😀' + pick(['b', '나']).repeat(n - at - 2);
  return pick(['a', '가', 'x"']).repeat(n).slice(0, n);
};
const STATUSES = ['pending', 'running', 'done', 'failed', 'skipped', 'not-run'];
const OUTCOMES = ['done', 'accepted', 'blocked', 'conflict', 'partial', 'failed', 'unknown'];
const EFFECTS = ['read', 'view', 'change'];
const LANGS = ['ko', 'en'];
const mkStep = () => ({status: pick(STATUSES), outcome: rnd() < 0.3 ? undefined : pick(OUTCOMES), titleKo: text(), titleEn: text(), title: text(), effect: rnd() < 0.5 ? 'read' : pick(EFFECTS)});
const mkInput = () => {
  const n = pick([0, 1, 2, 3, 3, 5, 12, 30, int(8)]);
  const steps = Array.from({length: n}, mkStep);
  const stopReason = pick([undefined, undefined, 'user', 'failure', 'failure', 'aborted']);
  const r = rnd();
  const failedAt = r < 0.4 ? -1 : r < 0.97 ? int(Math.max(1, n)) : n + int(3);
  const mode = rnd();
  if (mode < 0.35) for (const s of steps) s.status = pick(['done', 'done', 'done', 'skipped']);
  return {steps, stopReason: mode < 0.25 ? undefined : stopReason, failedAt: mode < 0.25 ? -1 : failedAt, givenTitle: rnd() < 0.5, planTitle: text(), language: pick(LANGS), textLanguage: pick(LANGS)};
};
// Tune a case so that `planLineText` lands around the 300-unit clip, with an emoji straddling the cut.
const tune = input => {
  const probe = (inp) => FINISH(inp.steps, inp.steps.map(s => s.outcome === undefined ? undefined : {outcome: s.outcome}), inp.stopReason, inp.failedAt,
    {givenTitle: inp.givenTitle}, inp.planTitle, inp.language, inp.textLanguage).planLineText;
  const allOk = probe(input) && !input.stopReason && input.failedAt < 0;
  const delta = int(6) - 3;
  if (allOk && input.steps.length) {
    const last = input.steps[input.steps.length - 1];
    last.title = '';
    const base = probe(input).length;
    if (base <= 300 + 3) last.title = exact(Math.max(0, 300 - base + delta), rnd() < 0.7 ? Math.max(0, 298 - base) : -1);
  } else {
    input.planTitle = '';
    const base = probe(input).length;
    if (base <= 303) input.planTitle = exact(Math.max(0, 300 - base + delta), rnd() < 0.7 ? Math.max(0, 298 - base) : -1);
  }
  return input;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// `s` and `m` rows: spec / lair are the text itself (the summary text, `true` / `false`).
const s0 = {status: 'done', titleKo: '하나', titleEn: 'one', title: '제목', effect: 'change'};
const base = {steps: [s0], stopReason: undefined, failedAt: -1, givenTitle: false, planTitle: '계획', language: 'ko', textLanguage: 'ko'};
// ---- fixed boundaries: summaries ----
for (const stopReason of [undefined, 'user', 'failure', 'aborted']) for (const failedStep of [undefined, 1, 7]) for (const accepted of [0, 1, 12]) for (const skipped of [0, 3]) for (const said of LANGS)
  emit(summaryCase({total: 5, doneCount: 2, skippedCount: skipped, acceptedCount: accepted, stopReason, failedStep}, said));
emit(summaryCase({total: 0, doneCount: 0, skippedCount: 0, acceptedCount: 0, stopReason: undefined, failedStep: undefined}, 'en'));
// ---- fixed boundaries: finish ----
emit(finishCase(base));
emit(finishCase({...base, steps: []}));
for (const effects of [['read'], ['read', 'read'], ['read', 'view'], ['view'], ['change'], ['read', 'change']]) emit(finishCase({...base, steps: effects.map(effect => ({...s0, effect}))}));
for (const status of STATUSES) emit(finishCase({...base, steps: [{...s0, status}, {...s0, status: 'done'}]}));
for (const givenTitle of [false, true]) for (const language of LANGS) for (const textLanguage of LANGS) {
  emit(finishCase({...base, givenTitle, language, textLanguage}));
  emit(finishCase({...base, givenTitle, language, textLanguage, steps: [s0, {...s0, status: 'skipped'}]}));
  for (const stopReason of ['user', 'aborted']) emit(finishCase({...base, givenTitle, language, textLanguage, stopReason, failedAt: -1, steps: [s0, {...s0, status: 'pending'}]}));
  emit(finishCase({...base, givenTitle, language, textLanguage, stopReason: 'failure', failedAt: 1, steps: [s0, {...s0, status: 'failed', outcome: 'failed'}, {...s0, status: 'pending'}]}));
}
// the overall verdict
for (const outcome of [...OUTCOMES, undefined]) {
  emit(finishCase({...base, stopReason: 'failure', failedAt: 0, steps: [{...s0, status: 'failed', outcome}]}));
  emit(finishCase({...base, stopReason: 'failure', failedAt: 1, steps: [s0, {...s0, status: 'failed', outcome}]}));
  emit(finishCase({...base, stopReason: 'failure', failedAt: 1, steps: [{...s0, outcome: 'accepted'}, {...s0, status: 'failed', outcome}, {...s0, status: 'pending'}]}));
  emit(finishCase({...base, stopReason: 'user', failedAt: 0, steps: [{...s0, status: 'failed', outcome}]}));
  emit(finishCase({...base, stopReason: undefined, failedAt: 0, steps: [{...s0, status: 'failed', outcome}]}));
}
emit(finishCase({...base, stopReason: 'failure', failedAt: 5, steps: [s0]}));
emit(finishCase({...base, stopReason: 'failure', failedAt: -1, steps: [s0]}));
emit(finishCase({...base, stopReason: 'user', failedAt: -1, steps: [{...s0, outcome: 'accepted'}, {...s0, outcome: 'accepted'}, {...s0, outcome: 'done'}]}));
emit(finishCase({...base, stopReason: undefined, failedAt: -1, steps: [{...s0, outcome: 'accepted'}], language: 'en', textLanguage: 'ko'}));
// ---- smallSummary ----
for (const action of ['request.send', 'request.stop', 'request.create-session', 'request.create-session ', 'request.sendx', 'Request.send', '', 'request.other'])
  for (const hasFollow of [false, true]) for (const total of [0, 1, 6, 7]) for (const hasResult of [false, true]) emit(smallCase(action, hasFollow, total, hasResult));
// ---- clip boundary of the activity detail ----
for (const n of [297, 298, 299, 300, 301, 302, 303]) {
  const probe = {...base, steps: [{...s0, title: ''}]};
  const len = FINISH(probe.steps, [undefined], undefined, -1, {givenTitle: false}, '계획', 'ko', 'ko').planLineText.length;
  emit(finishCase({...base, steps: [{...s0, title: exact(n - len)}]}));
  emit(finishCase({...base, steps: [{...s0, title: exact(n - len, 298 - len)}]}));
}
// A 3-byte char with lead byte 0xE0 (U+0800..U+0FFF) inside a clipped text: pins the width of lead byte 224.
for (const unit of ['\u0e01', '\u0800', 'a\u0e01']) for (const n of [298, 300, 301, 320]) {
  const probe = FINISH([{...s0, title: ''}], [undefined], undefined, -1, {givenTitle: false}, '계획', 'ko', 'ko').planLineText.length;
  emit(finishCase({...base, steps: [{...s0, title: unit.repeat(n)}]}));
  emit(finishCase({...base, steps: [{...s0, title: unit.repeat(Math.max(0, Math.ceil((n - probe) / unit.length)))}]}));
}
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.7) emit(finishCase(rnd() < 0.5 ? tune(mkInput()) : mkInput()));
  else if (r < 0.9) {
    const stopReason = pick([undefined, 'user', 'failure', 'aborted']);
    emit(summaryCase({total: int(50), doneCount: int(50), skippedCount: pick([0, 0, int(9)]), acceptedCount: pick([0, 0, int(40)]), stopReason, failedStep: pick([undefined, 1 + int(40)])}, pick(LANGS)));
  } else emit(smallCase(pick(['request.send', 'request.stop', 'request.create-session', 'request.x', text()]), rnd() < 0.5, int(10), rnd() < 0.5));
}
process.stdout.write(rows.join('\n') + '\n');
