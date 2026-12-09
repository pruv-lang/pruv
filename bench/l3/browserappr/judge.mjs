// LMAP-WS judge: Lair src/remote/phone-shapes.ts at dc75b4738 (cut, firstLine, put, browserSummaryOf, browserActionOf, browserApprovalOf, browserWaitsOf;
// PATH_START / scrub ride along), the 11 browser.approval.* strings of src/shared/i18n/browser.ts (ko 5-8 18 20-24 26, en 1055-1058 1068 1070-1074 1076) and
// BROWSER_ORIGIN_SCOPES (schedule-lists.ts 27), exact line cuts run as Lair. `browserText.in(language, key)` is a fake over the cut dictionary lines.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <fields>". `s` rows answer "N" (undefined) or "S"+summary text of browserSummaryOf; `p` rows the
// JSON.stringify text of the members browserApprovalOf writes after `summary` (the Lair out object minus `summary`; "" for any other kind); `w` rows the text of
// browserWaitsOf. Host scope (both lanes alike): `rect` arrives as the JSON.stringify text of {x, y, width, height}; the `more.browser` tests; handoffNext is the
// boolean `=== 'agent'`. Fields Lair never writes (wait.tabId, tab ids of waits, approval reasonI18n ...) ARE put into the Lair objects so the cases prove they
// stay out. The spec lane is the well-formed (toWellFormed) text; a cut inside a surrogate pair is KD-TN1 (UTF-8 writes U+FFFD, Lair keeps a lone surrogate).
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
const PS = 'src/remote/phone-shapes.ts', BT = 'src/shared/i18n/browser.ts', SL = 'src/shared/schedule-lists.ts', PIN = 'dc75b4738';
const SHA = {
  [PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
  [BT]: '072f6309d691bf9723b27f11d3c4fd5f1a95abd960bd44583edae6f300d1df25',
  [SL]: '1f66cced9945e2129639db4b29095a2b66d5a55e70d94e77057f02e7c6a14874',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PS, BT, SL].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PS, 37, 'const cut = '); expect(PS, 39, 'export function firstLine('); expect(PS, 42, '}');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 774, 'function browserSummaryOf('); expect(PS, 783, '}');
expect(PS, 786, 'function browserActionOf('); expect(PS, 802, '}');
expect(PS, 808, 'function browserApprovalOf('); expect(PS, 820, '}');
expect(PS, 823, 'function browserWaitsOf('); expect(PS, 832, '}');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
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
const CUTS = [[PS, 37, 42], [PS, 44, 46], [PS, 774, 783], [PS, 786, 802], [PS, 808, 820], [PS, 823, 832], [PS, 1185, 1185], [PS, 1191, 1213], [SL, 27, 27],
  ...KO.map(([a, b]) => [BT, a, b]), ...EN.map(([a, b]) => [BT, a, b])];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = [[PS, 37, 42], [PS, 44, 46], [PS, 774, 783], [PS, 786, 802], [PS, 808, 820], [PS, 823, 832], [PS, 1185, 1185], [PS, 1191, 1213], [SL, 27, 27]]
  .map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const browserText = {in: (language, key) => (language === 'en' ? EN_T : KO_T)[key]};
const LAIR = new Function('browserText', `${stripTypeScriptTypes(code)}\nreturn {browserSummaryOf, browserApprovalOf, browserWaitsOf};`)(browserText);
const wf = v => typeof v === 'string' ? v.toWellFormed() : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OE = v => (v === undefined || v === null ? '-' : v);
const ON = v => (v === undefined || v === null ? '-' : String(v));
const pad = (list, tok) => `${list.length}${list.map(x => ' ' + tok(x)).join('')}`;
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
const waitTok = w => [T(w.id), w.kind, T(w.at), w.state, OT(w.reason), OT(w.url), OT(w.endedAt), OE(w.auto)].join(' ');

function shaped(lair, spec, packet) {
  return {spec, lair, tag: spec === lair ? '-' : 'KD-TN1', packet};
}
const summaryCase = (item, lang) => {
  const v = LAIR.browserSummaryOf(item, lang);
  const text = v === undefined ? 'N' : 'S' + v;
  return shaped(text, wf(text), `s ${approvalTok(item)} ${lang}`);
};
const partsCase = item => {
  const out = {summary: 'base'};
  LAIR.browserApprovalOf(out, item, 'ko');
  const {summary, ...rest} = out;
  const isBrowser = ['browser-origin', 'browser-handoff', 'browser-action'].includes(item.kind);
  if (!isBrowser && Object.keys(rest).length) throw new Error('other kinds write nothing');
  if (!isBrowser && summary !== 'base') throw new Error('other kinds keep summary');
  const text = isBrowser ? JSON.stringify(rest) : '';
  return shaped(text, wf(text), `p ${approvalTok(item)}`);
};
const waitsCase = waits => {
  const text = JSON.stringify(LAIR.browserWaitsOf(waits));
  return shaped(text, wf(text), `w ${pad(waits, waitTok)}`);
};

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', 'C:', 'c:\\', '\\\\',
  '~/', 'https://', 'a+b.c-d://', '1a://', '/x', '/ ', '#', '# ', '- ', '* ', '> ', '1. ', '**', '가', '😀', 'é', '\u0000', '\u001f', '\u007f',
  '\u2028', '\u00a0', '\u3000', '\ufeff'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const SCRUB = ['', 'plain error', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /', '/a '.repeat(21),
  '\n\n# 제목 줄\n둘째', '- 항목 **굵게** 끝', '12. 번호', '> 인용', '**', '  \n  ', '#######', '# ', '\n\n', '   ', '\n  \u00a0\n줄'];
const ADDR = ['https://example.com', 'https://example.com/a/b?q=1', 'http://localhost:3000', 'https://한글.example/경로', '', ' ', '\nhttps://x.example', 'https://a.example\nsecond',
  '# https://h.example', '- https://h.example', '**https://bold.example**', 'about:blank', '/Users/me/x'];
const text = () => pick([...SCRUB, ...ADDR, word(int(8)), word(int(40)), word(int(120)), word(int(300))]);
const optText = () => (rnd() < 0.3 ? undefined : text());
const name = () => pick(['', 'a.ts', 'src/a b.ts', '경로/파일.md', 'x"\\\n', '😀.txt', word(int(10))]);
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991, 1234567890123]);
const STATUSES = ['pending', 'accepted', 'declined', 'expired'];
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
  const a = {risks: list(() => pick(RISKS), 5), op: pick(OPS), origin: pick(['https://a.example', '', '한글', text()]), url: pick(['https://a.example/p?q=1', '', text()])};
  if (rnd() < 0.5) a.target = {role: pick(['button', 'link', '', 'x"y']), name: text()};
  for (const k of ['destination', 'text', 'dialog']) if (rnd() < 0.4) a[k] = text();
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
const approval = (kind = pick(ALL_KINDS)) => {
  const it = {kind, status: pick(STATUSES)};
  for (const k of ['origin', 'url', 'tabId', 'reason']) if (rnd() < 0.7) it[k] = text();
  if (rnd() < 0.3) it.handoffNext = 'agent';
  if (rnd() < 0.5) it.scope = pick(SCOPES);
  if (rnd() < 0.7) it.browserAction = action();
  if (rnd() < 0.2) it.reasonI18n = {key: 'k'};
  return it;
};
const wait = () => {
  const w = {id: pick(['w1', '', 'w😀', text()]), kind: pick(['handoff', 'takeover']), tabId: 'tab-1', at: pick(['2026-12-10T00:00:00.000Z', '']), state: pick(['waiting', 'returned', 'closed'])};
  if (rnd() < 0.6) w.reason = text();
  if (rnd() < 0.5) w.url = text();
  if (rnd() < 0.4) w.endedAt = pick(['2026-12-10T01:00:00.000Z', '']);
  if (rnd() < 0.4) w.auto = pick(['idle', 'untouched']);
  return w;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const base = (kind, extra = {}) => ({kind, status: 'pending', ...extra});
// ---- fixed boundaries ----
for (const kind of ALL_KINDS) for (const status of STATUSES) for (const lang of ['ko', 'en']) {
  emit(summaryCase(base(kind, {status}), lang));
  emit(summaryCase(base(kind, {status, origin: 'https://o.example', url: 'https://u.example', reason: '끝 /Users/me/x'}), lang));
  emit(summaryCase(base(kind, {status, handoffNext: 'agent', reason: 'r'}), lang));
}
for (const status of STATUSES) for (const lang of ['ko', 'en']) for (const origin of [undefined, '', 'https://o.example', ' ']) for (const url of [undefined, '', 'https://u.example'])
  emit(summaryCase(base('browser-origin', {status, origin, url}), lang));
for (const reason of [undefined, '', ' ', '\n', 'plain', '/Users/me/x', '  /Users/me/x  ', '\n\n둘째 줄\n셋째', '# 제목\n본문', '- 목록', '**굵게** 끝', '12. 번호', '> 인용', '😀'.repeat(80), '가'.repeat(151),
  'a'.repeat(149), 'a'.repeat(150), 'a'.repeat(151), 'open "C:\\x\\y" and ~/z', ...SCRUB])
  for (const lang of ['ko', 'en']) for (const status of ['pending', 'accepted']) for (const handoffNext of [undefined, 'agent']) emit(summaryCase(base('browser-handoff', {status, reason, handoffNext}), lang));
// The final cut (200 units): the en origin title is 43 units, the status is 7..17, so an address of 130..160 units crosses it; emoji at the cut give KD-TN1.
for (let n = 120; n <= 165; n += 3) for (const lang of ['ko', 'en']) for (const unit of ['a', '😀', '가', '😀a']) {
  emit(summaryCase(base('browser-origin', {status: 'pending', origin: unit.repeat(Math.ceil(n / unit.length))}), lang));
  emit(summaryCase(base('browser-handoff', {status: 'accepted', reason: unit.repeat(Math.ceil(n / unit.length))}), lang));
}
// parts: every kind / status / member
for (const kind of ALL_KINDS) for (const status of STATUSES) {
  emit(partsCase(base(kind, {status})));
  emit(partsCase(base(kind, {status, url: 'https://u.example/p?q="1"', tabId: 't1', handoffNext: 'agent', scope: 'once', reason: 'r', browserAction: {risks: ['send'], op: 'click', origin: 'o', url: 'u'}})));
  emit(partsCase(base(kind, {status, browserAction: {risks: [], op: 'press', origin: '', url: '', remember: true}})));
}
for (const scope of [undefined, ...SCOPES]) for (const tabId of [undefined, '', 't']) for (const url of [undefined, '', 'https://x'])
  emit(partsCase(base('browser-origin', {scope, tabId, url})));
const A0 = () => ({risks: ['payment'], op: 'click', origin: 'https://o.example', url: 'https://o.example/p'});
for (const risks of [[], ['payment'], RISKS, [...RISKS, ...RISKS]]) for (const op of OPS) emit(partsCase(base('browser-action', {browserAction: {...A0(), risks, op}})));
for (const [k, v] of [['target', {role: 'button', name: 'Buy "now"\n'}], ['target', {role: '', name: ''}], ['destination', ''], ['destination', '/Users/me/x'], ['text', ''], ['text', '한글😀 "q"'],
  ['dialog', ''], ['dialog', 'confirm?'], ['insecure', true], ['insecure', false], ['remember', true], ['remember', undefined], ['files', []], ['files', [{name: 'a', size: 0}]],
  ['files', [{name: 'a b.txt', size: 9007199254740991}, {name: '😀', size: 1}]], ['image', {id: 'i', width: 0, height: 0}], ['image', {id: '', width: 1920, height: 1080}], ['image', {id: '/Users/me/pic.png', width: 2, height: 3}], ['image', {id: 'see (/a/b) "~/c"', width: 2, height: 3}],
  ['rect', {x: 0, y: 0, width: 1, height: 1}], ['rect', {x: 0.1, y: 0.25, width: 0.5, height: 1e-7}]])
  emit(partsCase(base('browser-action', {browserAction: {...A0(), [k]: v}})));
for (const part of PARTS) for (const kinds of [[], ['name'], PROFS, [...PROFS, 'email']]) for (const section of [undefined, ...SECTIONS]) for (const index of [undefined, 0, 3])
  emit(partsCase(base('browser-action', {browserAction: {...A0(), fill: {part, kinds, count: kinds.length, ...(section ? {section} : {}), ...(index === undefined ? {} : {index})}}})));
emit(partsCase(base('browser-action', {browserAction: {...A0(), fill: {part: 'login', kinds: [], count: 9007199254740991}}})));
emit(partsCase(base('browser-action', {browserAction: {...A0(), files: Array.from({length: 64}, (_, i) => ({name: `file ${i}.txt`, size: i * 1000}))}})));
for (const remember of [undefined, true, false]) for (const status of STATUSES) for (const hasAction of [false, true])
  emit(partsCase(base('browser-action', {status, ...(hasAction ? {browserAction: {...A0(), ...(remember === undefined ? {} : {remember})}} : {})})));
for (const kind of ['browser-origin', 'browser-handoff']) emit(partsCase(base(kind, {browserAction: {...A0(), remember: true}})));
// waits
emit(waitsCase([]));
for (const kind of ['handoff', 'takeover']) for (const state of ['waiting', 'returned', 'closed']) for (const auto of [undefined, 'idle', 'untouched'])
  emit(waitsCase([{id: 'w', kind, tabId: 't', at: '2026-12-10T00:00:00.000Z', state, ...(auto ? {auto} : {})}]));
for (const reason of [undefined, '', 'plain', '/Users/me/x', 'open (/a/b) 실패', 'line1\nline2 /p', '😀"\\'.repeat(5), ...SCRUB])
  emit(waitsCase([{id: 'w', kind: 'handoff', tabId: 't', at: 'a', state: 'waiting', ...(reason === undefined ? {} : {reason})}]));
for (const url of [undefined, '', 'https://x.example/p', '/Users/me/x']) for (const endedAt of [undefined, '', 'e'])
  emit(waitsCase([{id: 'w', kind: 'takeover', tabId: 't', at: 'a', state: 'closed', ...(url === undefined ? {} : {url}), ...(endedAt === undefined ? {} : {endedAt})}]));
emit(waitsCase(Array.from({length: 12}, (_, i) => ({id: `w${i}`, kind: i % 2 ? 'handoff' : 'takeover', tabId: `t${i}`, at: 'a', state: 'waiting', reason: `사유 ${i} /Users/me/x`}))));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.35) emit(summaryCase(approval(), pick(['ko', 'en'])));
  else if (r < 0.75) emit(partsCase(approval()));
  else emit(waitsCase(list(wait, 5)));
}
process.stdout.write(rows.join('\n') + '\n');
