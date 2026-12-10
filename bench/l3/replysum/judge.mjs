import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// `cutFile` holds the Lair line ranges run.py checked by number and hash, shared file first. No Lair text lives here.
const [cutFile, seed, randomCount] = process.argv.slice(2);
const ts = readFileSync(cutFile, 'utf8').split('\n').filter(line => !line.trimStart().startsWith('//')).join('\n');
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
// Spec judge: the Lair functions themselves, with the non-ASCII characters they would fold or trim hidden first.
const asciiFold = text => text.replace(/[^\x00-\x7f]/g, '\x01');
const asciiMatch = (id, pattern) => oracle.matchesPattern(asciiFold(id), pattern);
const asciiPick = ids => {
  const masked = ids.map(asciiFold);
  const picked = oracle.lightestModel(masked, '');
  return picked ? masked.indexOf(picked) : -1;
};
const unicodeSpace = [...'\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
const asciiClean = raw => {
  const hidden = unicodeSpace.reduce((text, c, i) => text.replaceAll(c, String.fromCharCode(0xe000 + i)), raw);
  return unicodeSpace.reduce((text, c, i) => text.replaceAll(String.fromCharCode(0xe000 + i), c), oracle.cleanReply(hidden));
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
  assert.equal(statuses.length, bodies.length);
  const session = turns(statuses, bodies);
  const expected = verdict(() => Number(oracle.latestFinishedTurn(session)), {'no-reply': -1});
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
// Fixed cases (inputs the generator rarely or never makes), appended after the random ones.
const generated = cases.length;
for (let code = 0; code < 32; code++) {
  const c = String.fromCharCode(code);
  for (const id of [c + 'mini', 'mi' + c + 'ni', 'mini' + c]) { match(id, 2); model([id]); }
  for (const text of [c + '한글', '한' + c + '글', '한글' + c]) language(text);
  for (const raw of [c + 'ab', 'a' + c + 'b', 'ab' + c, c + '~~~\nbody\n~~~' + c]) clean(raw);
  cut(c + 'ab' + c, 3);
}
for (const list of [[], ['mini'], ['MINI'], ['x-mini-y'], ['minimal'], ['fast'], ['FAST'], ['fast', 'FAST']]) model(list);
for (const text of ['', 'a', 'a'.repeat(4000)]) language(text);
for (const units of [0, 79, 80, 81, 399, 400, 401, 19999, 20000, 20001, 39999, 40000, 40001]) {
  target(units, 'selection');
  target(units, 'reply');
}
latest([], []);
for (const code of [0, 1, 2, 3]) {
  body(true, code);
  latest([code], [true]);
  latest([code], [false]);
}
for (let limit = 0; limit <= 4; limit++) {
  cut('🙂🙂', limit);
  cut('a🙂b', limit);
}
for (const raw of ['~~~\n\n~~~', '\x60\x60\x60\n\x60\x60\x60', '~~~\nbody', '\x60\x60\x60ts\nbody', '~~~\n']) clean(raw);
process.stderr.write(`fixed cases ${cases.length - generated}\n`);
for (const difference of ['case fold', 'trim', 'surrogate']) {
  assert(cases.some(test => test.difference === difference), difference);
}
process.stdout.write(JSON.stringify(cases));
