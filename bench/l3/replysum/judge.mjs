import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [lair, seed, randomCount] = process.argv.slice(2);
const backend = readFileSync(join(lair, 'src/backend/requests/reply-summary.ts'), 'utf8');
const shared = readFileSync(join(lair, 'src/shared/requests/reply-summary.ts'), 'utf8');
const pinnedBackend = [
  [
    "const { selectionMin: SELECTION_MIN, selectionMax: SELECTION_MAX, replyMin: REPLY_MIN, replyMax: REPLY_MAX } = REPLY_SUMMARY_LIMITS;",
    "const QUOTE_CHARS = 80;"
  ],
  [
    "const GROWING: ReadonlySet<TurnStatus> = new Set<TurnStatus>(['running', 'waiting-approval', 'stopping']);"
  ],
  [
    "const LIGHT_PATTERNS = ['haiku', 'luna', 'mini', 'flash-lite', 'lite', 'flash', 'small', 'terra'];"
  ],
  [
    "function matchesPattern(id: string, pattern: string): boolean {",
    "  const lower = id.toLowerCase();",
    "  return pattern === 'mini' ? /(?:^|[^a-z])mini(?:[^a-z]|$)/.test(lower) : lower.includes(pattern);",
    "}"
  ],
  [
    "function lightestModel(ids: readonly string[] | undefined, fallback: string): string {",
    "  const candidates = (ids ?? []).filter(id => !id.toLowerCase().includes('fast'));",
    "  for (const pattern of LIGHT_PATTERNS) {",
    "    const found = candidates.find(id => matchesPattern(id, pattern));",
    "    if (found) return found;",
    "  }",
    "  return fallback;",
    "}"
  ],
  [
    "function languageRule(text: string): string {",
    "  const sample = text.slice(0, 4000);",
    "  const letters = sample.match(/\\p{L}/gu)?.length ?? 0;",
    "  if (letters === 0) return '- Write the bullets in the same language as the text.';",
    "  const count = (pattern: RegExp): number => sample.match(pattern)?.length ?? 0;",
    "  if (count(/[぀-ヿ]/gu) / letters >= 0.05) return '- Write every bullet in Japanese.';",
    "  if (count(/[가-힣]/gu) / letters >= 0.2) return '- Write every bullet in Korean.';",
    "  if (count(/[㐀-鿿]/gu) / letters >= 0.3) return '- Write every bullet in Chinese.';",
    "  return '- Write the bullets in the same language as the text.';",
    "}"
  ],
  [
    "function summaryPrompt(text: string): string {",
    "  return [",
    "    'Summarize the text between the <<<TEXT and TEXT>>> markers as 3 to 5 bullet points.',",
    "    languageRule(text),",
    "    '- Start every line with \"- \". Output only the list: no heading, no closing remark.',",
    "    '- Every file name, path and code identifier that appears in the text (for example src/app.ts) must appear in the bullets, copied character for character.',",
    "    '- Every number, unit and command that appears in the text must also appear in the bullets, copied character for character.',",
    "    '- Never flip the meaning of a negation (for example \"did not\", \"no\", \"could not\").',",
    "    '- Do not add anything that is not in the text.',",
    "    '',",
    "    '<<<TEXT',",
    "    text,",
    "    'TEXT>>>',",
    "  ].join('\\n');",
    "}"
  ],
  [
    "function cleanReply(raw: string): string {",
    "  const trimmed = raw.trim();",
    "  const fenced = /^(?:```|~~~)[^\\n]*\\n([\\s\\S]*?)\\n?(?:```|~~~)$/.exec(trimmed);",
    "  return (fenced ? fenced[1] : trimmed).trim();",
    "}"
  ],
  [
    "  function latestFinishedTurn(session: Session): string {",
    "    for (let index = session.turns.length - 1; index >= 0; index -= 1) {",
    "      const turn = session.turns[index];",
    "      if (GROWING.has(turn.status)) continue;",
    "      if (splitProgress(turnDisplay(turn, false).body, false).body.trim()) return turn.id;",
    "    }",
    "    throw failure('no-reply');",
    "  }"
  ],
  [
    "  function replyBody(session: Session, turnId: string): string {",
    "    const turn = session.turns.find(item => item.id === turnId);",
    "    if (!turn) throw failure('no-reply');",
    "    if (GROWING.has(turn.status)) throw failure('reply-growing');",
    "    return splitProgress(turnDisplay(turn, false).body, false).body.trim();",
    "  }"
  ],
  [
    "  function targetOf(session: Session, turnId: string, scope: ReplySummaryScope, given: string | undefined): { text: string; quote?: string } {",
    "    const body = replyBody(session, turnId);",
    "    if (scope === 'selection') {",
    "      const text = (given ?? '').trim();",
    "      if (text.length < SELECTION_MIN) throw failure('too-short');",
    "      if (text.length > SELECTION_MAX) throw failure('too-long');",
    "      return { text, quote: text.slice(0, QUOTE_CHARS) };",
    "    }",
    "    if (body.length < REPLY_MIN) throw failure(body ? 'too-short' : 'no-reply');",
    "    return { text: body.length > REPLY_MAX ? body.slice(0, REPLY_MAX) : body };",
    "  }"
  ]
];
const pinnedShared = [
  'export const REPLY_SUMMARY_LIMITS = { replyMin: 400, replyMax: 40000, selectionMin: 80, selectionMax: 20000, selectionPerTurn: 20 } as const;',
];

function extract(source, blocks) {
  const lines = source.split(/\r?\n/).filter(line => !line.trimStart().startsWith('//'));
  let cursor = 0;
  return blocks.map(block => {
    const start = lines.indexOf(block[0], cursor);
    assert(start >= cursor, block[0]);
    const actual = lines.slice(start, start + block.length);
    assert.deepEqual(actual, block);
    cursor = start + block.length;
    return actual.join('\n');
  }).join('\n');
}

const ts = extract(shared, [pinnedShared]) + '\n' + extract(backend, pinnedBackend);
const js = ts
  .replace('export const', 'const').replace(' as const;', ';')
  .replace(': ReadonlySet<TurnStatus>', '').replace('new Set<TurnStatus>', 'new Set')
  .replace(': readonly string[] | undefined', '')
  .replace(': string | undefined', '').replace(': ReplySummaryScope', '')
  .replaceAll(': Session', '').replaceAll(': string', '')
  .replace(': boolean', '').replace(': RegExp', '').replace(': number', '')
  .replace('): { text; quote? } {', ') {');
const oracle = new Function('failure', 'splitProgress', 'turnDisplay', js + '\nreturn {' +
  'REPLY_SUMMARY_LIMITS, QUOTE_CHARS, LIGHT_PATTERNS, matchesPattern, lightestModel, languageRule,' +
  'summaryPrompt, cleanReply, latestFinishedTurn, replyBody, targetOf};')(
  code => new Error(code), body => ({body}), turn => turn,
);

const status = code => ['running', 'waiting-approval', 'stopping'][code] ?? 'finished';
const turns = (statuses, bodies) => ({ turns: statuses.map((code, id) =>
  ({id: String(id), status: status(code), body: bodies[id] ? 'body' : ''})) });
const verdict = (fn, errors) => {
  try { return fn(); } catch (error) {
    assert(Object.hasOwn(errors, error.message), error.stack);
    return errors[error.message];
  }
};
const asciiFold = text => text.replace(/[A-Z]/g, c => c.toLowerCase());
const asciiMatch = (id, pattern) => {
  const text = asciiFold(id);
  return pattern === 'mini' ? /(?:^|[^a-z])mini(?:[^a-z]|$)/.test(text) : text.includes(pattern);
};
const asciiPick = ids => {
  for (const pattern of oracle.LIGHT_PATTERNS) {
    const index = ids.findIndex(id => !asciiFold(id).includes('fast') && asciiMatch(id, pattern));
    if (index >= 0) return index;
  }
  return -1;
};
const asciiTrim = text => text.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
const asciiClean = raw => {
  const text = asciiTrim(raw);
  const match = /^(?:\x60{3}|~{3})[^\n]*\n([\s\S]*?)\n?(?:\x60{3}|~{3})$/.exec(text);
  return asciiTrim(match ? match[1] : text);
};
const wholeCut = (text, cap) => {
  const units = Math.max(0, cap);
  const prefix = text.slice(0, units);
  return /[\uD800-\uDBFF]$/.test(prefix) ? prefix.slice(0, -1) : prefix;
};

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const cases = [];
function add(op, args, tsValue, specValue = tsValue, difference = null) {
  const encode = value => typeof value === 'string' ? hex(value) : String(Number(value));
  cases.push({
    input: [op, ...args.map(encode)].join(' '),
    expected: encode(specValue),
    difference: tsValue === specValue ? null : difference,
  });
  assert(tsValue === specValue || difference !== null);
}
const {replyMin, replyMax, selectionMin, selectionMax} = oracle.REPLY_SUMMARY_LIMITS;
for (const [i, limit] of [replyMin, replyMax, selectionMin, selectionMax, oracle.QUOTE_CHARS].entries()) {
  add('constant', [i], limit);
}

function match(id, i) {
  const pattern = oracle.LIGHT_PATTERNS[i];
  add('match', [id, i], oracle.matchesPattern(id, pattern), asciiMatch(id, pattern), 'case fold');
}
function model(ids) {
  const picked = oracle.lightestModel(ids, '');
  add('model', ids, ids.indexOf(picked || null), asciiPick(ids), 'case fold');
}
function language(text) {
  const letters = text.slice(0, 4000).match(/\p{L}/gu)?.length ?? 0;
  const rule = oracle.languageRule(text);
  const code = ['Japanese.', 'Korean.', 'Chinese.'].findIndex(label => rule.endsWith(label)) + 1;
  add('language', [text, letters], code);
  add('prompt', [text, letters], oracle.summaryPrompt(text));
}
function clean(raw) {
  add('clean', [raw], oracle.cleanReply(raw), asciiClean(raw), 'trim');
}
function cut(text, limit, tsValue = text.slice(0, Math.max(0, limit))) {
  add('cut', [text, limit], tsValue, wholeCut(text, limit), 'surrogate');
}
function latest(statuses, bodies) {
  const session = turns(statuses, bodies);
  const expected = statuses.length === bodies.length
    ? verdict(() => Number(oracle.latestFinishedTurn(session)), {'no-reply': -1})
    : -1;
  add('latest', [statuses.length, ...statuses, ...bodies], expected);
}
function body(found, code) {
  add('body', [found, code], verdict(() => {
    oracle.replyBody(turns(found ? [code] : [], [true]), '0');
    return 0;
  }, {'no-reply': 1, 'reply-growing': 2}));
}
function target(units, scope) {
  const text = 'a'.repeat(units);
  const session = turns([3], [true]);
  if (scope === 'reply') session.turns[0].body = text;
  const result = verdict(() => oracle.targetOf(session, '0', scope, text),
    {'too-short': 1, 'too-long': 2, 'no-reply': 3});
  add(scope, [units], typeof result === 'number' ? result : 0);
}

for (const [i, pattern] of oracle.LIGHT_PATTERNS.entries()) {
  for (const id of ['', pattern, pattern.toUpperCase(), 'x-' + pattern + '-v2', 'not-it']) match(id, i);
  model([pattern.toUpperCase()]);
}
for (const id of ['gemini', 'MINImodel', 'xmini', 'MINI2', 'éMINI한', 'gemini-mini', 'haiKu']) {
  match(id, 2);
  match(id, 0);
}
for (const ids of [[], ['', 'other'], ['luna', 'haiku'], ['haiku-FAST', 'luna'], ['haiku-1', 'haiku-2'],
  ['lite', 'flash-lite'], ['haiKu', 'luna'], ['gemini', 'fast-mini', 'small']]) model(ids);

for (const [script, count, total] of [['あ', 1, 20], ['한', 1, 5], ['中', 3, 10]]) {
  for (let multiple = 1; multiple <= Math.floor(4000 / total); multiple++) {
    for (const delta of [-1, 0]) {
      const n = count * multiple + delta;
      language(script.repeat(n) + 'a'.repeat(total * multiple - n));
    }
  }
}
for (const text of ['', '🙂!?', '한中あ', '\u3040\u30ffA', '\u3400\u9fff', '\uac00\ud7a3',
  '.'.repeat(3999) + 'あ', '.'.repeat(4000) + 'あ',
  '.'.repeat(3999) + '𐐀あ', '.'.repeat(3998) + '𐐀あ']) language(text);

for (const raw of ['', 'a', ' \t\r\n\v\f ', '\x60\x60\x60\n\x60\x60\x60', '\x60'.repeat(6),
  '\x60\x60\x60\n\n\x60\x60\x60', '\x60\x60\x60ts\r\n answer \r\n\x60\x60\x60',
  '\x60\x60\x60', '~~~', '~~~\n~~~\ninner\n~~~\n~~~', '\x60\x60\x60\nbody\n~~~',
  '~~~\nbody\x60\x60\x60', '~~~\n\nbody\n\n~~~', '  한글  ', '\u00a0answer\ufeff',
  '\ufeff~~~\n body \n~~~', '~~~\n\u2003answer\u2003\n~~~']) clean(raw);

for (const limit of [0, 1, 2, 3, 79, 80, 81, 39999, 40000, 40001]) {
  cut('🙂한z', limit);
}
const quote = 'x'.repeat(oracle.QUOTE_CHARS - 1) + '🙂y';
const reply = 'x'.repeat(replyMax - 1) + '🙂y';
cut(quote, oracle.QUOTE_CHARS, oracle.targetOf(turns([3], [true]), '0', 'selection', quote).quote);
cut(reply, replyMax, oracle.targetOf({turns: [{id: '0', status: 'finished', body: reply}]}, '0', 'reply').text);
for (const units of [0, 1, 79, 80, 81, 399, 400, 401, 19999, 20000, 20001, 39999, 40000, 40001]) {
  target(units, 'selection');
  target(units, 'reply');
}
for (const code of [-1, 0, 1, 2, 3, 4]) {
  body(false, code);
  body(true, code);
  latest([3, code], [true, true]);
  latest([code], [false]);
}
latest([], []);
latest([3], []);
latest([3, 3, 3], [true, true, false]);

let state = Number(seed) >>> 0;
const next = max => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % max;
};
const pick = values => values[next(values.length)];
const list = (max, generate) => Array.from({length: next(max)}, generate);
const ids = ['haiku', 'luna', 'mini', 'gemini', 'flash-lite', 'lite', 'FLASH', 'small',
  'terra', 'haiKu', 'unrelated', 'fast-luna'];
const fences = ['\x60\x60\x60', '~~~', ''];
for (let i = 0; i < Number(randomCount); i++) {
  const id = () => pick(['', 'v-', 'FAST-', 'gem']) + pick(ids) + pick(['', '-1', 'x', '🙂']);
  const content = list(90, () => pick(['a', 'Z', 'あ', '한', '字', '🙂', '𐐀', '\n', '\t', '.', ' '])).join('');
  switch (next(7)) {
    case 0: match(id(), next(8)); break;
    case 1: model(list(21, id)); break;
    case 2: language(content); break;
    case 3: clean(pick(fences) + '\n' + content + '\n' + pick(fences)); break;
    case 4: cut(content, next(90)); break;
    case 5: {
      const statuses = list(12, () => next(7) - 1);
      latest(statuses, statuses.map(() => Boolean(next(2))));
      break;
    }
    case 6: target(next(40002), pick(['reply', 'selection'])); break;
  }
}
for (const difference of ['case fold', 'trim', 'surrogate']) {
  assert(cases.some(test => test.difference === difference), difference);
}
process.stdout.write(JSON.stringify(cases));
