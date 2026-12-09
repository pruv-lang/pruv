// LMAP-XD judge: Lair src/remote/phone-shapes.ts at dc75b4738, `turnOf` lines 1073-1171 run as `tailOf(turn, context)`, with the callees
// (put, putI18n, putI18nList, pickSet, appActionLineOf, rewindOf, scrub, docLocOf, webEvidenceOf, evidenceOf) and wire.ts isWireText cut
// line for line from the pinned source. Output rows: lair JSON, spec JSON (well-formed text), `- tail <packet>`.
import {execFileSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {homedir} from 'node:os';
import {join as pathJoin} from 'node:path';
import {stripTypeScriptTypes} from 'node:module';
import {parseArgs} from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {cell: {type: 'string'}, seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = 'dc75b4738';
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const files = Object.fromEntries([PS, WT].map(f => [f, read(f).split('\n')]));
const cut = (f, a, b) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PS, 44, 'function put(target: Json'); expect(PS, 49, 'export function putI18n('); expect(PS, 55, 'export function putI18nList(');
expect(PS, 313, 'function pickSet('); expect(PS, 437, 'function appActionLineOf('); expect(PS, 969, 'function rewindOf(');
expect(PS, 1073, 'if (turn.execution) {'); expect(PS, 1171, '}'); expect(PS, 1172, 'return out;');
expect(PS, 1185, 'const PATH_START ='); expect(PS, 1191, 'export function scrub(text: string): string {');
expect(PS, 1215, 'function docLocOf('); expect(PS, 1242, 'export function evidenceOf('); expect(PS, 1264, '}');
expect(WT, 39, 'export function isWireText(');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 55, 62], [PS, 313, 317], [PS, 437, 445], [PS, 969, 976], [PS, 1185, 1213], [PS, 1215, 1220],
  [PS, 1222, 1239], [PS, 1242, 1264], [WT, 39, 46], [PS, 1073, 1171]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}
const helpers = CUTS.slice(0, -1).map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const code = `${helpers}\nfunction tailOf(turn: any, context: any) {\nconst out: Json = {};\n${cut(PS, 1073, 1171)}\nreturn out;\n}`;
const LAIR = new Function(`${stripTypeScriptTypes(code)}\nreturn {tailOf};`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- copied from bench/l3/evidview/judge.mjs: evidence packet tokens and random generators ----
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
// A `fooI18n` list: `-` when it is not an array, else the slots (n null, b refused by the typeof reads, or a wire token).
const slotTok = x => (x === null ? 'n' : wireTok(x) === '-' ? 'b' : wireTok(x));
const listTok = v => (Array.isArray(v) ? `L ${v.length}${v.map(x => ' ' + slotTok(x)).join('')}` : '-');
const strs = list => `${list.length}${list.map(t => ' ' + T(t)).join('')}`;
const KIND = {pdf: 'p', docx: 'd', xlsx: 'x', csv: 'c', text: 't', image: 'i', unknown: 'u', unsupported: 's'};
const ORIGIN = {request: 'r', project: 'p'};
const MODE = {full: 'f', search: 's'};
const CONTROL = {enforced: 'e', 'search-only': 's', none: 'n'};
const STATUS = {ok: 'o', empty: 'e', failed: 'f', unknown: 'u'};
const STATE = {opened: 'o', listed: 'l', 'open-failed': 'f', 'open-unknown': 'u', 'same-host': 's', trimmed: 't', unknown: 'k'};
const REASON = {changed: 'c', missing: 'm', removed: 'r', unavailable: 'u'};
const locTok = l => {
  switch (l.kind) {
    case 'page': return `P ${l.page}`;
    case 'block': return `B ${l.from} ${l.to}`;
    case 'cells': return `C ${T(l.sheet)} ${T(l.range)} ${l.row1} ${l.row2} ${l.col1} ${l.col2}`;
    case 'lines': return `L ${l.from} ${l.to}`;
    case 'image': return 'I';
    default: throw new Error('loc');
  }
};
const sourceTok = s => [s.n, T(s.name), KIND[s.kind], ORIGIN[s.origin], OT(s.attachmentId), OT(s.projectId), OT(s.sourceId), MODE[s.mode], s.included, s.total,
  strs(s.omitted ?? []), listTok(s.omittedI18n), strs(s.notes ?? []), listTok(s.notesI18n)].join(' ');
const citeTok = c => [c.s, c.c, locTok(c.loc), OT(c.turnId)].join(' ');
const skippedTok = k => [T(k.name), ORIGIN[k.origin], T(k.reason), wireTok(k.reasonI18n)].join(' ');
const searchTok = s => [s.i, T(s.q), STATUS[s.status], OT(s.error)].join(' ');
const wsourceTok = s => [s.n, T(s.url), T(s.host), OT(s.title), B(s.outOfScope)].join(' ');
const wciteTok = c => [T(c.url), STATE[c.state], c.ref ? `R ${c.ref.n} ${OT(c.ref.turnId)}` : '-', B(c.outOfScope)].join(' ');
const droppedTok = d => (d ? `D ${OI(d.searches)} ${OI(d.sources)} ${OI(d.cited)}` : '-');
const webTok = w => (w ? ['V', B(w.policy.off === true), w.policy.sites ? `1 ${strs(w.policy.sites)}` : '0', CONTROL[w.policy.control],
  w.searches.length, ...w.searches.map(searchTok), w.sources.length, ...w.sources.map(wsourceTok), w.cited.length, ...w.cited.map(wciteTok), droppedTok(w.dropped)].join(' ') : '-');
const evidenceTok = e => ['e', e.sources.length, ...e.sources.map(sourceTok), e.cited.length, ...e.cited.map(citeTok), strs(e.unknown), OI(e.citedDropped), OI(e.itemsDropped),
  OI(e.sourcesDropped), (e.skipped ?? []).length, ...(e.skipped ?? []).map(skippedTok), webTok(e.web)].join(' ');
// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', '#', '**', '가', '😀', 'é', '\u0000', '\u001f',
  '\u007f', ' ', ' ', ' ', '　', '﻿', '{', '}', 'http://', 'C:\\', '/Users/'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const PATHY = ['/abs/path', '파일 /Users/me/a b.txt 를 못 씀', '(/Users/me/x (y)/z) 뒤', '"/a/b" 뒤', "'C:\\Users\\x' 뒤", 'see https://example.com/a?b=1 now', 'at ~/x/y',
  'a / b', 'a/b', '//host/share', '\\\\srv\\share', 'x:/y', 'k=/v', '[/p]', ',/p', ':/p', '(/p', '(/p(q)', '"/p', 'a "/p" b "/q" c', '/', ' / ', 'a /b c', 'ftp://x',
  '1:// y', 'a+b.c://z', '/p'.repeat(30) + ' tail', Array.from({length: 25}, (_, i) => `("/p${i}")`).join(' ')];
const text = () => pick(['', 'plain', 'x"\\\n', '😀', 'k'.repeat(300), word(int(8)), word(int(40)), pick(PATHY), pick(PATHY), pick(PATHY), pick(PATHY), 'pre ' + pick(PATHY) + ' post']);
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const optU = () => (rnd() < 0.5 ? undefined : text());
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991, 1234567890123]);
const WIRE_KEYS = ['wire.k', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', '(/a/b) c', '"/p" q', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined, 'a'.repeat(150), 'x '.repeat(20) + '/p'];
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
const wireOrNull = () => (rnd() < 0.3 ? null : wireValue());
// A `fooI18n` list for a raw list of length n: usually the same length, sometimes not, sometimes absent or not an array.
const i18nList = n => {
  const r = rnd();
  if (r < 0.25) return undefined;
  if (r < 0.3) return pick([null, 'x', {}, 7]);
  const len = r < 0.45 ? Math.max(0, n + pick([-1, 1, 2])) : n;
  return Array.from({length: len}, () => wireOrNull());
};
const locs = () => pick([{kind: 'page', page: count()}, {kind: 'block', from: count(), to: count()}, {kind: 'lines', from: count(), to: count()}, {kind: 'image'},
  {kind: 'cells', sheet: text(), range: pick(['A1:B2', '', 'a"b']), row1: count(), row2: count(), col1: count(), col2: count()}]);
const mkSource = n => {
  const s = {n, name: text(), kind: pick(Object.keys(KIND)), origin: pick(Object.keys(ORIGIN)), sourceVersion: 'v', version: 'w', mode: pick(Object.keys(MODE)), included: count(), total: count(),
    omitted: Array.from({length: int(4)}, text), notes: Array.from({length: int(4)}, text)};
  for (const k of ['attachmentId', 'projectId', 'sourceId']) if (rnd() < 0.5) s[k] = optText();
  const oi = i18nList(s.omitted.length), ni = i18nList(s.notes.length);
  if (oi !== undefined) s.omittedI18n = oi;
  if (ni !== undefined) s.notesI18n = ni;
  return s;
};
const cite = () => { const c = {s: count(), c: count(), loc: locs()}; if (rnd() < 0.5) c.turnId = optText(); if (c.turnId === undefined) delete c.turnId; return c; };
const skipped = () => { const k = {name: text(), origin: pick(Object.keys(ORIGIN)), reason: text()}; const w = wireValue(); if (w !== undefined) k.reasonI18n = w; return k; };
const web = () => {
  const w = {policy: {control: pick(Object.keys(CONTROL))}, searches: [], sources: [], cited: []};
  if (rnd() < 0.4) w.policy.off = true;
  if (rnd() < 0.5) w.policy.sites = Array.from({length: int(4)}, text);
  for (let i = 0, n = int(4); i < n; i++) { const s = {i: i + 1, q: text(), status: pick(Object.keys(STATUS))}; if (rnd() < 0.5) s.error = optU(); if (s.error === undefined) delete s.error; w.searches.push(s); }
  for (let i = 0, n = int(4); i < n; i++) {
    const s = {n: i + 1, url: text(), host: text(), from: [1]};
    if (rnd() < 0.5) s.title = optU();
    if (s.title === undefined) delete s.title;
    if (rnd() < 0.3) s.outOfScope = true;
    w.sources.push(s);
  }
  for (let i = 0, n = int(4); i < n; i++) {
    const c = {url: text(), state: pick(Object.keys(STATE))};
    if (rnd() < 0.5) { c.ref = {n: count()}; if (rnd() < 0.5) c.ref.turnId = optText(); if (c.ref.turnId === undefined) delete c.ref.turnId; }
    if (rnd() < 0.3) c.outOfScope = true;
    w.cited.push(c);
  }
  if (rnd() < 0.5) { w.dropped = {}; for (const k of ['searches', 'sources', 'cited']) if (rnd() < 0.5) w.dropped[k] = count(); }
  return w;
};
const evidence = () => {
  const e = {sources: Array.from({length: int(4)}, (_, i) => mkSource(i + 1)), items: [], cited: Array.from({length: int(4)}, cite), unknown: Array.from({length: int(3)}, text)};
  for (const k of ['citedDropped', 'itemsDropped', 'sourcesDropped']) if (rnd() < 0.3) e[k] = count();
  if (rnd() < 0.6) e.skipped = Array.from({length: int(4)}, skipped);
  if (rnd() < 0.5) e.web = web();
  return e;
};
// ---- turn packet (the order of the harness reader) ----
const opt = (v, f) => (v === undefined || v === null ? '-' : f(v));
const list = (v, f) => [v.length, ...v.map(f)].join(' ');
const has = (v, f) => (v ? `1 ${f(v)}` : '0');
const recTok = r => [T(r.id), T(r.action), T(r.summary), T(r.at), B(r.ok), B(r.auto),
  r.display ? ['D', opt(r.display.effect, x => x), opt(r.display.outcome, x => x), OT(r.display.detail), wireTok(r.display.detailI18n)].join(' ') : '-'].join(' ');
const execTok = e => [e.engine, T(e.model), T(e.projectPath), e.sandbox, opt(e.account, a => `A ${T(a.id)} ${T(a.name)}`), OT(e.engineLoginName),
  opt(e.approval, x => x), e.effort === undefined ? 'a' : e.effort === null ? 'n' : T(e.effort), opt(e.mode, x => x)].join(' ');
const handTok = h => [h.mode, strs(h.from), h.turns, h.omitted, opt(h.clipped, B), h.decisions, h.attachments, h.chars, opt(h.recovered, B),
  opt(h.summary, s => ['S', T(s.compactionId), T(s.engine), s.covers, s.chars, B(s.kind), OI(s.skipped)].join(' ')),
  opt(h.restart, r => ['R', T(r.compactionId), T(r.engine), r.turns, r.documents, r.chars].join(' ')),
  OI(h.importedSkipped), opt(h.importedSummary, s => ['I', T(s.compactionId), T(s.engine), s.chars].join(' '))].join(' ');
const askTok = a => ['K', T(a.id), T(a.next), OT(a.reason), list(a.documents, d => [T(d.name), T(d.path), d.source, opt(d.mode, x => x)].join(' ')),
  T(a.askedAt), a.state, OT(a.stateReason)].join(' ');
const cpTok = c => [c.files ? `1 ${list(c.files, f => [T(f.path), f.kind, OI(f.added), OI(f.removed), f.source, B(f.uncertain)].join(' '))}` : '0 0',
  OI(c.filesDropped), B(c.filesPartial),
  list(c.crossEdits || [], x => [T(x.sessionId), OT(x.turnId), T(x.title), x.kind, B(x.temporary), x.paths ? `1 ${strs(x.paths)}` : '0 0', OI(x.more)].join(' ')),
  OT(c.before), Array.isArray(c.kept?.entries) ? c.kept.entries.length : 0, OT(c.beforeMissing), T(c.dir), OT(c.worktreeId)].join(' ');
function turnTok(t, ctx) {
  return [
    has(t.execution, execTok),
    t.engineModels ? `1 ${strs(t.engineModels)}` : '0',
    opt(t.context, c => `C ${c.tokens} ${c.max}`),
    has(t.handoff, handTok),
    opt(t.relocated, r => `L ${T(r.from)} ${T(r.to)}`),
    has(t.delivery, d => [strs(d.delegationIds), d.chars, strs(d.childIds || [])].join(' ')),
    list(t.appActions || [], recTok),
    list(t.asyncQuestions || [], a => [T(a.id), T(a.at), OT(a.text), list(a.questions, q => `${T(q.title)} ${q.options ? `1 ${strs(q.options)}` : '0 0'}`)].join(' ')),
    opt(t.restartAsk, askTok),
    has(t.plan, p => [T(p.text), T(p.hash), p.status, p.source, T(p.createdAt), OT(p.executionTurnId)].join(' ')),
    OT(t.planOf), OT(t.reviseOf),
    opt(t.copiedFrom, c => `F ${T(c.sessionId)} ${T(c.turnId)}`),
    opt(t.imported, m => `M ${m.engine} ${OI(m.tools)} ${B(m.clipped)}`),
    opt(t.sentFrom, s => ['S', s.via, OT(s.deviceName), T(s.sessionId || ''), OT(s.sessionTitle), OI(s.chainCount)].join(' ')),
    has(t.checkpoint, cpTok),
    opt(t.answerLanguage, l => ['A', l.code, T(l.name), l.reason, opt(l.changedFrom, x => x)].join(' ')),
    has(t.memory, m => [m.state, opt(m.reason, x => x), m.items ? m.items.length : '-'].join(' ')),
    list(t.memoryCandidates || [], c => [T(c.key), T(c.text), c.scope, OT(c.projectId), OT(c.sensitive), OT(c.expiresAt)].join(' ')),
    B(t.memoryAuto === true),
    has(t.rules, r => [T(r.app.version), r.app.chars, r.files ? `1 ${list(r.files, f => [T(f.path), f.kind, OT(f.label), OI(f.tokens)].join(' '))}` : '0 0', OT(r.memoryDir)].join(' ')),
    opt(ctx, c => `X ${T(c.projectPath)} ${OT(c.worktreeId)}`),
    t.evidence ? `1 ${evidenceTok(t.evidence).slice(2)}` : '0',
  ].join(' ');
}

// ---- generators: `g` decides text, presence, list length and enum member, so fixed and random cases share one builder ----
const ENUMS = {
  engine: ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'],
  sandbox: ['read-only', 'none', 'workspace-write', 'full-access'], approval: ['ask', 'workspace', 'full'], mode: ['execute', 'plan', 'research'],
  hmode: ['full', 'delta'], effect: ['read', 'view', 'change'], outcome: ['done', 'accepted', 'blocked', 'conflict', 'partial', 'failed', 'unknown'],
  docSource: ['attachment', 'result', 'project'], attMode: ['reference', 'copy'],
  ask: ['pending', 'started', 'done', 'skipped', 'failed', 'interrupted', 'cancelled'], planStatus: ['pending', 'approved', 'dismissed', 'superseded'],
  planSource: ['exit-plan', 'answer'], importEngine: ['claude', 'codex', 'grok', 'opencode', 'qwen'], via: ['local', 'remote', 'ai'],
  fkind: ['added', 'deleted', 'modified'], fsource: ['both', 'observed', 'engine'], xkind: ['both', 'unsure', 'command', 'terminal', 'temporary'],
  lang: ['ko', 'en', 'ja', 'zh'], langReason: ['setting', 'screen', 'written', 'previous'], mstate: ['sent', 'withdrawn', 'off'],
  mreason: ['temporary', 'session-off', 'empty'], scope: ['global', 'project', 'session'], rkind: ['user', 'project', 'local', 'managed', 'memory', 'other'],
};
// Absent keys stay absent (never `key: undefined`), so the handoff spread matches the stored object.
const obj = pairs => Object.fromEntries(pairs.filter(([, v]) => v !== undefined));
function mkTurn(g) {
  const t = () => g.text(), o = f => (g.has() ? f() : undefined), e = k => g.pick(ENUMS[k]), n = () => g.num();
  const arr = f => Array.from({length: g.len()}, f), strsOf = () => arr(t), yes = () => o(() => true), flag = () => g.has();
  const checkpoint = () => obj([['key', 'k'], ['dir', g.dir()], ['worktreeId', o(g.wt)], ['before', o(() => g.maybeEmpty())], ['kept', o(() => ({entries: arr(() => ({}))}))],
    ['beforeMissing', o(() => g.maybeEmpty())],
    ['files', o(() => arr(() => obj([['path', t()], ['kind', e('fkind')], ['added', o(n)], ['removed', o(n)], ['source', e('fsource')], ['uncertain', yes()]])))],
    ['filesDropped', o(n)], ['filesPartial', yes()],
    ['crossEdits', o(() => arr(() => obj([['sessionId', t()], ['turnId', o(t)], ['title', t()], ['kind', e('xkind')], ['temporary', g.rare() ? true : undefined],
      ['paths', o(strsOf)], ['more', o(n)]])))]]);
  const turn = obj([
    ['execution', o(() => obj([['engine', e('engine')], ['model', t()], ['projectPath', t()], ['approvalPolicy', 'on-request'], ['sandbox', e('sandbox')],
      ['approval', o(() => e('approval'))], ['account', o(() => ({id: t(), name: t()}))], ['engineLoginName', o(t)],
      ['effort', o(() => (g.rare() ? null : t()))], ['mode', o(() => (g.rare() ? e('mode') : 'execute'))], ['speed', o(t)]]))],
    ['engineModels', o(strsOf)],
    ['context', o(() => ({tokens: n(), max: n()}))],
    ['handoff', o(() => obj([['mode', e('hmode')], ['from', strsOf()], ['turns', n()], ['omitted', n()], ['clipped', o(flag)], ['decisions', n()], ['attachments', n()],
      ['chars', n()], ['recovered', o(flag)],
      ['summary', o(() => obj([['compactionId', t()], ['engine', t()], ['covers', n()], ['chars', n()], ['kind', o(() => 'summary')], ['skipped', o(n)]]))],
      ['restart', o(() => ({compactionId: t(), engine: t(), turns: n(), documents: n(), chars: n()}))],
      ['importedSkipped', o(n)], ['importedSummary', o(() => ({compactionId: t(), engine: t(), chars: n()}))], ['text', o(t)]]))],
    ['relocated', o(() => ({from: t(), to: t()}))],
    ['delivery', o(() => obj([['delegationIds', strsOf()], ['chars', n()], ['childIds', o(strsOf)], ['text', o(t)]]))],
    ['appActions', o(() => arr(() => obj([['id', t()], ['action', t()], ['summary', t()], ['at', t()], ['ok', flag()], ['auto', flag()],
      ['display', o(() => obj([['effect', o(() => e('effect'))], ['outcome', o(() => e('outcome'))], ['detail', o(t)], ['detailI18n', o(() => g.wire())]]))]])))],
    ['asyncQuestions', o(() => arr(() => obj([['id', t()], ['at', t()], ['text', o(t)], ['questions', arr(() => obj([['title', t()], ['options', o(strsOf)]]))]])))],
    ['restartAsk', o(() => obj([['id', t()], ['next', t()], ['reason', o(t)], ['kind', o(() => 'batch')], ['afterWork', yes()],
      ['documents', arr(() => obj([['name', t()], ['path', t()], ['source', e('docSource')], ['mode', o(() => e('attMode'))]]))],
      ['askedAt', t()], ['state', e('ask')], ['stateReason', o(t)]]))],
    ['plan', o(() => obj([['text', t()], ['hash', t()], ['status', e('planStatus')], ['source', e('planSource')], ['createdAt', t()], ['executionTurnId', o(t)]]))],
    ['planOf', o(t)], ['reviseOf', o(t)],
    ['copiedFrom', g.rare() ? {sessionId: t(), turnId: t()} : undefined],
    ['imported', g.rare() ? obj([['engine', e('importEngine')], ['tools', o(n)], ['clipped', yes()]]) : undefined],
    ['sentFrom', o(() => {
      const via = e('via');
      if (via === 'local') return obj([['via', via], ['scheduled', yes()]]);
      if (via === 'remote') return obj([['via', via], ['deviceId', 'd'], ['deviceName', o(t)]]);
      return obj([['via', via], ['sessionId', t()], ['turnId', 'u'], ['sessionTitle', o(t)], ['chainId', 'c'], ['chainCount', n()]]);
    })],
    ['checkpoint', o(checkpoint)],
    ['answerLanguage', o(() => obj([['code', e('lang')], ['name', t()], ['reason', e('langReason')], ['changedFrom', o(() => e('lang'))]]))],
    ['evidence', o(() => g.evidence())],
    ['memory', o(() => obj([['state', e('mstate')], ['reason', o(() => e('mreason'))], ['items', o(() => arr(() => ({})))]]))],
    ['memoryCandidates', o(() => arr(() => obj([['key', t()], ['text', t()], ['scope', e('scope')], ['projectId', o(t)], ['sensitive', o(t)], ['rule', yes()], ['expiresAt', o(t)]])))],
    ['memoryAuto', o(flag)],
    ['rules', o(() => obj([['app', {version: t(), chars: n(), narration: true}],
      ['files', o(() => arr(() => obj([['path', t()], ['kind', e('rkind')], ['label', o(t)], ['tokens', o(n)]])))], ['memoryDir', o(t)]]))],
  ]);
  return turn;
}
const CTX = [undefined, {projectPath: '/p'}, {projectPath: '/p', worktreeId: ''}, {projectPath: '/p', worktreeId: 'w'}, {projectPath: '/q'}];
const rows = [];
let fixed = 0;
function emit(turn, ctx) {
  const out = LAIR.tailOf(turn, ctx);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  if (spec !== lair) throw new Error('unexpected lone surrogate');
  rows.push([JSON.stringify(lair), JSON.stringify(spec), `- tail ${turnTok(turn, ctx)}`].join('\t'));
}

// ---- fixed cases ----
const evOf = (text, len) => ({
  sources: Array.from({length: len}, (_, i) => ({n: i + 1, name: text, kind: 'pdf', origin: 'request', mode: 'full', included: 1, total: 2, omitted: [text], notes: [text]})),
  cited: Array.from({length: len}, (_, i) => ({s: 1, c: i, loc: {kind: 'page', page: 1}, turnId: text})), unknown: [text],
  skipped: [{name: text, origin: 'project', reason: text}],
  web: {policy: {control: 'enforced', sites: [text]}, searches: [{i: 1, q: text, status: 'failed', error: text}], sources: [{n: 1, url: text, host: text, title: text}], cited: [{url: text, state: 'opened'}]},
});
function steady({text = 'v', has = true, len = 1, rare = false, num = 3, k = 0, wire = {key: 'k', args: {a: 1}}, evidence} = {}) {
  let i = k;
  return {text: () => text, has: () => has, rare: () => rare, len: () => len, num: () => num, pick: l => l[i++ % l.length], dir: () => '/p', wt: () => 'w',
    maybeEmpty: () => text, wire: () => wire, evidence: () => evidence || evOf(text, len)};
}
const one = (g, ctx) => { emit(mkTurn(g), ctx); fixed++; };
const SPECIAL = [...Array.from({length: 32}, (_, c) => String.fromCharCode(c)), '"', '\\', ' ', ' '];
// every text field holds each special character: all present, then the same with the rare branches (copied / imported / temporary / null effort).
for (const ch of SPECIAL) for (const rare of [false, true]) for (const k of [0, 1, 2]) one(steady({text: `a${ch}b`, rare, k, wire: {key: `k${ch}`, args: {[`n${ch}`]: `/x ${ch}`}}}), CTX[1]);
// flag-only: nothing set; everything set with empty lists; every list empty; every enum member.
for (const ctx of CTX) { emit({}, ctx); fixed++; }
for (const rare of [false, true]) for (let k = 0; k < 12; k++) for (const len of [0, 1, 2]) one(steady({rare, k, len}), CTX[k % CTX.length]);
for (const text of ['', ' ', '/Users/me/x', '(/a/b) c', '한글 😀']) for (const num of [0, 9007199254740991]) for (const len of [0, 2]) one(steady({text, num, len, k: num ? 1 : 2}), CTX[2]);
const base = () => ({engine: 'codex', model: 'm', projectPath: '/p', approvalPolicy: 'on-request', sandbox: 'none'});
const cp = extra => ({key: 'k', dir: '/p', before: 'b', ...extra});
for (const t of [
  {execution: {...base(), mode: 'plan'}}, {execution: {...base(), effort: null}}, {execution: {...base(), effort: ''}}, {execution: {...base(), engineLoginName: ''}},
  {execution: {...base(), account: {id: '', name: ''}, engineLoginName: 'x'}}, {imported: {engine: 'qwen', tools: 0}}, {imported: {engine: 'claude', tools: 1, clipped: true}},
  {sentFrom: {via: 'ai', sessionId: '', turnId: 't', chainId: 'c', chainCount: 0}}, {memory: {state: 'off', items: []}}, {memory: {state: 'off'}},
  {handoff: {mode: 'full', from: [], turns: 0, omitted: 0, clipped: false, decisions: 0, attachments: 0, chars: 0, recovered: false, text: 'x'}},
  {delivery: {delegationIds: [], chars: 0, childIds: []}}, {appActions: []}, {asyncQuestions: []}, {asyncQuestions: [{id: 'i', at: 'a', questions: [{title: 't', options: []}]}]},
  {engineModels: []}, {memoryCandidates: []}, {memoryAuto: false}, {planOf: '', reviseOf: ''}, {rules: {app: {version: '', chars: 0}, files: []}}, {rules: {app: {version: '1', chars: 1}}},
  {checkpoint: cp({filesDropped: 3, filesPartial: true})}, {checkpoint: cp({files: [], filesDropped: 0})}, {checkpoint: cp({crossEdits: []})},
  {checkpoint: cp({crossEdits: [{sessionId: 's', title: 't', kind: 'both', paths: []}, {sessionId: 's', title: 't', kind: 'temporary'}, {sessionId: 's', title: 't', kind: 'unsure', temporary: true}]})},
  {execution: base(), checkpoint: cp({})}, {execution: base()}, {checkpoint: cp({})},
  {execution: {...base(), mode: 'research'}, checkpoint: cp({})}, {execution: {...base(), mode: 'execute'}, checkpoint: cp({})},
  {execution: base(), checkpoint: cp({before: ''})}, {execution: base(), checkpoint: cp({before: undefined, beforeMissing: '디스크 "x"'})},
  {execution: base(), checkpoint: cp({before: '', beforeMissing: ''})}, {execution: base(), checkpoint: cp({before: undefined, kept: {entries: [{}]}})},
  {execution: base(), checkpoint: cp({before: undefined, kept: {entries: []}, beforeMissing: 'm'})}, {execution: base(), checkpoint: cp({dir: '/q'})},
  {execution: base(), checkpoint: cp({worktreeId: 'w'})}, {execution: base(), checkpoint: cp({worktreeId: ''})},
  {execution: base(), checkpoint: cp({}), copiedFrom: {sessionId: 's', turnId: 't'}}, {execution: base(), checkpoint: cp({}), imported: {engine: 'codex'}},
  {evidence: {sources: [], cited: [], unknown: []}},
]) for (const ctx of CTX) { emit(JSON.parse(JSON.stringify(t)), ctx); fixed++; }

// ---- perf cells: one turn each, printed as a packet for `runner perf` ----
function cellTurn(name) {
  const base = {engine: 'codex', model: 'gpt-5.5-codex', projectPath: '/Users/me/Projects/app', approvalPolicy: 'on-request', sandbox: 'workspace-write'};
  const plan = {text: '## Plan\n1. Read the failing test\n2. Fix the parser\n3. Run the suite again\n'.repeat(4), hash: 'a1b2c3d4e5f60718', status: 'approved', source: 'exit-plan', createdAt: '2026-12-01T10:00:00.000Z', executionTurnId: 'turn-0042'};
  const execution = {...base, account: {id: 'acc_8ff6d2f06428d564', name: 'work'}, approval: 'workspace', effort: 'high', mode: 'plan'};
  if (name === 'S') return {execution, plan};
  const g = steady({text: 'src/remote/phone-shapes.ts: 12 lines changed', len: name === 'M' ? 5 : 1});
  const turn = mkTurn(g);
  if (name === 'M') return {...turn, checkpoint: {...turn.checkpoint, before: 'abc123'}};
  const n = (list, count) => Array.from({length: count}, (_, i) => list[i % list.length]);
  return {execution, plan, appActions: n(turn.appActions, 50), asyncQuestions: n(turn.asyncQuestions, 20),
    checkpoint: {...turn.checkpoint, before: 'abc123', files: n(turn.checkpoint.files, 100), crossEdits: n(turn.checkpoint.crossEdits, 20)},
    evidence: evOf('src/remote/phone-shapes.ts: 12 lines changed', 20)};
}
if (values.cell) {
  process.stdout.write(`- tail ${turnTok(cellTurn(values.cell), {projectPath: '/p', worktreeId: 'w'})}\n`);
  process.exit(0);
}

// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const p = pick([0.2, 0.5, 0.8, 1]), longest = pick([1, 2, 4]);
  emit(mkTurn({text, has: () => rnd() < p, rare: () => rnd() < 0.2, len: () => int(longest + 1), num: count, pick, dir: () => pick(['/p', '/p', '/q', '']),
    wt: () => pick(['', 'w', 'x']), maybeEmpty: () => (rnd() < 0.3 ? '' : text()), wire: () => wireValue(), evidence: () => evidence()}), pick(CTX));
}
process.stderr.write(`fixed ${fixed}\n`);
process.stdout.write(rows.join('\n') + '\n');
