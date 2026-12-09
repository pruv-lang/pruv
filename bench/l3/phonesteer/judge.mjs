// LMAP-WE judge: Lair src/remote/phone-shapes.ts at 3a86c2288 (cut, firstLine, put, putI18n, ACTIVITY_KIND, attachmentOf,
// restoreMarkOf, folderStatusOf, STEER_DELIVERY_STATE, steerOf, steerBaseOf, putDetailItems, activityOf, PATH_START,
// scrubWireArgs, scrub) and src/shared/i18n/wire.ts (isWireText), exact line cuts run as Lair. Output rows:
// spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The answer is the JSON.stringify text of the shaped object
// (`null` for folderStatusOf's undefined).
// lair lane: the cuts as they are. spec lane: the same object with every string made well formed (`toWellFormed()`):
// `firstLine` cuts UTF-16 units, so a cut inside a surrogate pair leaves a lone surrogate that JSON.stringify writes as
// `\udXXX`; Pruv texts are UTF-8 and write U+FFFD there (KD-TN1, as in bench/l3/phonetext). Rows where the lanes differ
// carry the tag KD-TN1; every other row must agree.
// Host scope (both lanes alike): the record field types of src/shared/session-run.ts, restore-types.ts and
// project-folders.ts. `asyncReplyDisplay(item.text)` is the host's: the packet carries its answer as `display` and the
// Lair lane returns that text. The packet carries text fields as UTF-8, numbers as integers, enums as codes,
// `cancelled?: true` / `missing?: true` / `worktree?: true` as flags, and every `*I18n` value as the host's typeof reads
// of isWireText (not an object, an array, a non-string key or `args` that is not a plain object is `-`). For
// `detailItemsI18n` the host passes only entries with a string `raw`, a `label` only when it is a string, and nothing
// when the value is not an array; Pruv decides the WireText key rules and runs `scrub` / scrubWireArgs on the items.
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = '3a86c2288';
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
expect(PS, 39, 'export function firstLine(text: string | undefined, max = 120): string {'); expect(PS, 42, '}');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 163, 'const ACTIVITY_KIND: Record<string, string> = {'); expect(PS, 166, '};');
expect(PS, 244, 'export function attachmentOf(item: Attachment): Json {'); expect(PS, 250, '}');
expect(PS, 588, 'function restoreMarkOf(mark: RestoreMark): Json {'); expect(PS, 594, '}');
expect(PS, 600, 'export function folderStatusOf(status: FolderStatus | undefined): Json | undefined {'); expect(PS, 608, '}');
expect(PS, 616, 'const STEER_DELIVERY_STATE: Record<Steer'); expect(PS, 617, "unknown: '전달 여부 확인 못 함' };");
expect(PS, 619, 'export function steerOf(item: Steer): Json {'); expect(PS, 624, '}');
expect(PS, 626, 'function steerBaseOf(item: Steer): Json {'); expect(PS, 637, '}');
expect(PS, 640, 'function putDetailItems(target: Json, item: Activity): void {'); expect(PS, 653, '}');
expect(PS, 655, 'export function activityOf(item: Activity): Json {'); expect(PS, 665, '}');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1189, '}');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 37, 37], [PS, 39, 42], [PS, 44, 46], [PS, 49, 52], [PS, 163, 166], [PS, 244, 250], [PS, 588, 594],
  [PS, 600, 608], [PS, 616, 617], [PS, 619, 624], [PS, 626, 637], [PS, 640, 653], [PS, 655, 665], [PS, 1185, 1185],
  [PS, 1187, 1189], [PS, 1191, 1213], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

// The host's asyncReplyDisplay: the packet's `display` for the steer being shaped.
let DISPLAY = '';
const HOST = 'function asyncReplyDisplay(text) { return DISPLAY_OF(text); }';
const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {steerOf, activityOf, restoreMarkOf, folderStatusOf};';
const LAIR = new Function('DISPLAY_OF', `${HOST}\n${stripTypeScriptTypes(code)}\n${EXPORTS}`)(() => DISPLAY);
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
const MODE = {reference: 'r', copy: 'c'}, SCENE = {start: 's', change: 'c', interval: 'i', end: 'e'};
const attTok = a => [T(a.id), T(a.name), T(a.path), String(a.size), MODE[a.mode], T(a.createdAt),
  a.scene ? `S ${T(a.scene.clipId)} ${a.scene.ms} ${SCENE[a.scene.kind]} ${a.scene.durationMs}` : '-', OI(a.durationMs)].join(' ');
const SSTATUS = {sending: 's', accepted: 'a', delivered: 'd', unknown: 'u'};
const steerTok = (s, display) => [T(s.id), T(s.text), T(s.createdAt), SSTATUS[s.status], T(display), B(s.cancelled),
  String(s.delivery?.length ?? 0), ...(s.delivery ?? []).map(T), String(s.attachments?.length ?? 0), ...(s.attachments ?? []).map(attTok)].join(' ');
const KINDS = ['note', 'reasoning', 'plan', 'command', 'file-change', 'tool', 'web-search', 'image', 'agent', 'notice'];
const ASTATUS = {running: 'r', completed: 'c', failed: 'f', declined: 'd'}, ACTION = {read: 'r', search: 's', list: 'l'};
// putDetailItems' typeof reads (host): only entries with a string raw, a label only when it is a string.
const itemsTok = items => {
  const kept = Array.isArray(items) ? items.filter(e => e && typeof e.raw === 'string') : [];
  return [String(kept.length), ...kept.map(e => `${T(e.raw)} ${wireTok(e.text)} ${typeof e.label === 'string' ? T(e.label) : '-'}`)].join(' ');
};
const activityTok = a => [T(a.id), String(KINDS.indexOf(a.kind)), ASTATUS[a.status], T(a.title), T(a.startedAt), a.action ? ACTION[a.action] : '-',
  OT(a.detail), OB(a.truncated), OI(a.exitCode), OI(a.durationMs), a.diffStat ? `D ${a.diffStat.added} ${a.diffStat.removed}` : '-', OT(a.completedAt),
  OB(a.searchExempt), OB(a.titleCut), OB(a.progressOnly), OT(a.imagePath), OT(a.shellDelegation), OT(a.sessionId), wireTok(a.titleI18n),
  wireTok(a.detailI18n), itemsTok(a.detailItemsI18n)].join(' ');
const RKIND = {rewind: 'w', undo: 'u', apply: 'a'}, RSTAGE = {planned: 'p', writing: 'w', done: 'd', failed: 'f', interrupted: 'i'};
const RESOLVED = {undone: 'u', redone: 'r'};
const markTok = m => [T(m.id), RKIND[m.kind], OT(m.targetTurnId), RSTAGE[m.stage], m.wrote, m.trashed, m.skipped, OI(m.unknown), T(m.at),
  m.resolved ? RESOLVED[m.resolved] : '-'].join(' ');
const folderTok = s => (!s ? '-' : `F ${B(s.missing)} ${OT(s.branch)} ${OT(s.commit)} ${B(s.worktree)}`);

function shaped(fn, item, packet) {
  const out = fn(item) ?? null;
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-TN1', packet};
}
const steerCase = (s, display = s.text) => { DISPLAY = display; return shaped(LAIR.steerOf, s, 's ' + steerTok(s, display)); };
const activityCase = a => shaped(LAIR.activityOf, a, 'a ' + activityTok(a));
const markCase = m => shaped(LAIR.restoreMarkOf, m, 'r ' + markTok(m));
const folderCase = s => shaped(LAIR.folderStatusOf, s, 'f ' + folderTok(s));

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
// Path / address starts (scrub), markdown marks and bold (firstLine), white space, escapes and multi-byte text.
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', '#', '*', '**', '>', '1.',
  'C:', 'c:\\', '\\\\', '~/', 'https://', '/x', '/ ', '가', '😀', 'é', '\u0000', '\u001f', '\u2028', '\u00a0', '\u3000', '\ufeff'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const SCRUB = ['', 'plain', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /'];
const LINES = ['', '\n\n', '  # 제목 **굵게**\n둘째', '- 항목', '> 인용', '12. 번호', '####### 일곱', '**', '\u3000\ufeff a', '😀'.repeat(100),
  'a'.repeat(179) + '😀', 'a'.repeat(148) + '😀😀', 'b'.repeat(200)];
const text = () => pick([...SCRUB, ...LINES, word(int(8)), word(int(40)), word(int(220))]);
const optText = () => (rnd() < 0.4 ? pick([undefined, null]) : text());
const smallInt = () => pick([0, 1, -1, 42, 1500, 9007199254740991, -9007199254740991]);
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991]);
const ts = () => pick(['2026-12-09T03:04:05.000Z', '', 't😀']);
const WIRE_KEYS = ['activity.title', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101)];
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
const scene = () => ({clipId: pick(['c1', '', '😀']), ms: smallInt(), kind: pick(Object.keys(SCENE)), durationMs: smallInt()});
const attachment = () => {
  const a = {id: pick(['a1', '', 'att-😀']), name: pick(['x.png', '', 'n"\\\n']), path: pick(['/tmp/x.png', '', 'C:\\p']), size: smallInt(),
    mode: pick(Object.keys(MODE)), createdAt: pick(['2026-12-09T00:00:00Z', ''])};
  if (rnd() < 0.4) a.scene = scene();
  if (rnd() < 0.4) a.durationMs = pick([smallInt(), null]);
  return a;
};
const steer = () => {
  const s = {id: pick(['s1', '', 'st-😀"']), text: text(), createdAt: ts(), status: pick(Object.keys(SSTATUS))};
  if (rnd() < 0.35) s.delivery = Array.from({length: int(4)}, () => pick(['d1', '', 'del-😀', 'x"\\']));
  if (rnd() < 0.4) s.attachments = Array.from({length: int(3)}, attachment);
  if (rnd() < 0.3) s.cancelled = true;
  return s;
};
const detailItem = () => {
  const r = rnd();
  if (r < 0.08) return pick([null, 'raw', 3, {}, {raw: 5}, {raw: null, label: 'l'}]);
  const e = {raw: text()};
  if (rnd() < 0.5) e.text = wireValue();
  if (rnd() < 0.5) e.label = pick(['앞말', '', '/a/b', 5, null, 'l"']);
  return e;
};
const activity = () => {
  const a = {id: pick(['a1', '', 'act-😀']), kind: pick(KINDS), status: pick(Object.keys(ASTATUS)), title: text(), startedAt: ts()};
  if (rnd() < 0.4) a.action = pick([...Object.keys(ACTION), null]);
  optSet(a, 'detail', rnd() < 0.5 ? undefined : optText());
  for (const k of ['truncated', 'searchExempt', 'titleCut', 'progressOnly']) if (rnd() < 0.3) a[k] = pick([true, false, null]);
  for (const k of ['exitCode', 'durationMs']) if (rnd() < 0.4) a[k] = pick([smallInt(), null]);
  if (rnd() < 0.35) a.diffStat = rnd() < 0.1 ? null : {added: count(), removed: count()};
  for (const k of ['completedAt', 'imagePath', 'shellDelegation', 'sessionId']) optSet(a, k, rnd() < 0.6 ? undefined : pick([ts(), optText()]));
  if (rnd() < 0.35) a.titleI18n = wireValue();
  if (rnd() < 0.35) a.detailI18n = wireValue();
  const r = rnd();
  if (r < 0.4) a.detailItemsI18n = Array.from({length: int(4)}, detailItem);
  else if (r < 0.45) a.detailItemsI18n = pick([null, 'x', {raw: 'r'}, 3]);
  return a;
};
const mark = () => {
  const m = {id: pick(['m1', '', 'op-😀']), kind: pick(Object.keys(RKIND)), title: 'ignored', stage: pick(Object.keys(RSTAGE)),
    wrote: count(), trashed: count(), skipped: count(), at: ts()};
  optSet(m, 'targetTurnId', rnd() < 0.5 ? undefined : pick(['t1', '', null, 'turn-😀']));
  if (rnd() < 0.5) m.unknown = pick([count(), null]);
  if (rnd() < 0.4) m.resolved = pick([...Object.keys(RESOLVED), null]);
  if (rnd() < 0.2) m.afterTurnId = 'not copied';
  return m;
};
const folder = () => {
  if (rnd() < 0.15) return undefined;
  const s = {};
  if (rnd() < 0.4) s.missing = true;
  optSet(s, 'branch', rnd() < 0.5 ? undefined : pick(['main', '', 'lair/a"b', null]));
  optSet(s, 'commit', rnd() < 0.5 ? undefined : pick(['9c3b7bf3', '', null]));
  if (rnd() < 0.4) s.worktree = true;
  return s;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries ----
const s0 = {id: 's', text: '본문', createdAt: 't', status: 'accepted'};
for (const status of Object.keys(SSTATUS)) {
  emit(steerCase({...s0, status}));
  emit(steerCase({...s0, status, cancelled: true}));
  emit(steerCase({...s0, status, delivery: ['d1']}));
  emit(steerCase({...s0, status, delivery: ['d1', 'd2'], cancelled: true, attachments: [attachment()]}));
}
for (const extra of [{delivery: []}, {attachments: []}, {delivery: [], attachments: []}, {text: ''}, {text: '', delivery: Array.from({length: 1234}, (_, i) => 'd' + i)},
  {attachments: [{id: 'a', name: 'n"', path: 'p\\', size: 0, mode: 'reference', createdAt: 't'}, {id: 'b', name: 'n', path: 'p', size: -1, mode: 'copy',
    createdAt: '', scene: {clipId: '', ms: -1, kind: 'start', durationMs: 9007199254740991}, durationMs: 12}]}, {id: '"\\\n\u0001\u2028😀'}])
  emit(steerCase({...s0, ...extra}));
// display: the host's asyncReplyDisplay answer, not item.text
for (const display of [...LINES, '', 'host display', '# 위임 답\n본문']) {
  emit(steerCase(s0, display));
  emit(steerCase({...s0, cancelled: true}, display));
}
// firstLine cut edges (150 / 180 units) and a surrogate pair at the cut point (KD-TN1)
for (let n = 140; n <= 210; n += 1) {
  emit(steerCase({...s0, text: 'a'.repeat(n)}));
  emit(steerCase({...s0, text: 'a'.repeat(n - 1) + '😀😀', cancelled: n % 2 === 0}));
  for (const kind of [KINDS[n % KINDS.length], 'agent']) {
    emit(activityCase({id: 'a', kind, status: 'running', title: 'a'.repeat(n + 30), startedAt: 't'}));
    emit(activityCase({id: 'a', kind, status: 'running', title: 'a'.repeat(n + 29) + '😀😀', startedAt: 't'}));
  }
}
const a0 = {id: 'a', kind: 'command', status: 'completed', title: 'npm test', startedAt: 't'};
for (const kind of KINDS) for (const status of Object.keys(ASTATUS)) emit(activityCase({...a0, kind, status}));
for (const extra of [{action: 'read'}, {action: 'search'}, {action: 'list'}, {action: null}, {detail: ''}, {detail: '/abs (/x)'}, {detail: null},
  {truncated: false}, {truncated: true}, {truncated: null}, {exitCode: 0}, {exitCode: -1}, {exitCode: 9007199254740991}, {durationMs: -9007199254740991},
  {diffStat: {added: 0, removed: 0}}, {diffStat: {added: 9007199254740991, removed: 3}}, {diffStat: null}, {completedAt: ''},
  {searchExempt: false, titleCut: true, progressOnly: false}, {imagePath: '/tmp/x.png', shellDelegation: 'acc"', sessionId: ''},
  {title: ''}, {title: '\n\n  - **굵은** 첫 줄\n둘째'}, {title: '/Users/me/secret'}, {imagePath: null, shellDelegation: null, sessionId: null},
  {action: 'read', detail: 'd', truncated: true, exitCode: 2, durationMs: 5, diffStat: {added: 1, removed: 2}, completedAt: 'c', searchExempt: true,
    titleCut: false, progressOnly: true, imagePath: 'i', shellDelegation: 's', sessionId: 'x', titleI18n: {key: 'k'}, detailI18n: {key: 'd', args: {p: '/a'}},
    detailItemsI18n: [{raw: '/a', text: {key: 'k', args: {p: '/b', n: 1}}, label: 'l'}]}])
  emit(activityCase({...a0, ...extra}));
for (const raw of SCRUB) {
  emit(activityCase({...a0, detail: raw, detailItemsI18n: [{raw, text: {key: 'k', args: {p: raw, n: 2}}, label: raw}]}));
  emit(activityCase({...a0, detailI18n: {key: 'k', args: {p: raw}}}));
}
// scrub's 20-round guard: 19..22 closed paths in a row
for (let n = 18; n <= 22; n++) {
  const many = Array.from({length: n}, (_, i) => `(/p${i})`).join(' ');
  emit(activityCase({...a0, detailItemsI18n: [{raw: many}, {raw: many + ' tail /open'}]}));
}
for (const items of [undefined, null, [], 'x', 3, {raw: 'r'}, [null, 'raw', 3, {}, {raw: 5}, {raw: null}], [{raw: ''}], [{raw: 'r', label: 5}, {raw: 's', label: null}],
  [{raw: 'r', text: null}, {raw: 'r', text: 'k'}, {raw: 'r', text: {key: ''}}], [{raw: 'r'}, null, {raw: 'q', label: ''}]])
  emit(activityCase({...a0, detailItemsI18n: items}));
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null},
  {key: 'k', args: {}}, {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}},
  {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: -Infinity}}, {key: 'k', args: {a: null}},
  {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {b: 1, 2: 'two', a: '(/x)', 1: 1}}, {key: 'k', args: {a: -0}},
  {key: 'k', args: {a: 1e21}}, {key: 'k', args: {a: 1.5e-7}}, {key: 'k', extra: 1}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)},
  {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'}, {key: '"\\\n\u0001'}]) {
  emit(activityCase({...a0, titleI18n: v, detailI18n: v}));
  emit(activityCase({...a0, detailItemsI18n: [{raw: 'r', text: v}]}));
}
const m0 = {id: 'm', kind: 'rewind', title: 't', stage: 'done', wrote: 1, trashed: 2, skipped: 3, at: 't'};
for (const kind of Object.keys(RKIND)) for (const stage of Object.keys(RSTAGE)) emit(markCase({...m0, kind, stage}));
for (const extra of [{targetTurnId: ''}, {targetTurnId: 'u1'}, {targetTurnId: null}, {unknown: 0}, {unknown: null}, {unknown: 9007199254740991},
  {resolved: 'undone'}, {resolved: 'redone'}, {resolved: null}, {wrote: 0, trashed: 0, skipped: 0}, {wrote: 9007199254740991, trashed: 1, skipped: 0},
  {id: '', at: ''}, {id: '"\\😀', targetTurnId: 't', unknown: 4, resolved: 'redone', afterTurnId: 'x'}])
  emit(markCase({...m0, ...extra}));
for (const s of [undefined, null, {}, {missing: true}, {worktree: true}, {branch: ''}, {commit: ''}, {branch: null, commit: null},
  {missing: true, branch: 'main', commit: 'abc', worktree: true}, {branch: 'b"\\', worktree: true}, {commit: 'c', worktree: true}, {missing: true, commit: 'c'}])
  emit(folderCase(s));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.3) { const s = steer(); emit(steerCase(s, rnd() < 0.7 ? s.text : text())); }
  else if (r < 0.7) emit(activityCase(activity()));
  else if (r < 0.85) emit(markCase(mark()));
  else emit(folderCase(folder()));
}
process.stdout.write(rows.join('\n') + '\n');
