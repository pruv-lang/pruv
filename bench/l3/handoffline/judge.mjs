import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' }, seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '100' },
} });
const path = 'src/renderer/panels/text-panels.ts';
const lines = (values['lair-copy']
  ? readFileSync(join(values['lair-copy'], path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
    'show', '8bd72631:' + path], { encoding: 'utf8' })).split(/\r?\n/);
const pins = [
  [29, [
    "function charsLabel(chars: number): string {",
    "  if (uiLanguage() !== 'ko') return fpText('filePreview.chars', { n: chars < 1000 ? chars.toLocaleString(uiLocale()) : new Intl.NumberFormat(uiLocale(), { notation: 'compact', maximumFractionDigits: 1 }).format(chars) });",
    "  return chars >= 10_000 ? fpText('filePreview.charsMan', { n: (Math.round(chars / 1000) / 10).toLocaleString(uiLocale()) }) : fpText('filePreview.chars', { n: chars.toLocaleString(uiLocale()) });",
    "}",
  ]],
  [35, [
    "export function handoffSummary(turn: Turn): string {",
    "  const handoff = turn.handoff;",
    "  if (!handoff) return '';",
    "  const to = engineName(turn.execution?.engine ?? 'codex');",
    "  const from = handoff.from.map(engineName).join('·') || fpText('filePreview.handoff.earlier');",
    "  // 새로 시작한 뒤 새 엔진 대화의 첫 인계(docs/notes/restart-here-2026-09-26.md 5번)",
    "  const restart = handoff.restart;",
    "  const head = handoff.recovered ? fpText('filePreview.handoff.recovered', { to, from })",
    "    : restart ? fpText('filePreview.handoff.restart', { to })",
    "      : handoff.mode === 'delta' ? fpText('filePreview.handoff.delta', { to, from }) : fpText('filePreview.handoff.full', { to, from });",
    "  // 한도로 뺀 앞 요청 대신 문맥 압축 요약을 실었으면 그 사실을 적는다(docs/notes/long-handoff-2026-09-24.md 4번).",
    "  const summary = handoff.summary;",
    "  const omitted = !handoff.omitted ? ''",
    "    : summary && summary.covers >= handoff.omitted ? fpText('filePreview.handoff.omittedSummary', { n: handoff.omitted, engine: engineName(summary.engine) })",
    "      : summary ? fpText('filePreview.handoff.omittedPartial', { n: handoff.omitted, covers: summary.covers }) : fpText('filePreview.handoff.omitted', { n: handoff.omitted });",
    "  return [head, handoff.turns || !restart ? fpText('filePreview.handoff.turns', { n: handoff.turns }) : '',",
    "    restart ? fpText('filePreview.handoff.restartTurns', { n: restart.turns, docs: restart.documents ?? 0 }) : '',",
    "    summary ? fpText('filePreview.handoff.hasSummary') : '', handoff.decisions ? fpText('filePreview.handoff.decisions', { n: handoff.decisions }) : '',",
    "    handoff.attachments ? fpText('filePreview.handoff.attachments', { n: handoff.attachments }) : '', charsLabel(handoff.chars), omitted, handoff.clipped ? fpText('filePreview.handoff.clipped') : '']",
    "    .filter(Boolean).join(' · ');",
    "}",
  ]],
  [95, [
    "export function tokenLabel(value: number): string {",
    "  if (value < 10_000) return value.toLocaleString(uiLocale());",
    "  if (uiLanguage() !== 'ko') return new Intl.NumberFormat(uiLocale(), { notation: 'compact', maximumFractionDigits: 1 }).format(value);",
    "  return fpText('filePreview.tokenMan', { n: (Math.round(value / 1000) / 10).toLocaleString(uiLocale()) });",
    "}",
  ]],
  [104, [
    "export function compactionSummary(item: Compaction, folded = 0): string {",
    "  const engine = engineName(item.engine);",
    "  // 실패 이유는 저장한 오류 키를 지금 화면 언어로 바꾼 글의 첫 줄이다. 키를 못 읽으면 저장한 원문이다.",
    "  const failure = () => wireLocal(item.errorI18n, item.error || fpText('filePreview.compaction.unknownReason')).slice(0, 4000).split('\\n')[0];",
    "  // 엔진을 바꿀 때 넘기려고 만든 요약(docs/notes/summary-handoff-2026-09-26.md 8번). 엔진 대화를 줄이지 않아 문구를 나눈다.",
    "  // 여기서 새로 시작(docs/notes/restart-here-2026-09-26.md 6번). 이전 기록 수는 대화 줄이 따로 붙인다.",
    "  if (item.restart) {",
    "    // AI가 도구로 시작한 새로 시작은 앞에 \"AI가\"를 붙이고 까닭을 적는다(docs/notes/restart-continue-2026-10-02.md D7).",
    "    const ai = Boolean(item.restart.auto);",
    "    const reason = failure();",
    "    if (item.status === 'running') return fpText('filePreview.compaction.restartRunning', { ai, engine });",
    "    if (item.status === 'interrupted') return fpText('filePreview.compaction.restartInterrupted', { ai });",
    "    if (item.status === 'unknown') return fpText('filePreview.compaction.restartUnknown', { ai });",
    "    if (item.status === 'failed') return fpText('filePreview.compaction.restartFailed', { ai, reason });",
    "    const docs = item.restart.documents.length ? fpText('filePreview.compaction.docs', { n: item.restart.documents.length }) : '';",
    "    if (item.restart.auto) return [fpText('filePreview.compaction.restartDoneAi'), item.restart.reason, folded ? fpText('filePreview.compaction.priorTurns', { n: folded }) : '', docs].filter(Boolean).join(' · ');",
    "    return [fpText('filePreview.compaction.restartDone'), folded ? fpText('filePreview.compaction.priorTurns', { n: folded }) : '', item.restart.newWork ? '' : fpText('filePreview.compaction.engineSummary', { engine }), docs].filter(Boolean).join(' · ');",
    "  }",
    "  if (item.kind === 'summary') {",
    "    if (item.status === 'running') return fpText('filePreview.compaction.summaryRunning', { engine });",
    "    if (item.status === 'interrupted') return fpText('filePreview.compaction.summaryInterrupted');",
    "    if (item.status === 'unknown') return fpText('filePreview.compaction.summaryUnknown');",
    "    if (item.status === 'failed') return fpText('filePreview.compaction.summaryFailed', { reason: failure() });",
    "    const chars = item.summaryChars !== undefined ? fpText('filePreview.chars', { n: item.summaryChars.toLocaleString(uiLocale()) }) : '';",
    "    const took = item.durationMs !== undefined ? formatElapsed(Math.max(1, Math.round(item.durationMs / 1000))) : '';",
    "    return [fpText('filePreview.compaction.summaryDone'), engine, chars, took].filter(Boolean).join(' · ');",
    "  }",
    "  // 설정 기준을 넘어 앱이 스스로 한 압축은 \"자동으로\"를 붙인다(docs/notes/auto-compaction-2026-09-24.md 6번).",
    "  const auto = item.trigger === 'auto';",
    "  if (item.status === 'running') return fpText('filePreview.compaction.running', { auto, engine });",
    "  if (item.status === 'interrupted') return fpText('filePreview.compaction.interrupted', { auto });",
    "  if (item.status === 'unknown') return fpText('filePreview.compaction.unknown', { auto });",
    "  if (item.status === 'failed') return fpText('filePreview.compaction.failed', { auto, reason: failure() });",
    "  // 뒤 숫자는 줄인 뒤 문맥 전체가 아니라 요약과 남긴 대화의 크기다(docs/notes/auto-compaction-2026-09-24.md 8번).",
    "  const tokens = item.preTokens !== undefined && item.postTokens !== undefined",
    "    ? fpText('filePreview.compaction.tokens', { pre: tokenLabel(item.preTokens), post: tokenLabel(item.postTokens) }) : '';",
    "  const seconds = item.durationMs !== undefined ? formatElapsed(Math.max(1, Math.round(item.durationMs / 1000))) : '';",
    "  return [fpText('filePreview.compaction.done', { auto }), engine, tokens, seconds].filter(Boolean).join(' · ');",
    "}",
  ]],
];
const exact = pins.map(([first, expected]) => expected.map((line, i) => {
  assert.equal(lines[first + i - 1], line, path + ':' + (first + i));
  return lines[first + i - 1];
}).join('\n')).join('\n');

const body = exact.replaceAll('export function ', 'function ')
  .replace(/(chars|value): number/g, '$1')
  .replace('turn: Turn', 'turn').replace('item: Compaction', 'item')
  .replaceAll('): string {', ') {');

const frame = (key, args = {}) => Buffer.from(JSON.stringify([key, args])).toString('base64');
const unframe = value => JSON.parse(Buffer.from(value, 'base64').toString('utf8'));
const wireLocal = (key, fallback) => key?.localized ?? fallback;
const engineName = id => frame('engine', { id });
const formatElapsed = n => frame('elapsed', { n });
const locale = 'judge-locale';
let language;
const intl = { NumberFormat: class {
  constructor(actualLocale, opts) {
    assert.equal(actualLocale, locale);
    assert.deepEqual(opts, { notation: 'compact', maximumFractionDigits: 1 });
  }
  format(n) { return frame('compact', { n }); }
} };
const originalLocaleString = Number.prototype.toLocaleString;
Number.prototype.toLocaleString = function (actualLocale) {
  assert.equal(actualLocale, locale);
  return frame('plain', { n: Number(this) });
};
const { charsLabel, tokenLabel, handoffSummary, compactionSummary } = new Function(
  'fpText', 'wireLocal', 'engineName', 'formatElapsed', 'uiLanguage', 'uiLocale', 'Intl',
  body + '\nreturn { charsLabel, tokenLabel, handoffSummary, compactionSummary };'
)(frame, wireLocal, engineName, formatElapsed, () => language, () => locale, intl);

// Decode observed parts in their original order. Base64 keeps join delimiters
// inside message arguments from looking like part separators.
const handoffParts = {
  recovered: [1], restart: [2], delta: [3], full: [4],
  turns: [5, 'n'], restartTurns: [6, 'n', 'docs'], hasSummary: [7],
  decisions: [8, 'n'], attachments: [9, 'n'],
  omittedSummary: [11, 'n'], omittedPartial: [12, 'n', 'covers'], omitted: [13, 'n'], clipped: [14],
};
const compactionParts = {
  restartRunning: [20, 'ai'], restartInterrupted: [21, 'ai'], restartUnknown: [22, 'ai'],
  restartFailed: [23, 'ai'], restartDoneAi: [24], restartDone: [25],
  priorTurns: [27, 'n'], engineSummary: [28], docs: [29, 'n'],
  summaryRunning: [30], summaryInterrupted: [31], summaryUnknown: [32], summaryFailed: [33],
  summaryDone: [34], running: [35, 'auto'], interrupted: [36, 'auto'],
  unknown: [37, 'auto'], failed: [38, 'auto'], done: [39, 'auto'],
};
function numberPlan([key, { n }]) {
  if (key === 'filePreview.chars') return numberPlan(unframe(n));
  if (key === 'filePreview.charsMan' || key === 'filePreview.tokenMan') {
    const [formatter, args] = unframe(n);
    assert.equal(formatter, 'plain');
    return Math.round(args.n * 10) * 4 + 2;
  }
  assert.ok(key === 'plain' || key === 'compact', key);
  return n * 4 + Number(key === 'compact');
}
function decode([key, args]) {
  if (key === 'filePreview.chars' || key === 'filePreview.charsMan') return [10, numberPlan([key, args])];
  if (key === 'filePreview.compaction.tokens') return [41, numberPlan(unframe(args.pre)), numberPlan(unframe(args.post))];
  if (key === 'engine') return [40];
  if (key === 'elapsed') return [42, args.n];
  if (key === 'restart-reason') return [26];
  const [scope, name] = key.split('.').slice(1);
  const [code, ...fields] = (scope === 'handoff' ? handoffParts : compactionParts)[name];
  return [code, ...fields.map(field => Number(args[field]))];
}
const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
function add(op, label, args, expected, oracle, kd = null) {
  const fields = args.map(x => typeof x === 'boolean' ? Number(x) : x);
  cases.push({ label: op + '/' + label, input: [op, ...fields].join(' '),
    expected: String(expected), oracle, kd });
}
function addPlan(op, label, args, output) {
  const oracle = output.split(' · ').map(unframe);
  add(op, label, args, oracle.flatMap(decode), oracle);
}
function handoff(label, args) {
  const [recovered, hasRestart, restartTurns, restartDocs, delta, turns, omitted,
    hasSummary, covers, decisions, attachments, chars, clipped, ko] = args;
  language = ko ? 'ko' : 'en';
  addPlan('handoff', label, args.map((x, i) => i === 3 && x < 0 ? 0 : x), handoffSummary({ handoff: {
    from: ['claude'], recovered, mode: delta ? 'delta' : 'full',
    restart: hasRestart ? { turns: restartTurns, documents: restartDocs < 0 ? undefined : restartDocs } : undefined,
    summary: hasSummary ? { covers, engine: 'claude' } : undefined,
    turns, omitted, decisions, attachments, chars, clipped,
  } }));
}
const statuses = ['running', 'interrupted', 'unknown', 'failed', 'completed'];
function compaction(label, args) {
  const [summary, status, restart, restartAuto, reason, newWork, docs, folded,
    auto, hasPre, pre, hasPost, post, hasDuration, duration, hasChars, chars, ko] = args;
  language = ko ? 'ko' : 'en';
  addPlan('compaction', label, args, compactionSummary({
    engine: 'codex', kind: summary ? 'summary' : 'compaction', status: statuses[status],
    restart: restart ? { auto: restartAuto, reason: reason ? frame('restart-reason') : '',
      newWork, documents: Array(docs).fill(null) } : undefined,
    trigger: auto ? 'auto' : 'manual', error: 'fallback\nignored',
    errorI18n: { localized: 'translated\nignored' },
    preTokens: hasPre ? pre : undefined, postTokens: hasPost ? post : undefined,
    durationMs: hasDuration ? duration : undefined, summaryChars: hasChars ? chars : undefined,
  }, folded));
}
function failure(label, text, localized = false) {
  const oracle = unframe(compactionSummary({
    engine: 'codex', status: 'failed', error: localized ? 'wrong fallback' : text,
    errorI18n: localized ? { localized: text } : undefined,
  }))[1].reason;
  const first = text.split('\n')[0];
  let prefix = '';
  for (const scalar of first) {
    if (prefix.length + scalar.length > 4000) break;
    prefix += scalar;
  }
  const splitPair = prefix.length === 3999 && first.codePointAt(3999) > 0xffff;
  assert.equal(oracle, prefix + (splitPair ? first[3999] : ''));
  add('failure', label, [hex(text)], hex(prefix), oracle, splitPair ? 'KD-1' : null);
}

const boundaries = [0, 1, 998, 999, 1000, 1001, 9998, 9999, 10000, 10001, 10499, 10500, 10501, 1e15];
function labels(n, ko) {
  language = ko ? 'ko' : 'en';
  for (const [op, fn] of [['chars', charsLabel], ['token', tokenLabel]]) {
    const oracle = unframe(fn(n));
    add(op, n + '/' + language, [n, ko], numberPlan(oracle), oracle);
  }
}
const flags = (mask, n) => Array.from({ length: n }, (_, i) => Boolean(mask & (1 << i)));
for (const n of boundaries) for (const ko of [false, true]) labels(n, ko);
for (let mask = 0; mask < 512; mask++) {
  const [rec, restart, delta, turns, summary, decisions, attachments, clip, ko] = flags(mask, 9);
  for (const [omitted, covers] of [[0, 0], [2, 1], [2, 2], [2, 3]]) {
    handoff(mask + '/' + omitted + '/' + covers,
      [rec, restart, 3, mask % 3 - 1, delta, turns ? 4 : 0, omitted, summary,
        covers, decisions ? 5 : 0, attachments ? 6 : 0, boundaries[mask % boundaries.length], clip, ko]);
  }
}
function compactionArgs(mask, status, pre, post, duration, chars) {
  const [summary, restart, ai, reason, work, docs, folded, auto, hp, hq, hd, hc, ko] = flags(mask, 13);
  return [summary, status, restart, ai, reason, work, docs ? 2 : 0, folded ? 7 : 0,
    auto, hp, pre, hq, post, hd, duration, hc, chars, ko];
}
for (let status = 0; status < statuses.length; status++) {
  for (let mask = 0; mask < 8192; mask++) {
    compaction(status + '/' + mask, compactionArgs(mask, status,
      boundaries[mask % boundaries.length], boundaries[(mask + 1) % boundaries.length],
      [0, 499, 500, 1499, 1500, 1501, 1e15][mask % 7], boundaries[(mask + 2) % boundaries.length]));
  }
}
for (const mask of [0, 768, 1792, 3073]) {
  compaction('zero/' + mask, compactionArgs(mask, 4, 0, 0, 0, 0));
}
for (const n of [0, 3998, 3999, 4000, 4001]) {
  for (const suffix of ['', 'a', '😀', '😀\nnext', '\nnext', '\r\nnext', '한é']) {
    failure(n + '/' + JSON.stringify(suffix), 'a'.repeat(n) + suffix, true);
  }
}
failure('initial-LF', '\nignored');
failure('fallback', 'a\u0000한😀\nignored');

const count = Number(values.random);
const seed = Number(values.seed);
assert.ok(Number.isSafeInteger(count) && count >= 0 && Number.isSafeInteger(seed));
let state = seed >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
for (let i = 0; i < count; i++) {
  labels(pick(1e15), Boolean(pick(2)));
  const [rec, restart, delta, summary, clip, ko] = flags(pick(64), 6);
  handoff('random/' + i, [rec, restart, 3, pick(5), delta, pick(20),
    pick(10), summary, pick(10), pick(5), pick(5), pick(1e15), clip, ko]);
  compaction('random/' + i, compactionArgs(pick(8192), pick(5), pick(1e15), pick(1e15), pick(1e15), pick(1e15)));
  const alphabet = ['a', 'é', '한', '😀', '\r', '\u0000'];
  const scalars = Array.from({ length: pick(4600) }, () => alphabet[pick(alphabet.length)]);
  if (pick(2)) scalars.splice(pick(scalars.length + 1), 0, '\n');
  failure('random/' + i, scalars.join(''), true);
}
Number.prototype.toLocaleString = originalLocaleString;
process.stdout.write(JSON.stringify(cases) + '\n');
