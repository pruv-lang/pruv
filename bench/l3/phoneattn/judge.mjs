// LMAP-WN judge: Lair src/remote/phone-shapes.ts at dc75b4738 (cut, firstLine, put, putI18n, ATTENTION_KIND, PATH_START,
// scrubWireArgs, scrub, attentionDiffers, attentionOf) and src/shared/i18n/wire.ts (isWireText), exact line cuts run as Lair.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The answer is the JSON.stringify text of the shaped
// object (attentionOf) or of the boolean (attentionDiffers). The spec lane makes every string well formed (toWellFormed); the lair
// lane is the raw Lair text. They differ only where `cut` slices inside a surrogate pair (the summary cut and firstLine's cut):
// Lair keeps the lone surrogate, Pruv texts are UTF-8 and write U+FFFD there (KD-TN1, as in bench/l3/delegview). Rows where the
// lanes differ carry the tag KD-TN1; every other row must agree.
// Host scope (both lanes alike): the record field types of src/shared/attention.ts. The packet carries text fields as UTF-8,
// `kind` / `approval.kind` as their Lair names, `count` / `checks.number` as integers, and `requestI18n` / `detailI18n` after
// the host's typeof reads of isWireText (not an object, an array, a non-string key or `args` that is not a plain object is `-`);
// Pruv decides the empty key, the key length and the argument value types (string, finite number).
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = 'dc75b4738';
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
expect(PS, 39, 'export function firstLine('); expect(PS, 42, '}');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 167, 'const ATTENTION_KIND: Record<string, string> = {'); expect(PS, 171, '};');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1189, '}');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(PS, 1500, 'export function attentionDiffers('); expect(PS, 1502, '}');
expect(PS, 1508, 'export function attentionOf('); expect(PS, 1531, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 37, 37], [PS, 39, 42], [PS, 44, 46], [PS, 49, 52], [PS, 167, 171], [PS, 1185, 1185], [PS, 1187, 1189], [PS, 1191, 1213],
  [PS, 1500, 1502], [PS, 1508, 1531], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {attentionOf, attentionDiffers};';
const LAIR = new Function(`${stripTypeScriptTypes(code)}\n${EXPORTS}`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OI = v => (v === undefined || v === null ? '-' : String(v));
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
const apTok = a => (a ? ['P', T(a.id), T(a.attemptId), a.kind, OT(a.command), T(a.cwd), OT(a.reason), OT(a.origin)].join(' ') : '-');
const checksTok = c => (c ? `C ${c.number} ${c.outcome}` : '-');
const itemTok = i => [T(i.key), i.kind, T(i.sessionId), T(i.sessionTitle), OT(i.turnId), OT(i.queueItemId), OT(i.request), wireTok(i.requestI18n), T(i.detail),
  wireTok(i.detailI18n), T(i.at), OI(i.count), apTok(i.approval), OT(i.approvalId), OT(i.delegationId), checksTok(i.checks)].join(' ');

function shaped(out, packet) {
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : /\\ud[89a-f][0-9a-f]{2}/i.test(lair) ? 'KD-TN1' : 'KD-?', packet};
}
const attentionCase = (item, structured = false, browser = false) =>
  shaped(LAIR.attentionOf(item, structured, browser), `a ${B(structured)} ${B(browser)} ${itemTok(item)}`);
const differsCase = items => shaped(LAIR.attentionDiffers(items), `d ${items.length}${items.map(i => ' ' + itemTok(i)).join('')}`);

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
// Path / address starts and their boundaries (scrub), escapes, markdown marks (firstLine) and multi-byte text.
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', 'C:', 'c:\\', '\\\\',
  '~/', 'https://', 'a+b.c-d://', '1a://', '/x', '/ ', '#', '# ', '- ', '* ', '> ', '1. ', '**', '가', '😀', 'é', '\u0000', '\u001f', '\u007f',
  '\u2028', '\u00a0', '\u3000', '\ufeff'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const SCRUB = ['', 'plain error', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  'EACCES: permission denied, open \'/Users/me/.lair/x.json\'', '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /',
  '/a '.repeat(19), '/a '.repeat(20), '/a '.repeat(21), '(/a) '.repeat(22),
  '\n\n# 제목 줄\n둘째', '- 항목 **굵게** 끝', '12. 번호', '> 인용', '**', '  \n  ', '#######', '# '];
const text = () => pick([...SCRUB, word(int(8)), word(int(40)), word(int(120))]);
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const name = () => pick(['', 'a.ts', 'src/a b.ts', '경로/파일.md', 'x"\\\n', '😀.txt', word(int(10))]);
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991, 1234567890123]);
const WIRE_KEYS = ['delegation.blocked', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200), '가'.repeat(201)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', 'open (/a/b) 실패', 'C:\\x', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined];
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
const optSet = (o, k, v) => { if (v !== undefined) o[k] = v; };
const KINDS = ['approval', 'question', 'failed', 'unknown', 'held', 'result', 'delegation', 'plan', 'checks', 'schedule', 'sync', 'budget', 'browser-wait'];
const AKINDS = ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff', 'browser-action', 'mcp-tool', 'app-action'];
const optStrU = () => (rnd() < 0.5 ? undefined : pick(['', 'v', 'x"y', '😀', '/Users/me/p (1)', word(int(12))]));
const approval = kind => {
  const a = {id: pick(['ap1', '', 'ap-😀"']), attemptId: pick(['at1', '', '😀']), kind: kind ?? pick(AKINDS), cwd: pick(['/Users/me/proj', '', '/a b/ü'])};
  optSet(a, 'command', rnd() < 0.4 ? pick([undefined, null]) : pick(['ls', '', 'rm "x"', 'cat /Users/me/x', word(int(12))]));
  optSet(a, 'reason', rnd() < 0.3 ? pick([undefined, null]) : text());
  optSet(a, 'origin', optStrU());
  return a;
};
const item = () => {
  const it = {key: pick(['k1', '', 'approval:😀"', 'a\\b']), kind: pick(KINDS), sessionId: pick(['s1', '', '😀']), sessionTitle: pick(['제목', '', 'title "x"', word(int(30)), text()]),
    detail: text(), at: pick(['2026-12-10T01:51:00.000Z', '', 't😀'])};
  for (const k of ['turnId', 'queueItemId', 'request', 'approvalId', 'delegationId']) optSet(it, k, rnd() < 0.5 ? pick([undefined, null]) : text());
  if (rnd() < 0.3) it.requestI18n = wireValue();
  if (rnd() < 0.3) it.detailI18n = wireValue();
  if (rnd() < 0.4) it.count = count();
  if (rnd() < 0.55) it.approval = approval(rnd() < 0.4 ? 'browser-handoff' : undefined);
  if (rnd() < 0.25) it.checks = {number: count(), outcome: pick(['pass', 'fail']), title: 't', folder: '/f', url: 'u'};
  return it;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries ----
const i0 = {key: 'k', kind: 'approval', sessionId: 's', sessionTitle: 'T', detail: 'd', at: 'a'};
for (const kind of KINDS) for (const structured of [false, true]) for (const browser of [false, true]) {
  emit(attentionCase({...i0, kind}, structured, browser));
  emit(attentionCase({...i0, kind, detail: ''}, structured, browser));
  emit(attentionCase({...i0, kind, detail: '/Users/me/x 열기 (/a/b)', detailI18n: {key: 'k', args: {p: '/abs', n: 2}}}, structured, browser));
  for (const ak of AKINDS) {
    emit(attentionCase({...i0, kind, approval: {id: 'i', attemptId: 'a', kind: ak, cwd: 'w'}}, structured, browser));
    emit(attentionCase({...i0, kind, detail: 'detail /p/q', approval: {id: 'i', attemptId: 'a', kind: ak, cwd: 'w', command: 'c', reason: 'why /x/y', origin: 'o'},
      detailI18n: {key: 'k', args: {p: '/abs'}}}, structured, browser));
    emit(attentionCase({...i0, kind, detail: 'detail /p/q', approval: {id: 'i', attemptId: 'a', kind: ak, cwd: 'w', reason: ''}}, structured, browser));
  }
}
// summary cut: 200-unit summaries (title / detail), firstLine 120 units, a surrogate pair at the cut point (KD-TN1)
for (let n = 100; n <= 215; n++) {
  emit(attentionCase({...i0, sessionTitle: 'x'.repeat(n)}));
  emit(attentionCase({...i0, sessionTitle: 'x'.repeat(Math.max(0, n - 20)) + '😀😀', detail: 'e'}));
  emit(attentionCase({...i0, sessionTitle: 'x'.repeat(Math.max(0, n - 70)), detail: 'f'.repeat(Math.max(0, n - 40)) + '😀'}));
  emit(attentionCase({...i0, kind: 'schedule', sessionTitle: 'S'.repeat(Math.max(0, n - 90)), detail: 'g'.repeat(n) + '😀'}));
  emit(attentionCase({...i0, kind: 'approval', detail: 'h'.repeat(n), approval: {id: 'i', attemptId: 'a', kind: 'browser-handoff', cwd: 'w', reason: '😀'.repeat(Math.floor(n / 2))}}, true, false));
}
for (const detail of [...SCRUB, '\n', '\n  \n x', '#\n# a', '**a** b ** c', '😀'.repeat(119) + 'ab', '😀'.repeat(120), '가'.repeat(121)])
  for (const kind of ['approval', 'browser-wait']) for (const browser of [false, true]) {
    emit(attentionCase({...i0, kind, detail, detailI18n: {key: 'k', args: {p: detail}}}, false, browser));
    emit(attentionCase({...i0, kind: 'approval', detail, approval: {id: 'i', attemptId: 'a', kind: 'browser-handoff', cwd: 'w'}}, false, browser));
    emit(attentionCase({...i0, kind: 'approval', detail: 'D', approval: {id: 'i', attemptId: 'a', kind: 'browser-handoff', cwd: 'w', reason: detail}}, true, browser));
  }
for (const reason of [undefined, null, '', ' ', '\n', '/Users/me/a b.txt', 'open "C:\\x\\y" failed', '#### '.repeat(30)])
  for (const detail of ['', 'd', '/only/path']) for (const browser of [false, true])
    emit(attentionCase({...i0, detail, approval: {id: 'i', attemptId: 'a', kind: 'browser-handoff', cwd: 'w', ...(reason === undefined ? {} : {reason})}}, false, browser));
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null},
  {key: 'k', args: {}}, {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}},
  {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: null}}, {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}},
  {key: 'k', args: {a: -0}}, {key: 'k', args: {a: 1e21}}, {key: 'k', extra: 1}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)},
  {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'}, {key: '"\\\n\u0001'}])
  for (const kind of ['approval', 'browser-wait']) for (const browser of [false, true]) {
    emit(attentionCase({...i0, kind, requestI18n: v, detailI18n: v, request: 'r'}, false, browser));
    emit(attentionCase({...i0, kind, requestI18n: v, detailI18n: v}, true, browser));
  }
// numbers / flags / optional ids
for (const extra of [{}, {count: 0}, {count: 9007199254740991}, {checks: {number: 1, outcome: 'pass', title: 't', folder: 'f', url: 'u'}},
  {checks: {number: 9007199254740991, outcome: 'fail', title: 't', folder: 'f', url: 'u'}}, {turnId: ''}, {queueItemId: '', request: ''},
  {turnId: 't', queueItemId: 'q', request: 'r', approvalId: 'a', delegationId: 'd'}, {approvalId: '', delegationId: ''},
  {turnId: null, queueItemId: null, request: null, approvalId: null, delegationId: null}])
  for (const kind of ['approval', 'checks', 'held']) emit(attentionCase({...i0, kind, ...extra}, false, false));
// attentionDiffers
const ap = kind => ({id: 'i', attemptId: 'a', kind, cwd: 'w'});
emit(differsCase([]));
for (const ak of AKINDS) {
  emit(differsCase([{...i0, approval: ap(ak)}]));
  emit(differsCase([i0, {...i0, approval: ap(ak)}, i0]));
  emit(differsCase([{...i0, approval: ap('command')}, {...i0, approval: ap(ak)}]));
}
emit(differsCase([i0, i0, i0]));
emit(differsCase([{...i0, approval: ap('command')}, {...i0, approval: ap('mcp-tool')}, {...i0, approval: ap('app-action')}]));
emit(differsCase(Array.from({length: 50}, () => ({...i0, approval: ap('file-change')}))));
emit(differsCase([...Array.from({length: 50}, () => ({...i0, approval: ap('file-change')})), {...i0, approval: ap('app-action')}]));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  if (rnd() < 0.12) emit(differsCase(Array.from({length: int(7)}, item)));
  else emit(attentionCase(item(), rnd() < 0.5, rnd() < 0.5));
}
process.stdout.write(rows.join('\n') + '\n');
