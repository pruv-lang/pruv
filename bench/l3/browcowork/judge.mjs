// LMAP-FB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines at 67a8cfa4 (LMAP-O form: run.py checks every cut piece is a run of lines of the copy) with
// the types stripped: the tables of src/shared/schedule-lists.ts and src/shared/browser-origins.ts, the step limits of
// src/backend/browser-tools.ts:26-27, and from src/backend/browser-cowork.ts pushBrowserStep, siteRisks, cleanFiles,
// clip / ratio / size, cleanFill, handoffReasonLabel, grantable, currentSiteRisks, actionScope, the grant check of
// approveAction (237-239) and its risk cleaning (251-264). Three loads:
//  - lair: the lines as they are;
//  - spec: every UTF-16 `slice` cut drops a lone high surrogate it leaves at the end (KD-1) and `Math.round(` is
//    `Math.trunc(` (KD-2: the host passes integer sizes);
//  - half: only the KD-1 swaps (tells KD-1 from KD-2).
// Per case it prints `<spec answer>\t<lair answer>\t<KD tag or ->\t<harness line>`. The ports must equal spec.
// The harness line is the host prep: strings `x<UTF-8 hex>` (a non-string is ""), table strings as codes (-1 not in the
// table), numbers as `<kind> <value>` (kind 1 an integer number / a finite number truncated, the value clamped to i64).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const read = f => readFileSync(join(lair, f), 'utf8');
const lists = read('src/shared/schedule-lists.ts');
const origins = read('src/shared/browser-origins.ts');
const tools = read('src/backend/browser-tools.ts');
const cowork = read('src/backend/browser-cowork.ts');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what, pad = '') => cut(text, new RegExp(`^${pad}${start}[^]*?^${pad}\\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);
const run = (text, start, end, what) => cut(text, new RegExp(`^${start}[^]*?^${end}.*$`, 'm'), what);

const top = [
  line(lists, 'export const BROWSER_ACTION_RISKS = ', 'BROWSER_ACTION_RISKS'),
  line(lists, 'export const BROWSER_APPROVAL_OPS = ', 'BROWSER_APPROVAL_OPS'),
  line(origins, 'export const BROWSER_ALWAYS_ASK_RISKS', 'BROWSER_ALWAYS_ASK_RISKS'),
  line(origins, 'export const BROWSER_PROFILE_KINDS = ', 'BROWSER_PROFILE_KINDS'),
  line(origins, 'export const BROWSER_FILL_SECTIONS = ', 'BROWSER_FILL_SECTIONS'),
  line(origins, 'export const BROWSER_FILL_LIMITS = ', 'BROWSER_FILL_LIMITS'),
  run(tools, 'export const BROWSER_STEP_LIMIT = ', 'export const BROWSER_STEP_IMAGE_LIMIT = ', 'step limits'),
  block(cowork, 'export function pushBrowserStep\\(', 'pushBrowserStep'),
  block(cowork, 'function siteRisks\\(', 'siteRisks'),
  block(cowork, 'function cleanFiles\\(', 'cleanFiles'),
  run(cowork, 'const clip = ', 'const size = ', 'clip / ratio / size'),
  block(cowork, 'function cleanFill\\(', 'cleanFill'),
];
const inner = [
  block(cowork, 'function handoffReasonLabel\\(', 'handoffReasonLabel', '  '),
  line(cowork, '  const grantable = ', 'grantable'),
  block(cowork, 'function currentSiteRisks\\(', 'currentSiteRisks', '  '),
  block(cowork, 'function actionScope\\(', 'actionScope', '  '),
];
const grant = run(cowork, '    if \\(!grantable\\(action\\) \\|\\| typeof risk\\.token', '    \\}', 'grant check');
const clean = run(cowork, '    const risks = \\[\\.\\.\\.new Set\\(risk\\.risks', '    const remember = ', 'risk cleaning');
const pieces = [...top, ...inner, grant, clean];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

// Host glue (not Lair lines): the cowork factory around the inner pieces and a `core` wrapper that runs the grant check
// and the risk cleaning with the risk object and returns what approveAction puts on the card.
const body = [...top,
  'export function makeCowork(deps) {', ...inner,
  '  function core(action, risk, session, original = {}) {', grant, clean,
  '    return { result: "card", risks, origin, target, fill, destination, text, dialog, rect, files, remember };',
  '  }',
  '  return { handoffReasonLabel, currentSiteRisks, actionScope, core };',
  '}',
  'export { siteRisks, cleanFiles, clip, ratio, size, cleanFill };',
].join('\n');
/* eslint-disable no-extend-native */
String.prototype.dropHalf = function () {
  const last = this.charCodeAt(this.length - 1);
  return last >= 0xd800 && last <= 0xdbff ? this.slice(0, -1) : String(this);
};
/* eslint-enable no-extend-native */
const swap = (src, from, to, n) => {
  if (src.split(from).length !== n + 1) throw new Error(`judge: expected ${n} of ${from}`);
  return src.replaceAll(from, to);
};
const load = src => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(src)));
const halfBody = swap(swap(swap(body, 'value.slice(0, max) :', 'value.slice(0, max).dropHalf() :', 1),
  '.pop()?.slice(0, 200)', '.pop()?.slice(0, 200).dropHalf()', 1), '.slice(0, 80);', '.slice(0, 80).dropHalf();', 1);
const specBody = swap(halfBody, 'Math.round(', 'Math.trunc(', 2);
const L = await load(body);
const H = await load(halfBody);
const S = await load(specBody);
if (L.BROWSER_STEP_LIMIT !== 200 || L.BROWSER_STEP_IMAGE_LIMIT !== 60 || L.BROWSER_ALWAYS_ASK_RISKS.size !== 0
  || L.BROWSER_FILL_LIMITS.fields !== 30 || L.BROWSER_FILL_LIMITS.profiles !== 20) throw new Error('judge: constants');
const RISKS = L.BROWSER_ACTION_RISKS, OPS = L.BROWSER_APPROVAL_OPS, KINDS = L.BROWSER_PROFILE_KINDS, SECTIONS = L.BROWSER_FILL_SECTIONS;
const MODES = ['ask', 'site', 'allow'];
const PARTS = ['login', 'code', 'profile'];

// ---------------------------------------------------------------- host prep
const dec = v => (v === '__undefined' ? undefined : v === '__nan' ? NaN : v === '__inf' ? Infinity : v === '__ninf' ? -Infinity
  : Array.isArray(v) ? v.map(dec) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, dec(x)])) : v);
const hex = s => Buffer.from(s ?? '', 'utf8').toString('hex');
const x = v => 'x' + hex(typeof v === 'string' ? v : '');
const code = (table, v) => table.indexOf(v);
const MAX = 2n ** 63n - 1n, MIN = -(2n ** 63n);
const i64 = v => { const b = BigInt(v); return String(b > MAX ? MAX : b < MIN ? MIN : b); };
const intArg = v => (typeof v === 'number' && Number.isInteger(v) ? `1 ${i64(v)}` : '0 0');
const finArg = v => (typeof v === 'number' && Number.isFinite(v) ? `1 ${i64(Math.trunc(v))}` : '0 0');
const list = (vs, f) => [vs.length, ...vs.map(f)].join(' ');

const fillLine = f => {
  const ok = !!f && PARTS.includes(f.part);
  return [ok ? code(PARTS, f.part) : -1, ok && Array.isArray(f.kinds) ? 1 : 0,
    list(ok && Array.isArray(f.kinds) ? f.kinds : [], k => code(KINDS, k)),
    intArg(ok ? f.count : undefined), ok ? code(SECTIONS, f.section) : -1, intArg(ok ? f.index : undefined)].join(' ');
};
const fillAnswer = f => (f === undefined ? '-'
  : [code(PARTS, f.part), f.count, 'section' in f ? code(SECTIONS, f.section) : -1, 'index' in f ? f.index : -1,
    ...f.kinds.map(k => code(KINDS, k))].join(','));
const modesOf = c => Object.fromEntries(RISKS.map((r, i) => [r, c.modes[i]]));
const deps = c => ({ projectKey: cwd => 'k:' + cwd, riskModes: () => { if (!c.modesOk) throw new Error('read'); return modesOf(c); } });
const modesLine = c => c.modes.map(m => code(MODES, m)).join(' ');

// ---------------------------------------------------------------- S pushBrowserStep
function stepAnswer(m, c) {
  const record = { steps: c.images.map(i => (i ? { image: 'i' } : {})), ...(c.dropped === undefined ? {} : { stepsDropped: c.dropped }) };
  const r = m.pushBrowserStep(record, c.image ? { op: 'click', image: 'i' } : { op: 'click' });
  if (!r) return `0,${record.stepsDropped},0`;
  return `${r.n},${record.stepsDropped ?? 0},${r.image ? 1 : r.noImage === 'limit' ? 2 : 0}`;
}
const stepLine = c => `S ${c.dropped ?? 0} ${c.image ? 1 : 0} ${list(c.images, i => (i ? 1 : 0))}`;

// ---------------------------------------------------------------- A currentSiteRisks / actionScope
function scopeAnswer(m, c) {
  const cw = m.makeCowork(deps(c));
  const site = cw.currentSiteRisks(c.cwd, c.risks);
  const action = c.action ? { risks: c.risks, remember: c.remember } : undefined;
  const scope = cw.actionScope({ browserAction: action, cwd: c.cwd }, c.requested);
  return `${site.map(r => code(RISKS, r)).join(',')};${site.length > 0 ? 1 : 0};${scope === 'project' ? 1 : 0}`;
}
const scopeLine = c => [`A ${c.modesOk ? 1 : 0} ${c.requested === 'project' ? 1 : 0} ${c.action && c.remember ? 1 : 0} ${c.cwd ? 1 : 0}`,
  list(c.risks, r => code(RISKS, r)), modesLine(c)].join(' ');

// ---------------------------------------------------------------- F cleanFill
const fillCase = (m, c) => fillAnswer(m.cleanFill(c.fill));

// ---------------------------------------------------------------- G approveAction grant check + risk cleaning
function approveAnswer(m, c) {
  const cw = m.makeCowork(deps({ modesOk: true, modes: c.modes }));
  const r = cw.core({ op: c.aop }, c.risk, { projectPath: '/p' });
  if (r.result !== 'card') return 'R';
  const t = r.target ? `${hex(r.target.role)},${hex(r.target.name)}` : '-';
  const files = r.files ? r.files.map(f => `${hex(f.name)}:${f.size}`).join(',') : '-';
  return [r.risks.map(k => code(RISKS, k)).join(','), hex(r.origin), t, fillAnswer(r.fill), hex(r.destination), hex(r.text),
    hex(r.dialog), r.rect ? 1 : 0, files, r.remember ? 1 : 0].join(';');
}
function approveLine(c) {
  const k = c.risk;
  const t = k.target && typeof k.target === 'object' ? k.target : undefined;
  const rect = k.rect && typeof k.rect === 'object' ? k.rect : undefined;
  const files = Array.isArray(k.files) ? k.files : undefined;
  return ['G', code(OPS, c.aop), x(k.token), code(OPS, k.op), list(k.risks, r => code(RISKS, r)), modesLine(c), x(k.origin),
    k.target ? 1 : 0, x(t?.role), x(t?.name), x(k.destination), x(k.text), x(k.dialog), fillLine(k.fill),
    k.rect ? 1 : 0, ...['x', 'y', 'width', 'height'].map(f => (typeof rect?.[f] === 'number' && Number.isFinite(rect[f]) ? 1 : 0)),
    files ? 1 : 0, list(files ?? [], f => `${x(f?.name)} ${finArg(f?.size)}`)].join(' ');
}

// ---------------------------------------------------------------- Z size, L handoffReasonLabel
const sizeAnswer = (m, c) => String(m.size(c.v));
const labelAnswer = (m, c) => hex(m.makeCowork({}).handoffReasonLabel(c.s));

// ---------------------------------------------------------------- main
const A = {
  S: [stepAnswer, stepLine], A: [scopeAnswer, scopeLine],
  F: [fillCase, c => `F ${fillLine(c.fill)}`], G: [approveAnswer, approveLine],
  Z: [sizeAnswer, c => `Z ${finArg(c.v)}`], L: [labelAnswer, c => `L ${x(c.s)}`],
};
const out = [];
for (const raw of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const c = dec(raw);
  const [answer, harness] = A[c.k] ?? (() => { throw new Error('judge: case kind ' + c.k); })();
  const [s, l, h] = [answer(S, c), answer(L, c), answer(H, c)];
  let tag = '-';
  if (s !== l) tag = [h !== l ? 'KD-1' : '', s !== h ? 'KD-2' : ''].filter(Boolean).join('+');
  out.push(`${s}\t${l}\t${tag}\t${harness(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
