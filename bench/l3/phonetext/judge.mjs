// Lair 0e7fe6e4b src/remote/phone-shapes.ts. Evaluates the exact source lines (no service) and prints judged cases as JSON.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '0e7fe6e4b';
const file = 'src/remote/phone-shapes.ts';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 400);
const source = copy
  ? readFileSync(posix.join(copy, file), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`], { encoding: 'utf8', maxBuffer: 1 << 28 });
const digest = createHash('sha256').update(source).digest('hex');
if (digest !== 'a0951f0fb3672b317d3cc19e8739bdfaad601f50c2bfd9ddf7056a88b97845a7') throw Error(`Expected ${file} at ${commit}`);
const lines = source.split('\n');
function block(first, last, starts) {
  const text = lines.slice(first - 1, last).join('\n');
  if (!text.trimStart().startsWith(starts)) throw Error(`Lair ${commit} cut changed at ${first}`);
  return text.replace(/^export /gm, '');
}
const parts = [
  block(37, 37, 'const cut'), block(39, 42, 'export function firstLine'), block(64, 67, 'const ROW_STATUS'),
  block(71, 71, 'const tx'), block(76, 77, 'const PLAN_STEP_STATUS'), block(78, 79, 'const PLAN_STEPS_MAX'),
  block(84, 92, 'function planStepLine'), block(94, 94, 'const PLAN_PREVIEW_STEP_MAX'),
  block(101, 102, 'const PLAN_PREVIEW_KEEP'), block(107, 108, 'const PLAN_KEEP_STEP'), block(111, 113, 'function planPreviewKeepSize'),
  block(120, 136, 'const PHONE_COMMAND_MAX'), block(142, 158, 'function planPreviewLines'), block(177, 180, 'function statusText'),
  block(253, 263, 'const TASK_WAIT_WORD'), block(1182, 1182, 'const PATH_START'), block(1188, 1210, 'export function scrub'),
  block(1378, 1401, 'function ownedByHidden'), block(1470, 1472, 'export function phoneAttention'),
  block(1478, 1494, 'export function attentionProblemsOf'), block(1497, 1499, 'export function attentionDiffers'),
];
const lair = eval(stripTypeScriptTypes(`
  const wireLocal = (_, text) => text;
  const put = (target, key, value) => { if (value !== undefined) target[key] = value; };
  const putI18n = () => {};
  ${parts.join('\n')}
  ({ firstLine, planStepLine, keepsLine, planPreviewKeepSize, phoneCommandText, planPreviewLines, statusText, waitKindOf,
     scrub, ownedByHidden, memoryOwnerOf, memorySessionIds, phoneAttention, attentionProblemsOf, attentionDiffers })
`));

const hexOf = v => Buffer.from(v).toString('hex');
const opt = v => v == null ? '-' : 'x' + hexOf(v);
const txt = v => 'x' + hexOf(v);
const pack = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const cases = [];
let kd = '';
function emit(name, fields, answer, flag = '') {
  cases.push({ name, packet: [name, ...fields].join(' '), answer, kd: flag });
}
const wf = s => { const spec = s.toWellFormed(); return [spec, spec === s ? '' : 'KD-TN1']; };

const STATUSES = ['pending', 'running', 'done', 'failed', 'skipped', 'not-run'];
function firstCase(text, max) {
  const [spec, flag] = wf(lair.firstLine(text, max));
  emit('first_line', [txt(text), max], txt(spec), flag);
}
function stepCase(ko, number, irreversible, title, target, status, problem, result) {
  const raw = lair.planStepLine({ title, target, status, irreversible, problem, result }, number, ko ? 'ko' : 'en');
  const [spec, flag] = wf(raw);
  emit('step', [Number(ko), number, Number(irreversible), txt(title), opt(target), STATUSES.includes(status) ? status : txt(status), opt(problem), opt(result)],
    txt(spec), flag);
}
function keepsCase(action, raw) {
  emit('keeps', [txt(action), txt(raw)], String(Number(lair.keepsLine({ action }, raw))));
}
function keepSizeCase(action, preview) {
  emit('keep_size', [txt(action), ...pack(preview, txt)], String(lair.planPreviewKeepSize({ action, preview })));
}
function previewCase(ko, budget, action, preview) {
  const out = lair.planPreviewLines({ action, preview }, budget, ko ? 'ko' : 'en');
  const wfs = out.lines.map(wf);
  emit('preview', [Number(ko), budget, txt(action), ...pack(preview, txt)], `${out.used};${wfs.map(([s]) => txt(s)).join(',')}`,
    wfs.map(([, f]) => f).find(Boolean) ?? '');
}
function commandCase(ko, rows) {
  const [spec, flag] = wf(lair.phoneCommandText(rows, ko ? 'ko' : 'en'));
  emit('command', [Number(ko), ...pack(rows, txt)], txt(spec), flag);
}
function statusCase(status, asking) {
  emit('status', [txt(status), Number(asking)], txt(lair.statusText(status, asking)));
}
function waitCase(prep, children, engineUpdate, admin) {
  const { kind, word } = lair.waitKindOf({ prep, children, engineUpdate, admin });
  emit('wait', [prep, children, engineUpdate, admin].map(Number), `${kind},${txt(word)}`);
}
const SCOPES = ['global', 'project', 'session'];
function ownedCase(scope, sessionId, hidden) {
  emit('owned', [scope, opt(sessionId), ...pack(hidden, txt)], String(Number(lair.ownedByHidden(SCOPES[scope], sessionId, new Set(hidden)))));
}
function ownerCase(sessionId, hidden) {
  emit('owner', [opt(sessionId), ...pack(hidden, txt)], opt(lair.memoryOwnerOf(sessionId, new Set(hidden))));
}
const RESULTS = ['failed', 'list', 'list-log', 'changed', 'read-revisions', 'list-candidates', 'other'];
function memCase(kind, rows) {
  const full = r => ({ sessionId: r[1] ?? undefined, source: r[0] == null ? undefined : { sessionId: r[0] } });
  let result;
  if (kind === 0) result = { ok: false, current: rows[0] && full(rows[0]) };
  else if (kind === 1) result = { ok: true, kind: 'list', memories: rows.map(full) };
  else if (kind === 2) result = { ok: true, kind: 'list-log', entries: rows.map(full) };
  else if (kind === 3) result = { ok: true, kind: 'changed', memory: rows[0] && full(rows[0]) };
  else if (kind === 4) result = { ok: true, kind: 'read-revisions', items: rows.map(r => ({ sessionId: r[1] ?? undefined })) };
  else if (kind === 5) result = { ok: true, kind: 'list-candidates', items: rows.map(r => ({ ownerSessionId: r[1] ?? undefined })) };
  else result = { ok: true, kind: 'other', items: rows.map(full) };
  const shown = kind >= 4 && kind <= 5 ? rows.map(r => [null, r[1]]) : kind === 0 || kind === 3 ? rows.slice(0, 1) : rows;
  emit('memids', [kind, ...pack(shown, r => [opt(r[0]), opt(r[1])])], lair.memorySessionIds(result).map(txt).join(','));
}
const KINDS = ['approval', 'question', 'failed', 'unknown', 'held', 'result', 'delegation', 'plan', 'checks', 'schedule', 'sync', 'budget', 'browser-wait'];
function attentionCase(browser, kinds) {
  const items = kinds.map(kind => ({ kind: KINDS[kind] }));
  emit('attention', [Number(browser), ...pack(kinds, k => [k])],
    lair.phoneAttention(items, browser).map(item => items.indexOf(item)).join(','));
}
const SYNC = [undefined, 'conflict', 'failing'];
function problemsCase(rows) {
  const items = rows.map(([kind, scheduleId, sync, sessionId], at) =>
    ({ kind: KINDS[kind], key: 'k' + at, at, scheduleId, sync: SYNC[sync], sessionId, detail: '/p' }));
  const answer = lair.attentionProblemsOf(items).map(p =>
    `${p.at}:${p.kind === 'schedule' ? 'S' + txt(p.scheduleId) : p.sync === 'conflict' ? 'C' + txt(p.sessionId) : 'F'}:${p.detail !== '/p' ? 1 : 0}`).join(';');
  emit('problems', pack(rows, ([kind, sched, sync, sid]) => [kind, opt(sched), sync, opt(sid)]), answer);
}
function differsCase(rows) {
  const items = rows.map(app => ({ approval: app === 2 ? { kind: 'app-action' } : app === 1 ? { kind: 'command' } : undefined }));
  emit('differs', pack(rows, x => [x]), String(Number(lair.attentionDiffers(items))));
}
function scrubCase(text) {
  const [spec, flag] = wf(lair.scrub(text));
  emit('scrub', [txt(text)], txt(spec), flag);
}

const marks = ['커밋', 'Commit', 'method', '경로', 'a → b', '버립니다', 'DELETE', 'base', 'plain', '😀', ''];
if (mode === 'perf') {
  const body = i => `## 줄 ${i} **굵게** 😀 ${'abcdefghij'.repeat(i % 3)}`;
  firstCase(Array.from({ length: 1000 }, () => ' ').join('\n') + '\n' + Array.from({ length: 1000 }, (_, i) => body(i)).join('\n').slice(0, 10000), 120);
  previewCase(true, 600, 'request.worktree-merge', Array.from({ length: 1200 }, (_, i) => (i % 5 === 0 ? '커밋 방식 ' : '일반 ') + body(i)));
  commandCase(true, Array.from({ length: 2000 }, (_, i) => `줄 ${i} 😀 ${'x'.repeat(i % 30)}`));
  const paths = Array.from({ length: 20 }, (_, i) => `읽다 (/Users/a${i}/file.txt) 그리고 "C:\\dir${i}\\x" 와 '/tmp/${i}' 끝`);
  scrubCase(paths.join(' ').padEnd(4096, ' '));
  scrubCase('abcdefghij 가나다라 😀 '.repeat(3000).slice(0, 65536));
  stepCase(true, 3, true, '단계 제목', '/repo', 'running', '문제 줄\n둘째', '결과 줄');
  keepsCase('request.add-project', '새 경로 → /x');
  statusCase('waiting-approval', true);
  waitCase(false, true, false, false);
  ownedCase(2, 's1', ['a', 'b', 's1']);
  memCase(1, Array.from({ length: 40 }, (_, i) => ['s' + i, 'o' + i]));
  problemsCase(Array.from({ length: 2000 }, (_, i) => [i % 13, i % 3 ? 'sch' + i : '', i % 3, i % 2 ? 'sess' + i : null]));
  attentionCase(false, Array.from({ length: 2000 }, (_, i) => i % 13));
} else {
  const texts = ['', ' ', 'a', 'abc', '\n\n  x \n y', '# 제목', '## **굵게** 글', '-  항목', '- ', '> 인용', '12. 번호', '1.x', '1. ', '####### 일곱', '#x',
    '***', '****', 'a**b**c', '**', '😀😀😀😀', 'ab😀cd', '가나다라마바사', '\t탭\u00a0\u2003x\ufeff', 'a\u0085b', '\r\n줄\r\n', '  \u3000 x \u2028'];
  for (const text of texts) for (const max of [1, 2, 3, 4, 5, 6, 7, 120]) firstCase(text, max);
  for (const ko of [true, false]) {
    for (const status of [...STATUSES, 'queued', '', '가', 'x y']) {
      stepCase(ko, 1, false, '제목', null, status, null, null);
      stepCase(ko, 12, true, 'T', '/repo', status, '문제\n둘째', '결과 😀');
    }
    stepCase(ko, 2, false, 'a'.repeat(400), undefined, 'done', '', '');
    stepCase(ko, 3, true, 'b'.repeat(280), 'tgt', 'running', 'p'.repeat(300), 'r'.repeat(300));
    stepCase(ko, 4, false, '😀'.repeat(160), '😀', 'failed', '😀'.repeat(200), '😀'.repeat(200));
  }
  for (const action of ['request.worktree-merge', 'request.add-project', 'request.other', 'request.worktree-merge ', '']) {
    for (const raw of marks) { keepsCase(action, raw); keepsCase(action, `x ${raw} y`); }
    keepSizeCase(action, []);
    keepSizeCase(action, marks);
    for (const ko of [true, false]) for (const budget of [-5, 0, 1, 30, 100, 600, 5000]) {
      previewCase(ko, budget, action, []);
      previewCase(ko, budget, action, marks);
      previewCase(ko, budget, action, marks.map(m => `${m} ${'z'.repeat(150)}`));
    }
    for (const ko of [true, false]) for (const budget of [599, 600, 601, 5000]) {
      const row = n => 'z'.repeat(n);
      previewCase(ko, budget, action, [row(196), row(196), row(196)]);
      previewCase(ko, budget, action, [row(196), row(196), row(197)]);
      previewCase(ko, budget, action, [row(196), row(196), row(195)]);
      previewCase(ko, budget, action, Array.from({ length: 6 }, () => row(96)));
      previewCase(ko, budget, action, Array.from({ length: 7 }, () => row(96)));
      previewCase(ko, budget, action, [row(146), row(146), row(146), row(146)]);
    }
  }
  keepsCase('request.worktree-merge', 'FOO COMMIT'); keepsCase('request.worktree-merge', 'xxMETHODxx');
  for (const ko of [true, false]) {
    commandCase(ko, []);
    commandCase(ko, ['한 줄']);
    commandCase(ko, Array.from({ length: 200 }, (_, i) => `줄 ${i} ${'x'.repeat(10)}`));
    commandCase(ko, Array.from({ length: 30 }, () => 'y'.repeat(46)));
    commandCase(ko, Array.from({ length: 30 }, () => 'y'.repeat(47)));
    commandCase(ko, ['a'.repeat(1419)]); commandCase(ko, ['a'.repeat(1418), 'b']); commandCase(ko, ['a'.repeat(1420)]);
    commandCase(ko, ['😀'.repeat(710)]); commandCase(ko, ['😀'.repeat(709), 'q']); commandCase(ko, ['', '', '가'.repeat(1419)]);
    commandCase(ko, ['a'.repeat(6000), 'b']);
  }
  for (const status of ['idle', 'running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown', 'timeout', '', '가나', 'Idle'])
    for (const asking of [false, true]) statusCase(status, asking);
  for (let m = 0; m < 16; m++) waitCase(!!(m & 1), !!(m & 2), !!(m & 4), !!(m & 8));
  for (let scope = 0; scope < 3; scope++) for (const sid of [null, 's1', 's2', '']) for (const hidden of [[], ['s1'], ['s2', 's1'], ['']]) {
    ownedCase(scope, sid, hidden);
    if (scope === 0) ownerCase(sid, hidden);
  }
  for (let kind = 0; kind < 7; kind++) {
    memCase(kind, []);
    const one = [['a', 'b']];
    memCase(kind, one); memCase(kind, [[null, 'b']]); memCase(kind, [['a', null]]); memCase(kind, [[null, null]]);
    if (kind !== 0 && kind !== 3) memCase(kind, [['a', 'b'], [null, 'c'], ['d', null], ['e', 'f']]);
  }
  for (const browser of [false, true]) {
    attentionCase(browser, []);
    attentionCase(browser, Array.from({ length: 13 }, (_, i) => i));
    attentionCase(browser, [12, 9, 10, 0, 12]);
  }
  problemsCase([]);
  for (let kind = 0; kind < 13; kind++) for (const sync of [0, 1, 2]) for (const sched of [null, '', 'x']) for (const sid of [null, '', 'y'])
    problemsCase([[kind, sched, sync, sid]]);
  problemsCase([[9, 'a', 0, null], [10, null, 1, 's'], [10, null, 2, null], [0, null, 0, null], [10, null, 1, null]]);
  differsCase([]); differsCase([0, 1]); differsCase([0, 2, 1]); differsCase([2]);
  const scrubs = ['', 'plain text', '/usr/bin/x', 'read /a/b and write /c', 'a/b', 'x(/a(b)c/d)y', 'x(/a(b)c', '"/p q" 뒤', "'/p' 뒤 /q", 'see https://h.com/x now',
    'C:\\dir\\f', 'c:/dir', '\\\\srv\\share', '~/home', 'ab~/x', '/ x', '/', 'a /', 'ftp://h', '1a://h', 'x:/y', 'a:b', '(경로) /x', 'k=/v', '[/v', ',/v', ':/v',
    '가/나', '가 /나', '\u00a0/x', '\u2003/x', '😀/x', ' /x/y(/z)', '("/a")', '(/a(b)', '"/a', '(C:\\a (b) c) 뒤', 'a\n/b', '\t/b', '/\u3000x',
    'x https://a/b (/c) "/d" \'/e\' /f', '(/a) (/b) (/c) (/d) (/e) (/f) (/g) (/h) (/i) (/j) (/k) (/l) (/m) (/n) (/o) (/p) (/q) (/r) (/s) (/t) (/u) (/v) tail /w',
    '("/a") "/b" ("/c")', '((/a))', '(/a)) /b', '(/a((b)c)d) tail', '(/a(b(c)d)e) tail', '(/a (b) (c) d) tail', '(/a(((b)))c) 뒤 /z'];
  for (const text of scrubs) scrubCase(text);
  let state = seed >>> 0;
  const pick = max => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % max; };
  const many = (f, max = 8) => Array.from({ length: pick(max) }, f);
  const atoms = ['a', 'b', ' ', '  ', '\n', '\t', '가', '😀', '#', '##', '-', '*', '**', '>', '1.', '2', '.', '/', '\\', '~', ':', '(', ')', '"', "'", '=', '[', ',', 'http', '://',
    'C', 'z:', '커밋', 'Path', 'DELETE', '→', '\u00a0', '\u3000', '\ufeff', '\u2028'];
  const text = n => many(() => atoms[pick(atoms.length)], n).join('');
  const actions = ['request.worktree-merge', 'request.add-project', 'request.x'];
  const ids = [null, '', 'a', 'b', 'c', '가'];
  for (let i = 0; i < count; i++) {
    firstCase(text(14), 1 + pick(9));
    stepCase(pick(2) === 0, pick(100), pick(2) === 0, text(6), pick(2) ? text(4) : null, pick(3) ? STATUSES[pick(6)] : text(3), pick(2) ? text(10) : null, pick(2) ? text(10) : null);
    const preview = many(() => text(8), 10);
    previewCase(pick(2) === 0, pick(700) - 20, actions[pick(3)], preview);
    keepSizeCase(actions[pick(3)], preview);
    commandCase(pick(2) === 0, many(() => text(pick(4) ? 6 : 300), 40));
    scrubCase(text(16));
    memCase(pick(7), many(() => [ids[pick(6)], ids[pick(6)]], 4).slice(0, pick(3) ? 3 : 1));
    attentionCase(pick(2) === 0, many(() => pick(13), 20));
    problemsCase(many(() => [pick(13), ids[pick(6)], pick(3), ids[pick(6)]], 10));
    ownedCase(pick(3), ids[pick(6)], many(() => ids[pick(6)] ?? '', 3));
  }
}
process.stdout.write(JSON.stringify(cases));
