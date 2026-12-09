// LMAP-XA judge: Lair src/remote/phone-shapes.ts at dc75b4738, the whole `approvalOf` (759-768) and `approvalBaseOf` (834-955) with every function and
// constant they read (cut, firstLine, put, putI18n, status / plan tables and helpers, putAnsweredBy, appActionOf, the browser summary / parts, scrub),
// plus isWireText (src/shared/i18n/wire.ts), answeredSource (src/logic/answered-source.ts), BROWSER_ORIGIN_SCOPES (src/shared/schedule-lists.ts) and
// the browser.approval.* dictionary lines (src/shared/i18n/browser.ts), exact line cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet; the row
// answers JSON.stringify(approvalOf(item, language, structured, more)). Host scope (both lanes alike): `wireLocal` (the host puts the localized step
// problem / result into `problem` / `result`; here the fallback is used); the Approval walk (isWireText's typeof reads; elicitation / content travel as
// their JSON.stringify text; elicitation.message as its own text; answers in Object.keys order). The spec lane is the well-formed (toWellFormed) text;
// a cut inside a surrogate pair is KD-TN1 (Lair keeps a lone surrogate, UTF-8 text writes U+FFFD).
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', AS = 'src/logic/answered-source.ts';
const BT = 'src/shared/i18n/browser.ts', SL = 'src/shared/schedule-lists.ts', PIN = 'dc75b4738';
const SHA = {
  [PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
  [AS]: '9ede9b3a486ccb494e963665131e60a2959b83b3e96a07e80256dedb750edd4d',
  [BT]: '072f6309d691bf9723b27f11d3c4fd5f1a95abd960bd44583edae6f300d1df25',
  [SL]: '1f66cced9945e2129639db4b29095a2b66d5a55e70d94e77057f02e7c6a14874',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PS, WT, AS, BT, SL].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PS, 37, 'const cut = (text: string, max = 200)'); expect(PS, 39, 'export function firstLine('); expect(PS, 42, '}');
expect(PS, 68, 'const APPROVAL_STATUS:'); expect(PS, 71, 'const tx = '); expect(PS, 72, 'const APPROVAL_STATUS_EN:');
expect(PS, 74, 'const PLAN_STATE:'); expect(PS, 76, 'const PLAN_STEP_STATUS:'); expect(PS, 78, 'const PLAN_STEPS_MAX = 30;'); expect(PS, 79, 'const PLAN_STEP_LINE_MAX = 300;');
expect(PS, 84, 'function planStepLine('); expect(PS, 92, '}');
expect(PS, 94, 'const PLAN_PREVIEW_STEP_MAX = 600;'); expect(PS, 96, 'const PLAN_DETAILS_MAX = PLAN_STEPS_MAX * PLAN_STEP_LINE_MAX + 300;');
expect(PS, 101, 'const PLAN_PREVIEW_KEEP = '); expect(PS, 102, 'const previewLine = '); expect(PS, 107, 'const PLAN_KEEP_STEP = '); expect(PS, 108, 'const keepsLine = ');
expect(PS, 111, 'function planPreviewKeepSize('); expect(PS, 113, '}');
expect(PS, 120, 'const PHONE_COMMAND_MAX = 1500;'); expect(PS, 121, 'function phoneCommandText('); expect(PS, 136, '}');
expect(PS, 142, 'function planPreviewLines('); expect(PS, 158, '}');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 671, 'function putAnsweredBy(out: Json, item: Approval): void {'); expect(PS, 676, '}');
expect(PS, 682, 'const APP_ACTION_DETAILS_MAX = 2000;'); expect(PS, 683, 'const APP_ACTION_PREVIEW_LINE_MAX = 200;');
expect(PS, 684, 'function appActionOf('); expect(PS, 750, '}');
expect(PS, 759, 'export function approvalOf('); expect(PS, 768, '}');
expect(PS, 774, 'function browserSummaryOf('); expect(PS, 783, '}');
expect(PS, 786, 'function browserActionOf('); expect(PS, 802, '}');
expect(PS, 808, 'function browserApprovalOf('); expect(PS, 820, '}');
expect(PS, 834, 'function approvalBaseOf('); expect(PS, 955, '}');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
expect(AS, 4, "export const LEGACY_LOCAL_ANSWER ="); expect(AS, 13, 'export function answeredSource('); expect(AS, 18, '}');
const KO = [[5, 8], [18, 18], [20, 24], [26, 26]], EN = [[1055, 1058], [1068, 1068], [1070, 1074], [1076, 1076]];
const dict = ranges => ranges.map(([a, b]) => cut(BT, a, b)).join('\n');
const KEYS = ['browser.approval.status.pending', 'browser.approval.status.accepted', 'browser.approval.status.declined', 'browser.approval.status.expired',
  'browser.approval.origin.title', 'browser.approval.handoff.status.pending', 'browser.approval.handoff.status.accepted', 'browser.approval.handoff.status.declined',
  'browser.approval.handoff.status.agent', 'browser.approval.handoff.status.expired', 'browser.approval.handoff.noReason'];
const table = ranges => {
  const t = new Function(`return {${dict(ranges)}};`)();
  const keys = Object.keys(t);
  if (keys.length !== KEYS.length || keys.some((k, i) => k !== KEYS[i])) throw new Error(`browser.ts dictionary lines hold ${keys.join(',')}`);
  return t;
};
const KO_T = table(KO), EN_T = table(EN);
expect(SL, 27, "export const BROWSER_ORIGIN_SCOPES = ['once', 'project', 'project-all'] as const;");
const CODE = [[PS, 37, 37], [PS, 39, 42], [PS, 44, 46], [PS, 49, 52], [PS, 68, 68], [PS, 71, 72], [PS, 74, 79], [PS, 84, 92], [PS, 94, 94], [PS, 96, 96],
  [PS, 101, 102], [PS, 107, 108], [PS, 111, 113], [PS, 120, 136], [PS, 142, 158], [PS, 671, 676], [PS, 682, 750], [PS, 759, 768], [PS, 774, 783],
  [PS, 786, 802], [PS, 808, 820], [PS, 834, 955], [PS, 1185, 1185], [PS, 1191, 1213], [WT, 39, 46], [AS, 4, 4], [AS, 13, 18], [SL, 27, 27]];
const CUTS = [...CODE, ...KO.map(([a, b]) => [BT, a, b]), ...EN.map(([a, b]) => [BT, a, b])];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CODE.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const browserText = {in: (language, key) => (language === 'en' ? EN_T : KO_T)[key]};
const wireLocal = (i18n, fallback) => fallback;
const LAIR = new Function('browserText', 'wireLocal', `${stripTypeScriptTypes(code)}\nreturn {approvalOf};`)(browserText, wireLocal);
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k.toWellFormed(), wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OB = v => (v === undefined || v === null ? '-' : v ? '1' : '0');
const OJ = v => (v === undefined || v === null ? '-' : T(JSON.stringify(v)));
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
const pad = (list, tok) => `${list.length}${list.map(x => ' ' + tok(x)).join('')}`;
const stepTok = s => [T(s.action), T(s.title), OT(s.target), OB(s.irreversible), OT(s.problem), wireTok(s.problemI18n), s.status, OT(s.result), wireTok(s.resultI18n),
  pad(s.preview ?? [], T)].join(' ');
const planTok = p => (p ? ['P', T(p.id), T(p.title), p.state, OB(p.stopRequested), OT(p.summary), pad(p.steps, stepTok)].join(' ') : '-');
const chainTok = c => (c ? ['H', c.count, c.limit, c.extend, pad(c.path, T), OT(c.next)].join(' ') : '-');
const changeTok = c => (c ? ['C', T(c.from), T(c.to), OJ(c.fromI18n), OJ(c.toI18n)].join(' ') : '-');
const actTok = i => [T(i.action), T(i.title), i.targets ? 'G ' + pad(i.targets, T) : '-', changeTok(i.change), OT(i.undo), OJ(i.undoI18n), OB(i.irreversible), OB(i.external),
  OT(i.details), OJ(i.detailsI18n), planTok(i.plan), chainTok(i.chain)].join(' ');

const B = v => (v ? '1' : '0');
const OE = v => (v === undefined || v === null ? '-' : v);
const ON = v => (v === undefined || v === null ? '-' : String(v));
const pickRect = r => (r ? {x: r.x, y: r.y, width: r.width, height: r.height} : undefined);
const actionTok = a => (a
  ? ['B', pad(a.risks, x => x), a.op, T(a.origin), T(a.url), a.target ? `G ${T(a.target.role)} ${T(a.target.name)}` : '-', OT(a.destination), OT(a.text), OT(a.dialog),
    a.fill ? `F ${a.fill.part} ${pad(a.fill.kinds, x => x)} ${a.fill.count} ${OE(a.fill.section)} ${ON(a.fill.index)}` : '-', B(a.insecure === true), B(a.remember === true),
    a.files ? `Z ${pad(a.files, f => `${T(f.name)} ${f.size}`)}` : '-', a.image ? `M ${T(a.image.id)} ${a.image.width} ${a.image.height}` : '-',
    a.rect ? T(JSON.stringify(pickRect(a.rect))) : '-'].join(' ')
  : '-');
const KINDS = {'browser-origin': 'origin', 'browser-handoff': 'handoff', 'browser-action': 'action'};
const approvalTok = it => [KINDS[it.kind] || 'other', it.status, OT(it.origin), OT(it.url), OT(it.tabId), B(it.handoffNext === 'agent'), OE(it.scope), OT(it.reason),
  actionTok(it.browserAction)].join(' ');
const FROMS = {local: 'local', device: 'device'};
const answeredTok = i => `${Object.hasOwn(FROMS, i.answeredFrom) ? FROMS[i.answeredFrom] : '-'} ${OT(i.answeredBy)} ${OT(i.answeredDevice)}`;
const mcpTok = m => (m ? `M ${T(m.label)} ${T(m.tool)}` : '-');
const questionsTok = qs => (qs ? 'Q ' + pad(qs, q => `${T(q.question)} ${T(q.header)} ${B(q.multiSelect)} ${pad(q.options, o => `${T(o.label)} ${T(o.description)}`)}`) : '-');
const answersTok = a => (a ? 'A ' + pad(Object.keys(a), k => `${T(k)} ${T(a[k])}`) : '-');
const itemTok = i => [T(i.id), T(i.attemptId), OT(i.itemId), i.kind, OT(i.command), i.repeat ? i.repeat.tool : '-', B(i.allowedFor === 'session'), B(i.allowedBy === 'session'),
  i.appAction ? 'P ' + actTok(i.appAction) : '-', mcpTok(i.mcp), T(i.cwd), OT(i.origin), OT(i.url), OT(i.reason), wireTok(i.reasonI18n), OT(i.details),
  questionsTok(i.questions), answersTok(i.answers), i.elicitation ? T(JSON.stringify(i.elicitation)) : '-', OT(i.elicitation?.message),
  i.content ? T(JSON.stringify(i.content)) : '-', OE(i.action), i.status, answeredTok(i), T(i.createdAt), OT(i.resolvedAt), approvalTok(i)].join(' ');

// The packet crosses UTF-8: an input text never holds a lone surrogate, only a Lair cut makes one.
const approvalCase = (item, language = 'ko', structured = false, more = {}) => {
  const out = LAIR.approvalOf(item, language, structured, more);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  const kind = item.kind === 'app-action' ? (structured && item.appAction ? 'structured' : 'folded') : item.kind === 'mcp-tool' ? 'mcp' : 'generic';
  return {spec, lair, tag: spec === lair ? '-' : 'KD-TN1',
    packet: `${kind[0]} ${language} ${B(structured)} ${more.canRaise === undefined ? '-' : B(more.canRaise)} ${B(more.browser === true)} ${itemTok(item)}`};
};

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '\\', '/', '.', '-', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', ' ', ' ', ' ', '</', '{', '}'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'a', '대화 만들기', 'x"y\\z\n', '😀', word(int(8)), word(int(40)), word(int(120))]);
// A text of exactly `n` UTF-16 units; `at` puts a 😀 (2 units) so that its two units straddle index `at` (a cut at `at + 1` splits the pair).
const exact = (n, at = -1) => {
  if (at >= 0 && at + 2 <= n) return pick(['a', '가']).repeat(at) + '😀' + pick(['b', '나']).repeat(n - at - 2);
  return pick(['a', '가', 'x"']).repeat(n).slice(0, n);
};
// Around a limit `max`: the unit count is max-2 .. max+3 and a 😀 sits at or near the cut point max-2 (0-based index max-2 .. max-1 is the cut).
const near = max => {
  const n = max + int(6) - 2;
  const r = rnd();
  return r < 0.5 ? exact(n, max - 2 - int(2)) : r < 0.7 ? exact(n, int(max)) : exact(n);
};
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const optBool = () => pick([undefined, undefined, true, false]);
const WIRE_KEYS = ['plan.problem.x', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200), '가'.repeat(201)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined];
const wireValue = () => {
  const r = rnd();
  if (r < 0.3) return undefined;
  if (r < 0.36) return pick([null, 'k', 3, ['k'], {args: {}}, {key: 5}, {key: 'k', args: null}, {key: 'k', args: ['x']}, {key: 'k', args: 'x'}]);
  const v = {key: pick(WIRE_KEYS)};
  if (rnd() < 0.65) {
    const args = {};
    for (let i = 0, n = int(4); i < n; i++) args[pick(['n', 'path', '2', '0', 'b"', '😀', 'x' + i])] = pick(ARG_VALUES);
    v.args = args;
  }
  if (rnd() < 0.1) v.extra = 'dropped';
  return v;
};
const wireList = () => (rnd() < 0.4 ? undefined : Array.from({length: int(4)}, () => pick(['text', '', '😀"', wireValue() ?? {key: 'k'}, {key: 'a.b', args: {n: 3}}])));
// A value `put` copies as-is (undoI18n): any JSON value, sometimes not a WireText at all.
const anyJson = () => pick([undefined, undefined, null, {key: 'undo.x'}, {key: 'undo.x', args: {n: 1, s: '/p'}}, {key: ''}, {key: 5}, 'plain', 3, true, ['a', {key: 'k'}], [], {}, wireValue()]);
const STATUSES = ['pending', 'running', 'done', 'failed', 'skipped', 'not-run'], STATES = ['waiting', 'running', 'stopped', 'finished', 'rejected'];
const ACTIONS = ['request.worktree-merge', 'request.add-project', 'request.worktree-merge ', 'request.worktree-merge\n', 'xrequest.add-project', 'request.add-project2', 'request.send',
  'request.other', 'Request.add-project', '', 'request.worktree-merge'];
const previewLines = max => Array.from({length: int(10)}, () => pick([() => text(), () => near(max), () => exact(99), () => exact(100), () => exact(199), () => exact(200), () => exact(201)])());
const step = () => {
  const s = {action: pick(ACTIONS), title: text(), status: pick(STATUSES)};
  if (rnd() < 0.5) s.target = text();
  if (rnd() < 0.5) s.irreversible = pick([true, false]);
  if (rnd() < 0.5) s.problem = rnd() < 0.4 ? near(300) : text();
  if (rnd() < 0.5) s.problemI18n = wireValue();
  if (rnd() < 0.5) s.result = rnd() < 0.4 ? near(300) : text();
  if (rnd() < 0.5) s.resultI18n = wireValue();
  if (rnd() < 0.7) s.preview = previewLines(200);
  if (rnd() < 0.2) s.previewI18n = [['x', {key: 'p'}]];
  return s;
};
const plan = () => {
  const p = {id: text(), title: text(), steps: Array.from({length: pick([0, 1, 2, 5, 12, 29, 30, 31, 32, 45, int(8)])}, step), state: pick(STATES)};
  if (rnd() < 0.5) p.stopRequested = pick([true, false]);
  if (rnd() < 0.5) p.summary = rnd() < 0.4 ? near(300) : text();
  return p;
};
const chain = () => {
  const c = {count: pick([0, 1, 7, 42, 1500, 9007199254740991]), limit: pick([0, 3, 10, 9007199254740991]), extend: pick([0, 5, 10, 123456789]), path: Array.from({length: int(6)}, text)};
  if (rnd() < 0.6) c.next = rnd() < 0.4 ? near(300) : text();
  return c;
};
const info = () => {
  const i = {action: pick(['request.send', 'x', '', 'request.worktree-merge', text()]), title: text()};
  if (rnd() < 0.5) i.targets = Array.from({length: int(5)}, text);
  if (rnd() < 0.5) {
    i.change = {from: text(), to: text()};
    if (rnd() < 0.5) i.change.fromI18n = wireList();
    if (rnd() < 0.5) i.change.toI18n = wireList();
  }
  if (rnd() < 0.4) i.undo = text();
  if (rnd() < 0.4) i.undoI18n = anyJson();
  if (rnd() < 0.3) i.irreversible = pick([true, false]);
  if (rnd() < 0.3) i.external = pick([true, false]);
  if (rnd() < 0.5) i.details = rnd() < 0.4 ? near(2000) : text();
  if (rnd() < 0.6) i.detailsI18n = wireList();
  if (rnd() < 0.6) i.plan = plan();
  if (rnd() < 0.4) i.chain = chain();
  if (rnd() < 0.1) i.extraField = 'dropped';
  return i;
};
const SCRUB = ['', 'plain error', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /', '/a '.repeat(21),
  '\n\n# 제목 줄\n둘째', '- 항목 **굵게** 끝', '12. 번호', '> 인용', '**', '  \n  ', '#######', '# ', '\n\n', '   ', '\n  \u00a0\n줄'];
const ADDR = ['https://example.com', 'https://example.com/a/b?q=1', 'http://localhost:3000', 'https://한글.example/경로', '', ' ', '\nhttps://x.example', 'https://a.example\nsecond',
  '# https://h.example', '- https://h.example', '**https://bold.example**', 'about:blank', '/Users/me/x'];
const btext = () => pick([...SCRUB, ...ADDR, word(int(8)), word(int(40)), word(int(120)), word(int(300))]);
const name = () => pick(['', 'a.ts', 'src/a b.ts', '경로/파일.md', 'x"\\\n', '😀.txt', word(int(10))]);
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991, 1234567890123]);
const APPROVAL_STATES = ['pending', 'accepted', 'declined', 'expired'];
const RISKS = ['payment', 'delete', 'send', 'account', 'submit', 'unknown', 'credential', 'upload'];
const OPS = ['click', 'press', 'type', 'dialog', 'fill-login', 'fill-code', 'fill-profile', 'upload'];
const PARTS = ['login', 'code', 'profile'];
const PROFS = ['name', 'given-name', 'family-name', 'organization', 'email', 'tel', 'country', 'postal-code', 'address-level1', 'address-level2', 'address-line1', 'address-line2'];
const SECTIONS = ['shipping', 'billing', 'named', 'none'];
const SCOPES = ['once', 'project', 'project-all'];
const ALL_KINDS = ['browser-origin', 'browser-handoff', 'browser-action', 'command', 'question', 'edit'];
const list = (f, n = 4) => Array.from({length: int(n)}, f);
const rect = () => (rnd() < 0.3 ? undefined : {x: pick([0, 0.25, 0.5, 1, 1e-7, 0.1 + 0.2, 1 / 3]), y: pick([0, 0.75, 1, 0.125]), width: pick([0.5, 1, 1e-7, 0.3333333333333333]),
  height: pick([0.5, 0.001, 1, 0.999]), extra: 'dropped'});
const action = () => {
  const a = {risks: list(() => pick(RISKS), 5), op: pick(OPS), origin: pick(['https://a.example', '', '한글', btext()]), url: pick(['https://a.example/p?q=1', '', btext()])};
  if (rnd() < 0.5) a.target = {role: pick(['button', 'link', '', 'x"y']), name: btext()};
  for (const k of ['destination', 'text', 'dialog']) if (rnd() < 0.4) a[k] = btext();
  if (rnd() < 0.4) {
    a.fill = {part: pick(PARTS), kinds: list(() => pick(PROFS), 13), count: count()};
    if (rnd() < 0.5) a.fill.section = pick(SECTIONS);
    if (rnd() < 0.5) a.fill.index = pick([0, 1, 2, 20]);
  }
  if (rnd() < 0.4) a.insecure = pick([true, false]);
  if (rnd() < 0.4) a.remember = true;
  if (rnd() < 0.4) a.files = list(() => ({name: name(), size: count(), path: '/dropped'}), 5);
  if (rnd() < 0.4) a.image = {id: pick(['img1', '', '그림😀', '/Users/me/pic.png', 'open (/a/b) x']), width: count(), height: count()};
  const r = rect();
  if (r) a.rect = r;
  return a;
};
const FROMV = [undefined, 'local', 'device', 'bogus'];
const answered = () => {
  const o = {};
  const from = pick(FROMV);
  if (from !== undefined) o.answeredFrom = from;
  if (rnd() < 0.7) o.answeredBy = pick(['', '호스트 창', '폰', '호스트 창 ', 'x"y', text()]);
  if (rnd() < 0.6) o.answeredDevice = pick(['', 'dev-1', '😀', text()]);
  return o;
};

const KINDS_ALL = ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff', 'browser-action', 'mcp-tool', 'app-action'];
const TOOLS = ['bash', 'powershell', 'exec'];
const anyText = () => pick([text, btext, () => near(150), () => near(200), () => near(300)])();
const question = () => ({question: anyText(), header: text(), multiSelect: pick([true, false]),
  options: Array.from({length: int(5)}, () => ({label: text(), description: text()}))});
const answersObj = () => Object.fromEntries(Array.from({length: int(5)}, () => [pick(['2', '10', '0', 'a', '', 'b"', '😀', '질문', text()]), anyText()]));
const jsonValue = () => pick([{}, {a: 1}, {message: 'm'}, {path: '/Users/me/x', list: [1, 'two', null, {b: true}]}, {'x"y': '😀\u0000\u2028', n: 1e21}, []]);
const item = (kind = pick(KINDS_ALL)) => {
  const i = {id: pick(['a1', '', 'x"y', text()]), attemptId: pick(['t1', '', text()]), kind, cwd: pick(['/Users/me/p', '', anyText()]),
    status: pick(APPROVAL_STATES), createdAt: pick(['2026-12-10T00:00:00.000Z', '', text()])};
  if (rnd() < 0.5) i.itemId = pick(['', 'item-1', text()]);
  if (rnd() < 0.4) i.resolvedAt = pick(['', '2026-12-10T01:00:00.000Z']);
  if (rnd() < 0.6) i.command = anyText();
  if (rnd() < 0.4) i.repeat = {tool: pick(TOOLS)};
  if (rnd() < 0.3) i.allowedFor = pick(['session', 'session', 'other']);
  if (rnd() < 0.3) i.allowedBy = pick(['session', 'session', 'other']);
  if (kind === 'app-action' ? rnd() < 0.85 : rnd() < 0.05) {
    i.appAction = info();
    if (rnd() < 0.7) delete i.appAction.plan;
    if (rnd() < 0.7) delete i.appAction.chain;
  }
  if (kind === 'mcp-tool' ? rnd() < 0.85 : rnd() < 0.05) i.mcp = {label: anyText(), tool: anyText()};
  if (rnd() < 0.5) i.origin = btext();
  if (rnd() < 0.5) i.url = btext();
  if (rnd() < 0.5) i.reason = anyText();
  if (rnd() < 0.3) { const w = wireValue(); if (w !== undefined) i.reasonI18n = w; }
  if (rnd() < 0.3) i.details = anyText();
  if (kind === 'question' ? rnd() < 0.85 : rnd() < 0.08) i.questions = Array.from({length: int(4)}, question);
  if (kind === 'question' ? rnd() < 0.6 : rnd() < 0.08) i.answers = answersObj();
  if (kind === 'elicitation' ? rnd() < 0.85 : rnd() < 0.08) i.elicitation = rnd() < 0.8 ? {message: anyText(), schema: jsonValue()} : {mode: 'url'};
  if (rnd() < 0.3) i.action = pick(['accept', 'decline', 'cancel']);
  if (rnd() < 0.2) i.content = jsonValue();
  Object.assign(i, answered());
  if (rnd() < 0.4) i.tabId = pick(['', 'tab-1', btext()]);
  if (rnd() < 0.3) i.handoffNext = 'agent';
  if (rnd() < 0.4) i.scope = pick(SCOPES);
  if (kind === 'browser-action' ? rnd() < 0.8 : rnd() < 0.1) i.browserAction = action();
  return i;
};
const more = () => {
  const m = {};
  if (rnd() < 0.4) m.canRaise = pick([true, false]);
  if (rnd() < 0.5) m.browser = pick([true, true, false]);
  return m;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const base = (kind, extra = {}) => ({id: 'a1', attemptId: 't1', kind, cwd: '/p', status: 'pending', createdAt: 'c', ...extra});
const act = {action: 'request.send', title: '메시지 보내기', targets: ['x'], details: 'a: 1\nb: 2'};
const full = kind => base(kind, {itemId: 'i', resolvedAt: 'r', command: 'ls -la', repeat: {tool: 'bash'}, allowedFor: 'session', allowedBy: 'session', appAction: act,
  mcp: {label: 'L', tool: 'T'}, origin: 'https://o.example', url: 'https://u.example', reason: '끝 /Users/me/x', reasonI18n: {key: 'k', args: {n: 1}}, details: 'd',
  questions: [{question: 'q?', header: 'h', multiSelect: true, options: [{label: 'l', description: 'd'}, {label: 'm', description: ''}]}, {question: 'r', header: '', multiSelect: false, options: []}],
  answers: {'2': 'b', '10': 'a', a: 'c'}, elicitation: {message: 'em', n: 1}, content: {x: 'y'}, action: 'accept', answeredFrom: 'device', answeredBy: 'phone', answeredDevice: 'd1',
  tabId: 'tab', handoffNext: 'agent', scope: 'once', browserAction: {risks: ['payment'], op: 'click', origin: 'o', url: 'u', remember: true}});
// every kind × status × language × structured × more
for (const kind of KINDS_ALL) for (const status of APPROVAL_STATES) for (const language of ['ko', 'en']) for (const structured of [false, true]) {
  emit(approvalCase(base(kind, {status}), language, structured));
  for (const m of [{}, {browser: true}, {canRaise: false, browser: true}, {canRaise: true, browser: false}]) emit(approvalCase({...full(kind), status}, language, structured, m));
}
// repeat: kind, command truthiness, structured
for (const kind of KINDS_ALL) for (const command of [undefined, '', 'x']) for (const tool of TOOLS) for (const structured of [false, true])
  emit(approvalCase(base(kind, {command, repeat: {tool}}), 'ko', structured));
// allowedFor / allowedBy one at a time
for (const kind of ['command', 'mcp-tool', 'app-action']) for (const structured of [false, true])
  for (const extra of [{allowedFor: 'session'}, {allowedBy: 'session'}, {allowedFor: 'x', allowedBy: 'y'}]) emit(approvalCase(base(kind, extra), 'ko', structured));
// empty lists / objects are still written
for (const kind of ['command', 'question']) {
  emit(approvalCase(base(kind, {questions: []})));
  emit(approvalCase(base(kind, {answers: {}})));
  emit(approvalCase(base(kind, {questions: [], answers: {}, elicitation: {}, content: {}})));
}
for (const action of ['accept', 'decline', 'cancel']) emit(approvalCase(base('elicitation', {action})));
// app-action without a card
for (const language of ['ko', 'en']) for (const structured of [false, true]) {
  emit(approvalCase(base('app-action'), language, structured));
  emit(approvalCase(base('app-action', {appAction: {action: '', title: ''}}), language, structured));
  emit(approvalCase(base('mcp-tool'), language, structured));
}
// summary cuts: the 150-unit first line and the 200-unit summary, surrogate pairs at the cut
for (const n of [148, 149, 150, 151, 152, 190, 199, 200, 201, 299, 300, 301, 302]) for (const t of [exact(n), exact(n, 147), exact(n, 148), exact(n, 197), exact(n, 198)]) {
  emit(approvalCase(base('command', {command: t})));
  emit(approvalCase(base('elicitation', {elicitation: {message: t}})));
  emit(approvalCase(base('browser-origin', {origin: t})));
  emit(approvalCase(base('browser-handoff', {reason: t})));
  emit(approvalCase(base('question', {questions: [{question: t, header: 'h', multiSelect: false, options: []}]})));
  emit(approvalCase(base('mcp-tool', {mcp: {label: t, tool: 'x'}})));
  emit(approvalCase(base('mcp-tool', {mcp: {label: '', tool: t}})));
  emit(approvalCase(base('app-action', {appAction: {action: 'a', title: t}}), 'en', true));
  emit(approvalCase(base('app-action', {appAction: {action: 'a', title: t}}), 'ko', false));
}
// first-line markers in every summary source; the handoff reason is scrubbed in both the summary and the field
for (const t of [...SCRUB, ...ADDR]) {
  for (const kind of ['command', 'browser-origin', 'browser-handoff']) {
    const extra = kind === 'command' ? {command: t} : kind === 'browser-origin' ? {origin: t, url: t} : {reason: t, reasonI18n: {key: 'k'}};
    emit(approvalCase(base(kind, extra)));
    emit(approvalCase(base(kind, extra), 'en', true, {browser: true}));
  }
  emit(approvalCase(base('command', {reason: t, reasonI18n: {key: 'k', args: {p: t}}})));
}
for (const reasonI18n of [{key: ''}, {key: 'k'}, {key: 'k', args: {}}, {key: 'k', args: {a: NaN}}, {key: 'a'.repeat(201)}, {key: 'k', args: {a: '/x', b: 2}}])
  for (const kind of ['command', 'browser-handoff']) emit(approvalCase(base(kind, {reason: 'r', reasonI18n})));
// answered source
for (const answeredFrom of FROMV) for (const answeredBy of [undefined, '', '호스트 창', 'x']) for (const kind of ['command', 'mcp-tool', 'app-action'])
  emit(approvalCase(base(kind, {answeredFrom, answeredBy, answeredDevice: 'd'}), 'ko', kind === 'app-action'));
// browser parts: every kind / status / scope list
for (const kind of KINDS_ALL) for (const status of APPROVAL_STATES) for (const remember of [undefined, true, false]) {
  const browserAction = {risks: [], op: 'click', origin: 'o', url: 'u', ...(remember === undefined ? {} : {remember})};
  emit(approvalCase(base(kind, {status, browserAction}), 'ko', false, {browser: true}));
}
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) emit(approvalCase(item(), pick(['ko', 'en']), pick([true, false]), more()));
for (let i = 0, total = Number(values.random) >> 3; i < total; i++) emit(approvalCase(base('app-action', {appAction: info(), status: pick(APPROVAL_STATES)}), pick(['ko', 'en']), pick([true, false]), more()));
process.stdout.write(rows.join('\n') + '\n');
