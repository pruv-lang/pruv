// LMAP-WW judge: Lair src/backend/app-actions.ts at dc75b4738, exact line cuts run as Lair: CHAIN_PATH_MAX 230, tx 282, SAID.registerProject 287,
// clip 298, the claim trail 1574-1586, stepTitle 2340-2351, engineTitle 2380-2382 and the blocked-plan lines 2415-2417.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <fields>". `t` the stored trail of the claim lines, `s` the claim's
// sentFrom.sessionTitle, `p` stepTitle, `e` engineTitle, `b` blockedReasons (JSON of {reason, reasonEn} or null).
// Host scope (both lanes alike): the class maps `paths` / `chains` / `limits` (the packet carries the stored trail), appActionCardTitle (a
// fixed fake table of card titles per language), wireLocal (the problem's i18n text per language) and extra.redactPlan (identity).
// KD-clip: when a clip cut falls inside an astral pair JS keeps the lone high surrogate; the port drops the char. The spec lane
// is the same lines with `clip` cutting at a whole character; a row where spec differs from Lair carries the tag KD-clip.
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
const AA = 'src/backend/app-actions.ts', PIN = 'dc75b4738';
const SHA = {[AA]: '876a3fc923b2328fb6f0ec28c1855c4a3e2ef0cc1e771fb82022c6fab3973057'};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const text0 = read(AA);
const sha = createHash('sha256').update(text0).digest('hex');
if (sha !== SHA[AA]) throw new Error(`${AA} sha256 ${sha} is not the pinned ${SHA[AA]}`);
const lines = text0.split('\n');
const cut = (a, b = a) => lines.slice(a - 1, b).join('\n');
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`${AA}:${n} is not ${text}`); };
expect(228, 'const CHAIN_KEEP = 500;'); expect(230, 'const CHAIN_PATH_MAX = 8;');
expect(282, 'const tx = ('); expect(287, 'registerProject:');
expect(298, 'const clip = (value: string, max: number): string =>');
expect(1574, 'const names = this.paths.get(chainId) ??'); expect(1585, 'return { claim: { sentFrom: { via:'); expect(1586, '...(info.dupKey');
expect(2340, 'private stepTitle('); expect(2351, '  }');
expect(2380, 'const engineTitle = (step: PlanStep)'); expect(2382, 'step.titleEn;');
expect(2415, 'const problems = steps.flatMap('); expect(2416, 'const [blockedKo, blockedEn] ='); expect(2417, 'const blockedReasons = ');
const CUTS = [[228, 228], [230, 230], [282, 282], [287, 287], [298, 298], [1574, 1586], [2340, 2351], [2380, 2382], [2415, 2417]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [AA, cut(a, b)])));
  process.exit(0);
}

// The host's catalog (appActionCardTitle) is a fixed fake: a title per action name and language.
const TITLES = {
  'a.one': {ko: '하나', en: 'One'}, 'b.two': {ko: '둘 둘', en: 'Two two'}, 'request.worktree-merge': {ko: '작업트리 합치기 카드', en: 'Worktree merge card'},
  'request.add-project': {ko: '프로젝트 추가', en: 'Add project'}, 'c.long': {ko: '가'.repeat(59), en: 'x'.repeat(59)},
  'd.exact': {ko: '나'.repeat(60), en: 'y'.repeat(60)}, 'e.over': {ko: '다'.repeat(61), en: 'z'.repeat(61)},
  'f.astral': {ko: '가'.repeat(58) + '😀' + '라마', en: 'a'.repeat(58) + '😀' + 'bc'}, 'g.astral2': {ko: '가'.repeat(57) + '😀😀' + '라', en: 'a'.repeat(59) + '😀' + 'b'},
  'h.empty': {ko: '', en: ''},
};
const NAMES = Object.keys(TITLES);
const FAKE = `const TITLES = ${JSON.stringify(TITLES)};
const appActionCardTitle = (name, language) => TITLES[name][language];
const wireLocal = (i18n, problem, lang) => i18n[lang];`;
const build = clipLine => {
  const part = (a, b) => (a <= 298 && 298 <= b && a === b && clipLine ? clipLine : cut(a, b));
  const code = [
    FAKE, cut(228), cut(230), cut(282), `const SAID = {\n${cut(287)}\n};`, part(298, 298),
    `function claimOf(paths, from, session, info) {
  const chainId = 'c', chainCount = 1, turn = {id: 't'};
  const self = {paths, chains: new Map(), limits: new Map()};
  const out = (function () {
${cut(1574, 1586).replace(/^return /m, 'return ')}
  }).call(self);
  return {out, stored: self.paths.get(chainId)};
}`,
    `class K {\n${cut(2340, 2351)}\n  blockedOf(steps, extra) {\n${cut(2415, 2417)}\n    return blockedReasons;\n  }\n}`,
    `const engineOf = (step, textLanguage, language) => {\n${cut(2380, 2382)}\n  return engineTitle(step);\n};`,
  ].join('\n').replace(/^export /gm, '');
  return new Function(`${stripTypeScriptTypes(code)}\nconst k = new K();\nreturn {claimOf, stepTitle: (e, a, l) => k.stepTitle(e, a, l), blockedOf: (s, x) => k.blockedOf(s, x), engineOf};`)();
};
const LAIR = build(null);
const SPEC = build('const clip = (value, max) => { if (value.length <= max) return value; const cap = Math.max(0, max - 1); let out = ""; let units = 0; for (const ch of value) { if (units + ch.length > cap) break; out += ch; units += ch.length; } return out + "…"; };');

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const L = l => (l === 'ko' ? 'K' : 'E');
const MERGE = {merge: 'm', 'sync-base': 's', clean: 'c', recheck: 'r'};
const mergeOf = (name, action) => (name === 'request.worktree-merge' && Object.hasOwn(MERGE, action) ? MERGE[action] : '-');
const shaped = (spec, lair, packet) => {
  const a = JSON.stringify(spec), b = JSON.stringify(lair);
  return {spec: a === undefined ? '-' : a, lair: b === undefined ? '-' : b, tag: a === b ? '-' : 'KD-clip', packet};
};
const extra = {redactPlan: x => x};
const aiTitle = from => (from.via === 'ai' && from.sessionTitle ? from.sessionTitle : undefined);
const trailCase = (prev, from, session, targetTitle) => {
  const info = {targetTitle, root: 'r', targetId: 'tid'};
  const run = lane => lane.claimOf(prev === undefined ? new Map() : new Map([['c', [...prev]]]), from, session, info);
  const spec = run(SPEC), lair = run(LAIR);
  const pk = `${prev === undefined ? '-' : `P ${prev.length} ${prev.map(T).join(' ')}`.trim()} ${OT(aiTitle(from))} ${T(session.title)} ${T(session.id)} ${T(targetTitle)}`;
  return [shaped(spec.stored, lair.stored, `t ${pk}`), shaped(spec.out.claim.sentFrom.sessionTitle, lair.out.claim.sentFrom.sessionTitle, `s ${T(session.title)}`)];
};
const stepCase = (name, action, language) => {
  const e = {name}, a = action === undefined ? {} : {action};
  return shaped(SPEC.stepTitle(e, a, language), LAIR.stepTitle(e, a, language), `p ${T(TITLES[name][language])} ${mergeOf(name, action)} ${L(language)}`);
};
const engineCase = (step, textLanguage, language) => {
  const add = step.entry.name === 'request.add-project' && step.evidence !== undefined;
  return shaped(SPEC.engineOf(step, textLanguage, language), LAIR.engineOf(step, textLanguage, language),
    `e ${B(textLanguage === language)} ${B(add)} ${T(step.title)} ${T(step.titleKo)} ${T(step.titleEn)} ${L(language)}`);
};
const blockedCase = steps => {
  const spec = SPEC.blockedOf(steps, extra), lair = LAIR.blockedOf(steps, extra);
  const probs = steps.flatMap((s, i) => (s.problem ? [{n: i + 1, s}] : []));
  const tok = ({n, s}) => `${n} ${T(TITLES[s.entry.name].ko)} ${T(TITLES[s.entry.name].en)} ${mergeOf(s.entry.name, s.args.action)} ` +
    `${T(s.problemI18n ? s.problemI18n.ko : s.problem)} ${T(s.problemI18n ? s.problemI18n.en : s.problem)} ${B(!!s.problemI18n)}`;
  return shaped(spec, lair, `b ${probs.length} ${probs.map(tok).join(' ')}`.trim());
};

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '"', '/', '가', '나', '😀', '𝒜', 'é', ' ', '　', '﻿', ' ', '\t', '…'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
// A text of exactly `units` UTF-16 units whose astral char (when `at` is set) starts at unit `at`.
const unitsText = (units, at) => {
  let s = '';
  while (s.length < units) {
    if (at !== undefined && s.length === at && units - s.length >= 2) s += '😀';
    else s += pick(['a', '가', 'b', 'é']);
  }
  return s;
};
const SPACES = [' ', '\t', '\n', ' ', '　', '﻿', ' ', ' ', ' ', ' ', ' ', ' ', ' ', '᠎', '​', '\u0085'];
const lenText = () => {
  const n = pick([0, 1, 5, 58, 59, 60, 61, 62, 100, 118, 119, 120, 121, 122, 158, 159, 160, 161, 162, 298, 299, 300, 301, 302, 450]);
  const at = rnd() < 0.5 ? pick([n - 3, n - 2, n - 1, n - 4, 57, 58, 59, 60, 118, 119, 120, 158, 159, 160, 298, 299, 300].filter(x => x >= 0)) : undefined;
  return unitsText(n, at);
};
const text = () => pick([lenText(), lenText(), word(int(8)), word(int(70)), '', 'plain', '한국어 제목']);
const title = () => {
  const t = text();
  return rnd() < 0.3 ? pick(SPACES).repeat(int(3)) + t + pick(SPACES).repeat(int(3)) : rnd() < 0.1 ? pick(SPACES).repeat(1 + int(3)) : t;
};
const names = () => Array.from({length: int(10)}, text);

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const emitTrail = (prev, from, session, target) => { for (const c of trailCase(prev, from, session, target)) emit(c); };
const S = (t, id = 'sid') => ({title: t, id});
const AI = t => ({via: 'ai', ...(t === undefined ? {} : {sessionTitle: t})});
// ---- fixed boundaries ----
for (const prev of [undefined, [], ['a'], ['a', 'b', 'c'], Array.from({length: 7}, (_, i) => `n${i}`), Array.from({length: 8}, (_, i) => `n${i}`), Array.from({length: 9}, (_, i) => `n${i}`)])
  for (const [here, there] of [['h', 't'], ['h', 'h'], ['', 't'], ['t', 't'], ['x', '']])
    emitTrail(prev, AI(undefined), S(here), there);
emitTrail(undefined, AI('from ai'), S('h'), 't');
emitTrail(undefined, AI(''), S('h'), 't');
emitTrail(undefined, {via: 'user', sessionTitle: 'ignored'}, S('h'), 't');
emitTrail(['x'], AI('ai title'), S('h'), 't');
emitTrail(['h'], AI(undefined), S('h'), 't');
emitTrail(['h', 't'], AI(undefined), S('h'), 't');
emitTrail(['a', 'h'], AI(undefined), S('  h  '), 'h');
emitTrail(undefined, AI(undefined), S('   ', 'the-id'), 'the-id');
emitTrail(undefined, AI(undefined), S(' 　', 'id2'), 't');
emitTrail(undefined, AI(undefined), S('​', 'id3'), 't');
emitTrail(undefined, AI(undefined), S('', ''), '');
emitTrail(undefined, AI(undefined), S('﻿ x  '), 't');
for (const n of [58, 59, 60, 61, 62, 119, 120, 121])
  for (const at of [undefined, n - 3, n - 2, n - 1, 57, 58, 59, 118, 119, 120])
    if (at === undefined || at >= 0) emitTrail(undefined, AI(unitsText(n, at)), S(unitsText(n, at)), unitsText(n, at));
emitTrail([], AI('ai when empty'), S('h'), 't');
emitTrail(undefined, AI(undefined), S('x'.repeat(70), 'i'), 't');
for (const sp of ['\v', '\f', '\r', '\u2000', '\u200a', '\u202f', '\u205f', '\u1680', '\u00a0', '\u2028', '\u2029'])
  for (const id of ['the-id', 'y'.repeat(70)]) {
    emitTrail(undefined, AI(undefined), S(sp + 'h' + sp), 't');
    emitTrail(undefined, AI(undefined), S(sp, id), id);
  }
// step titles
for (const name of NAMES) for (const language of ['ko', 'en']) emit(stepCase(name, undefined, language));
for (const action of ['merge', 'sync-base', 'clean', 'recheck', 'other', '', undefined, 'toString'])
  for (const name of ['request.worktree-merge', 'a.one', 'c.long']) for (const language of ['ko', 'en']) emit(stepCase(name, action, language));
// engine titles
const step = (name, evidence) => ({entry: {name}, title: '카드 제목', titleKo: '한', titleEn: 'En', ...(evidence === undefined ? {} : {evidence})});
for (const name of ['request.add-project', 'a.one']) for (const evidence of [undefined, '', 'e', {x: 1}])
  for (const textLanguage of ['ko', 'en']) for (const language of ['ko', 'en']) emit(engineCase(step(name, evidence), textLanguage, language));
// blocked plans
const prob = (name, action, ko, en) => ({entry: {name}, args: action === undefined ? {} : {action}, problem: ko, ...(en === undefined ? {} : {problemI18n: {ko, en}})});
const fine = (name) => ({entry: {name}, args: {}});
emit(blockedCase([]));
emit(blockedCase([fine('a.one')]));
emit(blockedCase([prob('a.one', undefined, '문제', 'problem')]));
emit(blockedCase([prob('a.one', undefined, '문제')]));
emit(blockedCase([prob('a.one', undefined, '문제', 'problem'), prob('b.two', undefined, '둘째')]));
emit(blockedCase([fine('a.one'), prob('request.worktree-merge', 'merge', '합치기 막힘', 'merge blocked'), fine('b.two'), prob('request.worktree-merge', 'clean', '정리', 'clean')]));
emit(blockedCase(Array.from({length: 12}, (_, i) => prob(pick(NAMES), undefined, text(), text()))));
emit(blockedCase(Array.from({length: 3}, (_, i) => prob('d.exact', undefined, unitsText(160 + i - 1, 158 + i), unitsText(160 + i - 1, 158)))));
emit(blockedCase(Array.from({length: 10}, (_, i) => prob(pick(NAMES), 'x', unitsText(158 + i % 4, 157 + i % 3), unitsText(158 + i % 4, 157 + i % 3)))));
for (const n of [158, 159, 160, 161, 162]) for (const at of [undefined, n - 2, n - 1])
  emit(blockedCase([prob('d.exact', undefined, unitsText(n, at), unitsText(n, at))]));
// ---- random ----
const randTrail = () => {
  const from = pick([AI(undefined), AI(text()), AI(text()), {via: 'user', sessionTitle: text()}]);
  emitTrail(rnd() < 0.5 ? undefined : names(), from, S(title(), pick(['sid', '', text()])), text());
};
const randSteps = () => {
  const all = rnd() < 0.6;
  return Array.from({length: 1 + int(rnd() < 0.15 ? 40 : 8)}, () => {
    const name = pick(NAMES), action = pick(['merge', 'sync-base', 'clean', 'recheck', 'other', undefined]);
    if (rnd() < 0.35) return {entry: {name}, args: action === undefined ? {} : {action}};
    const ko = text(), en = text();
    return prob(name, action, ko, all || rnd() < 0.7 ? en : undefined);
  });
};
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.3) randTrail();
  else if (r < 0.45) emit(stepCase(pick(NAMES), pick(['merge', 'sync-base', 'clean', 'recheck', 'x', undefined]), pick(['ko', 'en'])));
  else if (r < 0.6) emit(engineCase({entry: {name: pick(['request.add-project', 'a.one'])}, title: text(), titleKo: text(), titleEn: text(),
    ...(rnd() < 0.5 ? {evidence: 'e'} : {})}, pick(['ko', 'en']), pick(['ko', 'en'])));
  else emit(blockedCase(randSteps()));
}
process.stdout.write(rows.join('\n') + '\n');
