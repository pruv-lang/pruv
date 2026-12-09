// LMAP-WX judge: Lair src/backend/app-actions.ts at dc75b4738 (prepareMergeStep 2699-2751, recheckStep 2753-2786, tx / SAID / clip 282-299) and
// src/shared/i18n/wire.ts (wire 31-34), exact line cuts run as Lair inside a fake class whose `host` answers the reads. Types are stripped with
// stripTypeScriptTypes; the Electron / node imports of app-actions.ts are never loaded.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>"; tag "-" or "KD-clip".
//   a  prepareMergeStep phase 1: the writes the host applies, one `key:value` token per written key, sorted (Proxy on step and step.args). Values: `~` undefined,
//      `s<hex>` string, `b0` / `b1`, `k<hex>` wire key. `basis`, `preview` are host and left out here.
//   l  prepareMergeStep phase 2: the `step.preview` lines with a count prefix, joined with U+0001 (the text lane; the redacted message / head are packet inputs).
//   c  recheckStep project branch: `G` | `K<skipped><U+0001><skippedEngine>` | `S<why name><U+0001><message><U+0001><shown>`.
//   w  recheckStep worktree branch: `G` | `E<head>` | `S...` (an `args.expectHead` write of undefined and no write are both `G`: the Go arm).
// KD-clip: Lair `clip` (120 UTF-16 units) and `.slice(0, 12)` keep a lone high surrogate when the cut falls inside an astral pair; the Pruv port drops the char.
// The spec lane swaps only those two cuts for a whole-char cut (every other character stays as Lair writes it).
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
const AA = 'src/backend/app-actions.ts', WT = 'src/shared/i18n/wire.ts', PIN = 'dc75b4738';
const SHA = {
  [AA]: '876a3fc923b2328fb6f0ec28c1855c4a3e2ef0cc1e771fb82022c6fab3973057',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([AA, WT].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(AA, 282, 'const tx = '); expect(AA, 284, 'const SAID = {'); expect(AA, 286, 'registeredMeantime:'); expect(AA, 298, 'const clip = '); expect(AA, 299, 'const isRecord');
expect(AA, 2699, 'private prepareMergeStep('); expect(AA, 2751, '  }'); expect(AA, 2759, 'const why = '); expect(AA, 2786, '  }');
expect(AA, 2753, '/**'); expect(AA, 2757, ' */'); expect(AA, 2758, 'private async recheckStep(');
expect(WT, 31, 'export function wire<'); expect(WT, 34, '}');
const CUTS = [[AA, 282, 299], [AA, 2699, 2786], [WT, 31, 34]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const wholeCut = `const cutUnits = (s, n) => { let out = '', u = 0; for (const ch of s) { const w = ch.length; if (u + w > n) break; out += ch; u += w; } return out; };`;
const build = spec => {
  let methods = cut(AA, 2699, 2786);
  let clipLine = cut(AA, 298, 298);
  if (spec) {
    if (methods.split('.slice(0, 12)').length !== 3) throw new Error('expected two .slice(0, 12)');
    methods = methods.replaceAll('redact(preview.head).slice(0, 12)', 'cutUnits(redact(preview.head), 12)');
    if (methods.includes('.slice(0, 12)')) throw new Error('a .slice(0, 12) was not swapped');
    clipLine = 'const clip = (value: string, max: number): string => value.length > max ? `${cutUnits(value, Math.max(0, max - 1))}…` : value;';
  }
  const code = `${wholeCut}\n${cut(AA, 282, 297)}\n${clipLine}\n${cut(WT, 31, 34).replace(/^export /, '')}\n`
    + `class Fake { constructor(host) { this.host = host; }\n${methods}\n}\n`;
  return new Function(`${stripTypeScriptTypes(code)}\nreturn Fake;`)();
};
const LAIR = build(false), SPEC = build(true);

// ---- canonical tokens ----
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const T = s => 'x' + hex(s);
const OT = v => (v === undefined || v === null ? '-' : T(v));
const B = v => (v ? '1' : '0');
const tokV = v => (v === undefined ? '~' : typeof v === 'string' ? 's' + hex(v) : typeof v === 'boolean' ? (v ? 'b1' : 'b0') : v && v.key !== undefined ? 'k' + hex(v.key) : (() => { throw new Error(`bad value ${JSON.stringify(v)}`); })());
const ACT = {merge: 'Merge', 'sync-base': 'SyncBase', clean: 'Clean', recheck: 'Recheck'};
const previewTok = p => (p ? ['P', OT(p.error), OT(p.errorI18n && p.errorI18n.key), T(p.base), T(p.head), p.files.length, p.dropped, p.dirty, p.behind, p.ahead, OT(p.sourceBranch), T(p.message)].join(' ') : '-');
const redact = text => text.replace(/sk-[A-Za-z0-9]+/g, '[redacted]');

// ---- Lair runs ----
const recordWrites = step => {
  const writes = new Map();
  const wrapped = (obj, prefix) => new Proxy(obj, {
    set(t, k, v) { if (k !== 'basis' && k !== 'preview') writes.set(prefix + String(k), tokV(v)); t[k] = v; return true; },
  });
  step.args = wrapped(step.args, 'args.');
  return [wrapped(step, ''), writes];
};
const mkStep = c => ({
  args: {...(c.method !== undefined ? {method: c.method} : {}), ...(c.hasMessage ? {message: c.message} : {}), ...(c.discard !== undefined ? {discard: c.discard} : {}),
    ...(c.deleteBranch !== undefined ? {deleteBranch: c.deleteBranch} : {})},
  mergeAction: c.action, problem: c.priorProblem, problemI18n: c.priorI18n === undefined ? undefined : {key: c.priorI18n},
});
const phase = (Cls, c) => {
  const [step, writes] = recordWrites(mkStep(c));
  new Cls({}).prepareMergeStep(step, c.basis, c.lang, c.lang, redact);
  return [step, writes];
};
const aCase = (c, kd) => {
  const row = Cls => {
    const [, writes] = phase(Cls, c);
    return [...writes].sort(([a], [b]) => (a < b ? -1 : 1)).map(([k, v]) => `${k}:${v}`).join('\n');
  };
  const lair = row(LAIR), spec = row(SPEC);
  return {spec, lair, tag: kd && spec !== lair ? 'KD-clip' : '-', packet: `a ${aTok(c)}`};
};
const methodTok = c => (c.method === undefined ? 'absent' : c.method === 'squash' ? 'squash' : c.method === 'merge' ? 'merge' : 'other');
const basisTok = b => (b ? ['B', OT(b.dir), OT(b.sourceRoot), OT(b.branch), OT(b.fingerprint), OT(b.problem), OT(b.problemI18n && b.problemI18n.key), previewTok(b.preview)].join(' ') : '-');
const aTok = c => [c.lang, ACT[c.action], OT(c.priorProblem), OT(c.priorI18n), methodTok(c), c.hasMessage && typeof c.message === 'string' ? T(c.message) : '-',
  B(c.discard === true), B(c.deleteBranch === true), basisTok(c.basis)].join(' ');

const lCase = c => {
  const run = Cls => {
    const [step] = phase(Cls, c);
    const redMessage = c.action === 'merge' && c.basis && c.basis.preview && !c.basis.preview.error ? redact(step.args.message) : '';
    return [step.preview, redMessage];
  };
  const [lines, redMessage] = run(LAIR);
  const [specLines] = run(SPEC);
  const p = c.basis.preview;
  const method = c.action === 'merge' && c.method === 'merge' ? 'Merge' : 'Squash';
  const packet = `l ${c.lang} ${ACT[c.action]} ${method} ${T(c.basis.dir ?? '')} ${OT(c.basis.sourceRoot)} ${previewTok(p)} ${T(redMessage)} ${T(p ? redact(p.head) : '')} ${B(c.discard === true)} ${B(c.deleteBranch === true)}`;
  const join = ls => `${ls.length}\u0001${ls.join('\u0001')}`;
  return {spec: join(specLines), lair: join(lines), tag: join(lines) !== join(specLines) ? 'KD-clip' : '-', packet};
};

class FakeHost {
  constructor(now, live) { this.now = now; this.live = live; }
  projectBasis() { return this.now; }
  async mergeLive() { return this.live; }
}
const cCase = c => {
  void whyOf;
  const run = async lang => {
    const step = {args: {path: 'p'}, evidence: c.evidence, mergeAction: undefined};
    const why = await new LAIR(new FakeHost(c.now)).recheckStep(step, c.lang, c.textLang, new Map(), new Map());
    return why ? `S${whyOf(why.message)}\u0001${why.message}\u0001${why.shown}` : step.skipped !== undefined ? `K${step.skipped}\u0001${step.skippedEngine}` : 'G';
  };
  return run().then(text => ({spec: text, lair: text, tag: '-',
    packet: `c ${c.lang} ${c.textLang} ${T(c.evidence)} ${c.now.path === undefined ? 'E' : `P ${T(c.now.path)} ${B(c.now.registered)}`}`}));
};
const WHY = {'폴더 경로가 카드와 달라져 멈췄습니다.': 'PathChanged', '작업트리를 찾지 못해 멈췄습니다.': 'NoWorktree', '작업트리의 HEAD 를 읽지 못해 멈췄습니다.': 'NoHead',
  '작업트리의 HEAD 가 카드에 보인 것과 달라져 멈췄습니다. 새로 요청하세요.': 'HeadMoved', '커밋 안 한 변경이 카드를 만든 뒤 바뀌어 멈췄습니다. 새로 요청하세요.': 'DirtyChanged'};
const WHY_EN = {'The folder path changed since the card; stopped.': 'PathChanged', 'The worktree was not found; stopped.': 'NoWorktree', 'The worktree HEAD could not be read; stopped.': 'NoHead',
  'The worktree HEAD differs from what the card showed; stopped. Request again.': 'HeadMoved', 'Uncommitted changes changed after the card was made; stopped. Request again.': 'DirtyChanged'};
const whyOf = message => WHY[message] ?? WHY_EN[message];
const wCase = async c => {
  const step = {args: {}, worktreeId: 'wt', mergeAction: c.action, expectFingerprint: c.fpInStep ? c.expectFp : undefined};
  const [rec, writes] = recordWrites(step);
  const heads = new Map(c.expectHead === undefined ? [] : [['wt', c.expectHead]]);
  const fps = new Map(!c.fpInStep && c.expectFp !== undefined ? [['wt', c.expectFp]] : []);
  const why = await new LAIR(new FakeHost(undefined, c.live)).recheckStep(rec, c.lang, c.textLang, heads, fps);
  let text = 'G';
  if (why) text = `S${whyOf(why.message)}\u0001${why.message}\u0001${why.shown}`;
  else if (writes.has('args.expectHead') && writes.get('args.expectHead') !== '~') text = 'E' + writes.get('args.expectHead');
  const fp = c.action === 'merge' ? c.expectFp : undefined;
  return {spec: text, lair: text, tag: '-',
    packet: `w ${c.lang} ${c.textLang} ${ACT[c.action]} ${OT(c.live.dir)} ${OT(c.live.head)} ${OT(c.live.fingerprint)} ${OT(c.expectHead)} ${OT(fp)}`};
};

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '\r', ' ', '　', '﻿', ' ', ' ', '᠎', '​', '·', '→', '"', "'", '/', '-', '한', '글', '😀', '🧪', 'é', '\u0085', 'sk-abc123'];
const text = (max = 12) => { let s = ''; for (let i = int(max + 1); i > 0; i--) s += pick(CH); return s; };
const plain = (max = 10) => { let s = ''; for (let i = int(max + 1); i > 0; i--) s += pick(['a', 'b', 'Z', '1', '/', '-', '한', '😀', 'é', ' ', '·']); return s; };
const maybe = (gen, p = 0.5) => (rnd() < p ? gen() : undefined);
const cnt = () => pick([0, 0, 1, 2, 3, 7, 12, 99, 1000, 123456]);
const lang = () => pick(['ko', 'en']);
const longText = () => {
  const n = pick([118, 119, 120, 121, 122, 3999, 4000, 4001, 4002, 5000]);
  const unit = pick(['a', '한', '😀', 'ab😀']);
  let s = '';
  while (s.length < n) s += unit;
  if (rnd() < 0.5) s = pick(['', ' ', '　', '\n']) + s + pick(['', ' ', '　', '﻿']);
  if (rnd() < 0.15) { const cs = Array.from(s); const at = int(cs.length + 1); s = cs.slice(0, at).join('') + '\0' + cs.slice(at).join(''); }
  return s;
};
const genPreview = () => (rnd() < 0.25 ? undefined : {
  error: pick([undefined, undefined, undefined, '', 'diff failed', '한 ' + plain()]), errorI18n: maybe(() => ({key: 'wireWork.' + plain(5).trim()}), 0.5),
  base: plain(), head: rnd() < 0.5 ? plain(20) : pick(['a'.repeat(11) + '😀' + 'b', 'a'.repeat(12), 'a'.repeat(13), '😀'.repeat(6), '😀'.repeat(7), 'sk-abc12345678901234567'])
    + plain(3),
  files: Array.from({length: pick([0, 1, 2, 5])}, () => 'f'), dropped: cnt(), dirty: cnt(), behind: cnt(), ahead: cnt(),
  sourceBranch: pick([undefined, undefined, '', 'feature/' + plain(5)]),
  message: rnd() < 0.5 ? plain() : pick([longText(), 'c'.repeat(119) + '😀' + 'd', 'sk-abc123 ' + plain(130)]),
});
const genBasis = () => (rnd() < 0.12 ? undefined : {
  dir: pick([undefined, '', '/w/' + plain(6)]), sourceRoot: pick([undefined, '', '/src/' + plain(6)]), branch: pick([undefined, '', 'feat/' + plain(4)]),
  fingerprint: maybe(plain, 0.5), problem: pick([undefined, undefined, undefined, '', 'basis problem ' + plain(4)]),
  problemI18n: maybe(() => ({key: 'wireWork.b' + plain(4).trim()}), 0.5), preview: genPreview(),
});
const genStep = () => {
  const method = pick([undefined, undefined, 'squash', 'merge', 'merge', null, 'rebase', 5, '']);
  const c = {
    lang: lang(), action: pick(['merge', 'merge', 'merge', 'sync-base', 'sync-base', 'clean', 'recheck']), method,
    hasMessage: rnd() < 0.7, message: rnd() < 0.1 ? 123 : rnd() < 0.5 ? plain(30) : pick([longText(), '  ' + plain(8) + ' ', '　', '']),
    priorProblem: pick([undefined, undefined, undefined, '', 'prior ' + plain(3)]), basis: genBasis(),
    discard: pick([undefined, true, false, 'yes']), deleteBranch: pick([undefined, true, false, 1]),
  };
  c.priorI18n = c.priorProblem === undefined ? undefined : maybe(() => 'wireWork.prior', 0.5);
  return c;
};

const cases = [];
const add = async make => { cases.push(await make); };
// boundaries first, then random rows
const base = (over = {}) => ({
  lang: 'ko', action: 'merge', method: undefined, hasMessage: false, message: undefined, priorProblem: undefined, priorI18n: undefined, discard: undefined, deleteBranch: undefined,
  basis: {dir: '/w/a', sourceRoot: '/s', branch: 'b', fingerprint: 'fp', problem: undefined, problemI18n: undefined,
    preview: {error: undefined, errorI18n: undefined, base: 'main', head: 'abc', files: [1, 2], dropped: 3, dirty: 0, behind: 1, ahead: 2, sourceBranch: 'src', message: 'msg'}}, ...over,
});
const withPreview = (over, basisOver = {}) => base({basis: {...base().basis, ...basisOver, preview: {...base().basis.preview, ...over}}});
const fixed = [];
for (const lang_ of ['ko', 'en']) {
  for (const action of ['merge', 'sync-base', 'clean', 'recheck']) {
    fixed.push(base({lang: lang_, action}), base({lang: lang_, action, basis: undefined}), base({lang: lang_, action, basis: {problem: 'bad', preview: undefined}}));
  }
  for (const method of ['merge', 'squash', null, 'x', '', 5]) fixed.push(base({lang: lang_, method}));
  for (const n of [3999, 4000, 4001]) for (const unit of ['a', '😀']) fixed.push(base({lang: lang_, hasMessage: true, message: unit.repeat(unit === 'a' ? n : n / 2 | 0)}));
  fixed.push(base({lang: lang_, hasMessage: true, message: 'a\0b'}), base({lang: lang_, hasMessage: true, message: ' 　﻿  '}), base({lang: lang_, hasMessage: true, message: '  hi \n'}));
  fixed.push(withPreview({error: ''}), withPreview({error: 'x'}), withPreview({dirty: 1}), withPreview({sourceBranch: ''}), withPreview({head: 'a'.repeat(11) + '😀' + 'b', message: 'c'.repeat(119) + '😀'}));
  fixed.push(base({priorProblem: ''}), base({priorProblem: '', basis: {...base().basis, preview: {...base().basis.preview, error: 'e'}}}), base({priorProblem: 'p', priorI18n: 'wireWork.p', basis: {...base().basis, problem: 'q'}}));
}
// Prior problem '' is defined but falsy: the method / length guards (`!step.problem`) and the preview guards (`=== undefined`) differ.
for (const lang_ of ['ko', 'en']) for (const action of ['merge', 'sync-base']) for (const priorProblem of ['', 'prior']) {
  fixed.push(base({lang: lang_, action, priorProblem, hasMessage: true, message: 'a'.repeat(4001)}), base({lang: lang_, action, priorProblem, method: 'rebase'}),
    base({lang: lang_, action, priorProblem, hasMessage: true, message: 'a'.repeat(4001), method: 'rebase'}),
    base({lang: lang_, action, priorProblem, basis: {...base().basis, problem: 'bad'}}), withPreview({error: 'e'}), base({lang: lang_, action, priorProblem, basis: {...base().basis, preview: {...base().basis.preview, error: 'e'}}}));
}
// Fixed cases random generators rarely make (GAPS LMAPWXWY-T1).
for (const lang_ of ['ko', 'en']) {
  // clean flags alone: with a basis, without one, and with a problem-only basis
  const flagValues = [undefined, true, false, 'yes', 1];
  for (const discard of flagValues) for (const deleteBranch of flagValues) {
    for (const over of [{}, {basis: undefined}, {basis: {problem: 'bad', preview: undefined}}]) fixed.push(base({lang: lang_, action: 'clean', discard, deleteBranch, ...over}));
  }
  // no listed files with a large dropped count, up to the largest exact total
  for (const [files, dropped] of [[[], 0], [[], 1], [[], 9007199254740991], [[1, 2], 9007199254740989]]) {
    for (const action of ['merge', 'sync-base']) fixed.push({...withPreview({files, dropped}), lang: lang_, action});
  }
  // the 4000-unit and NUL tests run on the trimmed message
  const full = 'a'.repeat(4000);
  const messages = [' ', '\t', '　', '﻿'].flatMap(w => [w + full, full + w, w + full + w, w + full + 'a' + w]);
  messages.push('a\0b', ' a\0', '\0a ', '\0', ' \0 ', ' \t　﻿ ');
  for (const message of messages) for (const over of [{}, {method: 'rebase'}, {priorProblem: ''}]) fixed.push(base({lang: lang_, hasMessage: true, message, ...over}));
}
// every text field with each control character, quote, backslash and line separator, one field at a time
const SPECIAL = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' '];
SPECIAL.forEach((ch, i) => {
  const lang_ = i % 2 ? 'en' : 'ko';
  const value = `a${ch}b`;
  fixed.push(base({lang: lang_, hasMessage: true, message: value}));
  for (const key of ['dir', 'sourceRoot', 'branch', 'fingerprint', 'problem']) fixed.push(base({lang: lang_, basis: {...base().basis, [key]: value}}));
  for (const key of ['base', 'head', 'sourceBranch', 'message', 'error']) fixed.push({...withPreview({[key]: value}), lang: lang_});
});
for (const c of fixed) {
  await add(aCase(c, true));
  if (c.basis) await add(lCase(c));
}
const NOWS = [{path: 'p'}, {path: 'q'}, {path: undefined}];
for (const lang_ of ['ko', 'en']) {
  for (const reg of [true, false]) for (const n of [{path: '/a', registered: reg}, {path: '/b', registered: reg}]) await add(cCase({lang: lang_, textLang: lang_ === 'ko' ? 'en' : 'ko', evidence: '/a', now: n}));
  await add(cCase({lang: lang_, textLang: lang_, evidence: '/a', now: {error: 'x'}}));
}
void NOWS;
const LIVES = [{dir: '/w', head: 'h1', fingerprint: 'f1'}, {dir: '', head: 'h1', fingerprint: 'f1'}, {dir: undefined, head: undefined, fingerprint: undefined}, {dir: '/w', head: '', fingerprint: 'f1'},
  {dir: '/w', head: undefined, fingerprint: undefined}, {dir: '/w', head: 'h2', fingerprint: 'f2'}, {dir: '/w', head: 'h1', fingerprint: undefined}];
for (const action of ['merge', 'sync-base', 'clean', 'recheck']) for (const live of LIVES) for (const expectHead of [undefined, '', 'h1']) for (const expectFp of [undefined, 'f1', '']) {
  await add(wCase({lang: 'ko', textLang: 'en', action, live, expectHead, expectFp, fpInStep: expectFp === 'f1'}));
}

const n = Number(values.random);
for (let i = 0; i < n; i++) {
  const r = rnd();
  const c = genStep();
  if (r < 0.4) await add(aCase(c, true));
  else if (r < 0.7) { if (c.basis) await add(lCase(c)); else await add(aCase(c, true)); }
  else if (r < 0.8) {
    const evidence = '/' + plain(6);
    await add(cCase({lang: lang(), textLang: lang(), evidence, now: pick([{path: evidence, registered: rnd() < 0.5}, {path: evidence + 'x', registered: rnd() < 0.5}, {error: 'e'}])}));
  } else {
    const live = {dir: pick([undefined, '', '/w']), head: pick([undefined, '', 'h1', 'h2']), fingerprint: pick([undefined, '', 'f1', 'f2'])};
    await add(wCase({lang: lang(), textLang: lang(), action: pick(['merge', 'merge', 'sync-base', 'clean', 'recheck']), live, expectHead: pick([undefined, '', 'h1', 'h2']),
      expectFp: pick([undefined, '', 'f1', 'f2']), fpInStep: rnd() < 0.5}));
  }
}
for (const c of cases) console.log(`${JSON.stringify(c.spec)}\t${JSON.stringify(c.lair)}\t${c.tag} ${c.packet}`);
