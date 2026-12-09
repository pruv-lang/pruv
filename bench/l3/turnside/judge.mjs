// LMAP-WV judge: Lair src/remote/phone-shapes.ts at dc75b4738 (put, settingsProposalItemOf, settingsProposalOf, draftOf, rewindOf,
// delegationFileOf, turnContextOf; PATH_START / scrub ride along because the proposal item names scrub), exact line cuts run as Lair.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <fields>". Every row answers one text: `p` the JSON.stringify of
// settingsProposalOf, `d` of draftOf, `c` of turnContextOf (`-` when Lair answers undefined), `r` of rewindOf (`-` for undefined) after the
// same turnContextOf, `f` of delegationFileOf. Host scope (both lanes alike): the settings catalog (`isSettingId` / `SETTINGS`: a fixed
// fake table here; the packet carries the `def` the host would pass), the `open.state.session` walk, `kept.entries` read as a length (0
// when absent or not an array), the `beforeMissing` / moved reason texts (the verdict enum is rendered by the harness), and the fields the
// shapers never read. The spec lane is the well-formed (toWellFormed) text; scrub never cuts mid-pair, so the two lanes always agree.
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
const PS = 'src/remote/phone-shapes.ts', PIN = 'dc75b4738';
const SHA = {[PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59'};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const text0 = read(PS);
const sha = createHash('sha256').update(text0).digest('hex');
if (sha !== SHA[PS]) throw new Error(`${PS} sha256 ${sha} is not the pinned ${SHA[PS]}`);
const lines = text0.split('\n');
const cut = (a, b = a) => lines.slice(a - 1, b).join('\n');
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`${PS}:${n} is not ${text}`); };
expect(44, 'function put(target: Json, key: string, value: unknown): void {'); expect(46, '}');
expect(564, 'function settingsProposalItemOf('); expect(579, '}');
expect(581, 'function settingsProposalOf('); expect(585, '}');
expect(596, 'export function draftOf('); expect(598, '}');
expect(969, 'function rewindOf('); expect(976, '}');
expect(1015, 'export function delegationFileOf('); expect(1019, '}');
expect(1022, 'export function turnContextOf('); expect(1026, '}');
expect(1185, 'const PATH_START = ');
expect(1191, 'export function scrub(text: string): string {'); expect(1213, '}');
const CUTS = [[44, 46], [564, 579], [581, 585], [596, 598], [969, 976], [1015, 1019], [1022, 1026], [1185, 1185], [1191, 1213]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [PS, cut(a, b)])));
  process.exit(0);
}

// The host's settings catalog (src/shared/settings-catalog.ts 94-132) is a fixed fake: apply / page / row only.
const FAKE = `const SETTINGS = {'a.req': {apply: 'request', page: 'general'}, 'b.open': {apply: 'open', page: 'engines', row: 'r1'},
  'c.open': {apply: 'open', page: 'mcp'}, 'd.open': {apply: 'open', page: 'notify', row: ''}, 'e.req': {apply: 'request', page: 'speech', row: 'rx'}};
const isSettingId = id => Object.hasOwn(SETTINGS, id);`;
const code = FAKE + '\n' + CUTS.map(([a, b]) => cut(a, b)).join('\n').replace(/^export /gm, '');
const LAIR = new Function(`${stripTypeScriptTypes(code)}\nreturn {settingsProposalOf, draftOf, rewindOf, delegationFileOf, turnContextOf};`)();
const DEFS = {'a.req': {apply: 'request', page: 'general'}, 'b.open': {apply: 'open', page: 'engines', row: 'r1'}, 'c.open': {apply: 'open', page: 'mcp'},
  'd.open': {apply: 'open', page: 'notify', row: ''}, 'e.req': {apply: 'request', page: 'speech', row: 'rx'}};
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const SV = v => (v === undefined ? '-' : typeof v === 'boolean' ? `B ${B(v)}` : `S ${T(v)}`);
const defTok = id => { const d = Object.hasOwn(DEFS, id) ? DEFS[id] : undefined; return d ? `D ${d.apply} ${T(d.page)} ${OT(d.row)}` : '-'; };
const targetTok = t => (t ? `T ${OT(t.sessionId)} ${OT(t.projectId)}` : '-');
const itemTok = i => [T(i.id), defTok(i.id), i.risk, T(i.reason), i.state, SV(i.from), SV(i.to), SV(i.actual), i.needs ?? '-', i.problem ?? '-', OT(i.detail), OT(i.at),
  targetTok(i.target)].join(' ');
const sessTok = s => (s ? `S ${T(s.projectPath)} ${OT(s.worktreeId)} ${B(s.instructionLanguage === 'en')} ${B(s.settingsAssistant === true)} ` +
  `${s.runAs ? `R ${T(s.runAs.personId)} ${T(s.runAs.name)}` : '-'}` : '-');
const ckptTok = c => (c ? `K ${OT(c.before)} ${Array.isArray(c.kept?.entries) ? c.kept.entries.length : 0} ${OT(c.beforeMissing)} ${T(c.dir)} ${OT(c.worktreeId)}` : '-');

function shaped(spec0, lair0, packet) {
  const spec = spec0 === undefined ? '-' : JSON.stringify(wf(spec0)), lair = lair0 === undefined ? '-' : JSON.stringify(lair0);
  return {spec, lair, tag: spec === lair ? '-' : 'KD-?', packet};
}
const proposalCase = p => shaped(LAIR.settingsProposalOf(p), LAIR.settingsProposalOf(p),
  `p ${T(p.id)} ${T(p.turnId)} ${T(p.createdAt)} ${OT(p.note)} ${OT(p.topic)} ${OT(p.revertedAt)} ${p.items.length}${p.items.map(i => ' ' + itemTok(i)).join('')}`);
const draftCase = d => shaped(LAIR.draftOf(d), LAIR.draftOf(d), d ? `d D ${T(d.text)} ${d.revision}` : 'd -');
const open = s => ({state: s ? {session: s} : {}});
const contextCase = s => shaped(LAIR.turnContextOf(open(s)), LAIR.turnContextOf(open(s)), `c ${sessTok(s)}`);
const rewindCase = (turn, s) => {
  const ctx = LAIR.turnContextOf(open(s));
  return shaped(LAIR.rewindOf(turn, ctx), LAIR.rewindOf(turn, ctx),
    `r ${B(!!turn.copiedFrom)} ${B(turn.imported === true)} ${turn.execution?.mode === undefined ? '-' : turn.execution.mode === 'execute' ? 'E' : 'O'} ${B(!!turn.execution)} ` +
    `${ckptTok(turn.checkpoint)} ${sessTok(s)}`);
};
const fileCase = f => shaped(LAIR.delegationFileOf(f), LAIR.delegationFileOf(f),
  `f ${T(f.path)} ${f.kind} ${T(f.before)} ${T(f.after)} ${B(f.viewable)} ${OT(f.reason)}`);

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
// Path / address starts and their boundaries (scrub), escapes and multi-byte text.
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', 'C:', 'c:\\', '\\\\',
  '~/', 'https://', 'a+b.c-d://', '1a://', '/x', '/ ', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', '\b', '\f', '\r', '\u2028', '\u00a0', '\u3000', '\ufeff'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const SCRUB = ['', 'plain error', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  'EACCES: permission denied, open \'/Users/me/.lair/x.json\'', '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /', '/a '.repeat(19), '/a '.repeat(21), '(/a) '.repeat(22)];
const text = () => pick([...SCRUB, word(int(8)), word(int(40)), word(int(120))]);
const optText = () => (rnd() < 0.4 ? undefined : text());
const IDS = ['a.req', 'b.open', 'c.open', 'd.open', 'e.req', 'zzz.unknown', '', 'toString', '__proto__', 'constructor'];
const RISKS = ['normal', 'caution'], STATES = ['pending', 'applied', 'failed', 'declined', 'reverted', 'stale'];
const PROBLEMS = ['changed', 'rejected', 'mismatch', 'target', 'unavailable'];
const optSet = (o, k, v) => { if (v !== undefined) o[k] = v; };
const sval = () => (rnd() < 0.4 ? undefined : rnd() < 0.3 ? rnd() < 0.5 : text());
const item = () => {
  const i = {id: pick(IDS), risk: pick(RISKS), reason: text(), state: pick(STATES)};
  if (rnd() < 0.5) { i.target = {}; optSet(i.target, 'sessionId', optText()); optSet(i.target, 'projectId', optText()); }
  optSet(i, 'from', sval()); optSet(i, 'to', sval()); optSet(i, 'actual', sval());
  if (rnd() < 0.2) i.needs = 'recovery-order';
  if (rnd() < 0.3) i.problem = pick(PROBLEMS);
  optSet(i, 'detail', rnd() < 0.5 ? undefined : text());
  optSet(i, 'at', optText());
  if (rnd() < 0.2) { i.before = 'b'; i.fromKey = 'k'; i.actualKey = 'a'; i.beforeRecord = {x: 1}; i.applyingAt = 't'; }
  return i;
};
const proposal = () => {
  const p = {id: text(), turnId: text(), createdAt: pick(['2026-12-10T00:00:00.000Z', '', text()]), items: Array.from({length: int(5)}, item)};
  optSet(p, 'note', optText()); optSet(p, 'topic', optText()); optSet(p, 'revertedAt', optText());
  return p;
};
const revision = () => pick([0, 1, 2, 7, 42, 1500, 123456789, 9007199254740991]);
const session = () => {
  if (rnd() < 0.15) return undefined;
  const s = {projectPath: pick(['/p', '', '/Users/me/proj', 'C:\\x', '경로/😀', text()])};
  if (rnd() < 0.6) s.worktreeId = pick(['', 'w1', 'wt "q"', '😀']);
  if (rnd() < 0.5) s.instructionLanguage = pick(['en', 'ko', 'EN', 'en-US', '']);
  if (rnd() < 0.4) s.settingsAssistant = true;
  if (rnd() < 0.3) s.runAs = {personId: pick(['p1', '', '사람']), name: pick(['n', '', 'x"y'])};
  return s;
};
const checkpoint = s => {
  const c = {key: 'k', dir: s && rnd() < 0.7 ? s.projectPath : pick(['/p', '', '/other', text()])};
  if (rnd() < 0.5) c.worktreeId = s && rnd() < 0.6 ? s.worktreeId : pick(['', 'w1', 'w2']);
  if (rnd() < 0.5) c.before = pick(['', 'snap1', '스냅숏']);
  const k = rnd();
  if (k < 0.3) c.kept = {entries: Array.from({length: 1 + int(3)}, () => ({}))};
  else if (k < 0.5) c.kept = {entries: []};
  else if (k < 0.6) c.kept = {};
  else if (k < 0.65) c.kept = {entries: 'abc'};
  if (rnd() < 0.5) c.beforeMissing = pick(['', '디스크 부족', 'quota "x"\n']);
  return c;
};
const turn = s => {
  const t = {id: 't'};
  if (rnd() < 0.1) t.copiedFrom = 'x';
  if (rnd() < 0.1) t.imported = true;
  if (rnd() < 0.85) { t.execution = {}; if (rnd() < 0.7) t.execution.mode = pick(['execute', 'execute', 'plan', 'discuss']); }
  if (rnd() < 0.9) t.checkpoint = checkpoint(s);
  return t;
};
const file = () => ({path: text(), kind: pick(['added', 'deleted', 'modified']), before: pick([text(), word(200), '']), after: pick([text(), word(200), '']),
  viewable: rnd() < 0.7, ...(rnd() < 0.4 ? {reason: pick(['', text()])} : {})});

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries ----
const i0 = {id: 'a.req', risk: 'normal', reason: 'r', state: 'pending'};
emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: []}));
emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [i0]}));
for (const id of IDS) emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, id}]}));
for (const id of IDS) emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, id, target: {}}]}));
for (const target of [{}, {sessionId: 's'}, {projectId: 'q'}, {sessionId: 's', projectId: 'q'}, {sessionId: '', projectId: ''}])
  emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, target}]}));
for (const v of [true, false, 'x', '', '"\\\n'])
  for (const k of ['from', 'to', 'actual']) emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, [k]: v}]}));
emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, from: 'a', to: false, actual: true, needs: 'recovery-order', problem: 'changed', at: 'now', detail: '/Users/me/x'}]}));
for (const detail of ['', 'x', '/a', '(/a)', 'at "/tmp/a" failed']) for (const problem of [undefined, ...PROBLEMS])
  emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, problem, detail}]}));
for (const risk of RISKS) for (const state of STATES) emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, risk, state}]}));
for (const note of [undefined, '', 'n']) for (const topic of [undefined, '', 't']) for (const revertedAt of [undefined, '', 'r'])
  emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [], note, topic, revertedAt}));
emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, before: 'b', fromKey: 'k', actualKey: 'a', beforeRecord: {}, applyingAt: 't'}]}));
emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: Array.from({length: 12}, (_, n) => ({...i0, id: IDS[n % 5], from: n % 2 ? 'x' : true}))}));
for (const detail of ['(/a(b)c) 끝', '(/a(b(c)d)e) f', '(/a) '.repeat(19), '(/a) '.repeat(20), '(/a) '.repeat(22), 'x "/a b" y', "x '/a b' y", '\\ \b\t\n\f\r\u0001\u001f\u007f end', 'C:\\Users\\me ok', '~/a/b c', 'see http://h/x?y=1 now', '1a://h z+.-://q'])
  emit(proposalCase({id: 'p', turnId: 't', createdAt: 'c', items: [{...i0, problem: 'changed', detail}]}));
// draft
for (const d of [undefined, null, {text: '', revision: 0}, {text: 'hi "x"\n', revision: 3}, {text: 'a', revision: 9007199254740991}, {text: '가😀', revision: 1, temporary: true}, {text: '\\ \b\t\n\f\r\u0001\u001f', revision: 2}])
  emit(draftCase(d));
// turn context
emit(contextCase(undefined));
for (const projectPath of ['', '/p']) for (const worktreeId of [undefined, '', 'w'])
  for (const instructionLanguage of [undefined, 'en', 'ko', 'EN'])
    for (const settingsAssistant of [undefined, true])
      for (const runAs of [undefined, {personId: 'p', name: 'n'}, {personId: '', name: ''}])
        emit(contextCase({projectPath, ...(worktreeId === undefined ? {} : {worktreeId}), ...(instructionLanguage === undefined ? {} : {instructionLanguage}),
          ...(settingsAssistant ? {settingsAssistant} : {}), ...(runAs ? {runAs} : {})}));
// rewind: each branch
const S0 = {projectPath: '/p'}, S1 = {projectPath: '/p', worktreeId: 'w'};
const ck = (o = {}) => ({key: 'k', dir: '/p', before: 'b', ...o});
const ex = {mode: 'execute'};
emit(rewindCase({id: 't', checkpoint: ck(), execution: ex}, undefined));
emit(rewindCase({id: 't', copiedFrom: 'x', checkpoint: ck(), execution: ex}, S0));
emit(rewindCase({id: 't', imported: true, checkpoint: ck(), execution: ex}, S0));
emit(rewindCase({id: 't', copiedFrom: 'x', imported: true}, undefined));
emit(rewindCase({id: 't', checkpoint: ck(), execution: {mode: 'plan'}}, S0));
emit(rewindCase({id: 't', checkpoint: ck(), execution: {}}, S0));
emit(rewindCase({id: 't', checkpoint: ck()}, S0));
emit(rewindCase({id: 't', execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: ''}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: undefined}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: undefined, beforeMissing: '디스크 "x"'}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: '', beforeMissing: ''}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: undefined, kept: {entries: [{}]}}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: undefined, kept: {entries: []}, beforeMissing: 'm'}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: undefined, kept: {entries: 'abc'}, beforeMissing: 'm'}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: undefined, kept: {}}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({before: undefined, kept: {entries: [{}]}, dir: '/q'}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck(), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({dir: '/q'}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({worktreeId: 'w'}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({worktreeId: ''}), execution: ex}, S0));
emit(rewindCase({id: 't', checkpoint: ck({worktreeId: undefined}), execution: ex}, {projectPath: '/p', worktreeId: ''}));
emit(rewindCase({id: 't', checkpoint: ck({worktreeId: 'w'}), execution: ex}, S1));
emit(rewindCase({id: 't', checkpoint: ck({worktreeId: 'v'}), execution: ex}, S1));
emit(rewindCase({id: 't', checkpoint: ck(), execution: ex}, S1));
emit(rewindCase({id: 't', checkpoint: ck({dir: ''}), execution: ex}, {projectPath: ''}));
// delegation file
for (const kind of ['added', 'deleted', 'modified']) for (const viewable of [true, false]) for (const reason of [undefined, '', 'r "x"'])
  emit(fileCase({path: 'a/b.ts', kind, before: 'b\n', after: 'a\t"', viewable, ...(reason === undefined ? {} : {reason})}));
emit(fileCase({path: '', kind: 'added', before: '', after: '', viewable: false}));
emit(fileCase({path: '경로/😀.md', kind: 'modified', before: '\u0000\u001f\u007f\u2028', after: 'x'.repeat(3000), viewable: true}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.35) emit(proposalCase(proposal()));
  else if (r < 0.45) emit(draftCase(rnd() < 0.2 ? pick([undefined, null]) : {text: text(), revision: revision(), ...(rnd() < 0.2 ? {temporary: true} : {})}));
  else if (r < 0.55) emit(contextCase(session()));
  else if (r < 0.85) { const s = session(); emit(rewindCase(turn(s), s)); }
  else emit(fileCase(file()));
}
process.stdout.write(rows.join('\n') + '\n');
