import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact d0be5789 source lines of src/backend/claude-compact.ts and claude-summary.ts (Unicode escapes keep the Korean text).
const excerpts = [
  ["src/backend/claude-compact.ts", 18, [
    "const SUMMARY_LIMIT = 60_000;",
    "const SUMMARY_CUT_NOTE = '\\n\u2026(\uc694\uc57d\uc774 \uae38\uc5b4 6\ub9cc \uc790\uae4c\uc9c0\ub9cc \ub0a8\uacbc\uc5b4)';",
  ]],
  ["src/backend/claude-compact.ts", 25, [
    "function count(value: unknown): number | undefined {",
    "  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : undefined;",
    "}",
  ]],
  ["src/backend/claude-compact.ts", 31, [
    "function failureError(raw: string): Error {",
    "  if (raw.includes('Not enough messages')) return new WireError(wire('wireEngine.compaction.notEnough'), '\uc904\uc77c \ub9cc\ud07c \ub300\ud654\uac00 \uc313\uc774\uc9c0 \uc54a\uc558\uc5b4.');",
    "  return raw ? new WireError(wire('wireEngine.compaction.errorPrefix', { reason: raw.slice(0, 2000) }), `Claude \uc624\ub958: ${raw.slice(0, 2000)}`)",
    "    : new WireError(wire('wireEngine.compaction.noReason'), 'Claude\uac00 \uc774\uc720\ub97c \uc54c\ub9ac\uc9c0 \uc54a\uc558\uc5b4.');",
    "}",
  ]],
  ["src/backend/claude-compact.ts", 38, [
    "function messageText(message: RecordValue): string {",
    "  const content = object(message.message)?.content;",
    "  if (typeof content === 'string') return content;",
    "  if (!Array.isArray(content)) return '';",
    "  return content.map(object).filter(block => block?.type === 'text' && typeof block.text === 'string')",
    "    .map(block => block!.text as string).join('\\n\\n');",
    "}",
  ]],
  ["src/backend/claude-compact.ts", 159, [
    "          const cut = value.length > SUMMARY_LIMIT;",
    "          summary = cut ? `${value.slice(0, SUMMARY_LIMIT)}${SUMMARY_CUT_NOTE}` : value;",
    "          if (cut) summaryTail = { chars: SUMMARY_CUT_NOTE.length, i18n: wire('wireEngine.compaction.summaryTruncated') };",
  ]],
  ["src/backend/claude-summary.ts", 25, [
    "function count(value: unknown): number { return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : 0; }",
  ]],
  ["src/backend/claude-summary.ts", 29, [
    "const MINIMAL_SYSTEM = 'You summarize the single text given in the user message. Use no tools. Reply only with the requested summary.';",
  ]],
  ["src/backend/claude-summary.ts", 47, [
    "function minimalArgs(input: SummarizeInput): string[] {",
    "  return ['-p', '--output-format', 'stream-json', '--input-format', 'stream-json', '--verbose',",
    "    '--permission-prompt-tool', 'stdio', '--permission-mode', 'manual',",
    "    '--tools', '', '--settings', JSON.stringify({ permissions: { ask: [] }, ...minimalChannelSettingsOf(input.account?.home) }),",
    "    '--strict-mcp-config', '--append-system-prompt', MINIMAL_SYSTEM, '--system-prompt-snapshot', 'off',",
    "    ...(input.model === 'default' ? [] : ['--model', input.model]),",
    "    '--disable-slash-commands', ...(input.threadId ? ['--resume', input.threadId, '--fork-session'] : []), '--no-session-persistence'];",
    "}",
  ]],
];

const sourceLines = new Map();
const pieces = new Map(excerpts.map(([file, first, lines]) => {
  if (!sourceLines.has(file)) sourceLines.set(file, readFileSync(joinPath(lair, file), 'utf8').split(/\r?\n/));
  lines.forEach((line, i) => assert.equal(sourceLines.get(file)[first - 1 + i], line, file + ':' + (first + i)));
  return [file + ':' + first, lines.join('\n')];
}));
const piece = (file, first) => pieces.get('src/backend/' + file + ':' + first);

// Host facts are fakes: object() (copied shape), wire / WireError and the channel settings of the account.
class WireError extends Error { constructor(i18n, message) { super(message); this.i18n = i18n; } }
const wire = (key, params) => ({ key, params });
const objectSource = 'function object(value) { return value !== null && typeof value === "object" && !Array.isArray(value) ? value : undefined; }\n';
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });
const compact = new Function('WireError', 'wire', objectSource + strip([
  piece('claude-compact.ts', 18), piece('claude-compact.ts', 25),
  piece('claude-compact.ts', 31), piece('claude-compact.ts', 38),
  'function cutSummary(value) {\n  let summary;\n  let summaryTail;\n' + piece('claude-compact.ts', 159) + '\n  return { summary, summaryTail, cut: summaryTail !== undefined };\n}',
].join('\n')) + '\nreturn { count, failureError, messageText, cutSummary, SUMMARY_CUT_NOTE, SUMMARY_LIMIT };')(WireError, wire);
const summaryCount = new Function(strip(piece('claude-summary.ts', 25)) + '\nreturn count;')();
const MINIMAL_SYSTEM = new Function(strip(piece('claude-summary.ts', 29)) + '\nreturn MINIMAL_SYSTEM;')();
let channel = {};
const minimalArgs = new Function('minimalChannelSettingsOf', 'MINIMAL_SYSTEM', strip(piece('claude-summary.ts', 47)) + '\nreturn minimalArgs;')(() => channel, MINIMAL_SYSTEM);

// The cited constants and the literals the port repeats.
assert.equal(compact.SUMMARY_LIMIT, 60000);
assert.equal(compact.SUMMARY_CUT_NOTE.length, 22);
const rootText = readFileSync(new URL('./root.pruv', import.meta.url), 'utf8');
assert.ok(rootText.includes('cut_at(value, 60000)') && rootText.includes('cut_at(raw, 2000)'));
assert.ok(rootText.includes(MINIMAL_SYSTEM));
assert.equal(piece('claude-compact.ts', 31).match(/slice\(0, 2000\)/g).length, 2);

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const unhex = text => text === '-' ? '' : Buffer.from(text, 'hex').toString();
const row = (...values) => values.join('\t');
const isHigh = c => c >= 0xd800 && c <= 0xdbff;
// KD-2: a code point straddling the cut is dropped by the port; the TypeScript slice keeps its lone high surrogate.
const wholeUnits = (value, n) => {
  const cut = value.slice(0, n);
  return value.length > n && isHigh(cut.charCodeAt(cut.length - 1)) ? cut.slice(0, -1) : cut;
};

// failureError: verdict code and the 2000-unit reason.
function reasonOf(raw) {
  const error = compact.failureError(raw);
  return { code: error.i18n.key.endsWith('notEnough') ? 1 : error.i18n.key.endsWith('noReason') ? 0 : 2, error };
}
const needle = 'Not enough messages';
const raws = ['', ' ', 'x', needle, 'Not enough message', 'not enough messages', 'Not  enough messages', 'a' + needle + 'b', needle + needle,
  'Not enough', 'ot enough messages', 'N' + needle, 'Not enough messagesNot enough messages'.slice(1), '오류 ' + needle + ' 한글', '한'.repeat(700),
  '한'.repeat(2000), '😀'.repeat(1000), '😀'.repeat(1001), 'a' + '😀'.repeat(1000), 'a'.repeat(1999) + '😀', 'a'.repeat(2000) + '😀',
  'a'.repeat(1998) + '😀', 'é'.repeat(2001), '¿'.repeat(2000), '¿'.repeat(2001), 'x'.repeat(5000) + needle, 'x'.repeat(5000), '\n', needle.toLowerCase(), ' ' + needle,
  'a'.repeat(1999) + '한', 'a'.repeat(2000) + '한', 'a'.repeat(1998) + '한한'];
for (const raw of raws) {
  const { code, error } = reasonOf(raw);
  add('failure/' + JSON.stringify(raw.slice(0, 24)), row('F', hex(raw)), code, Number);
  if (code === 2) {
    const reason = error.i18n.params.reason;
    assert.equal(reason, raw.slice(0, 2000));
    add('reason/' + JSON.stringify(raw.slice(0, 24)) + raw.length, row('R', hex(raw)), wholeUnits(raw, 2000), unhex);
  } else {
    add('reason/other/' + JSON.stringify(raw.slice(0, 24)), row('R', hex(raw)), wholeUnits(raw, 2000), unhex);
  }
}

// summary cut: keep < len(bytes) exactly when `value.length > SUMMARY_LIMIT`.
const byteLength = text => Buffer.byteLength(text);
const summaries = ['a', 'a'.repeat(59999), 'a'.repeat(60000), 'a'.repeat(60001), 'a'.repeat(100000), 'é'.repeat(30000), 'é'.repeat(30001), 'é'.repeat(40000), '¿'.repeat(30000), '¿'.repeat(30001), '\u00bf'.repeat(60001),
  '한'.repeat(20000), '한'.repeat(20001), '한'.repeat(30000), '😀'.repeat(30000), '😀'.repeat(30001), 'a' + '😀'.repeat(30000), 'a' + '😀'.repeat(29999),
  'a'.repeat(59999) + '😀', 'a'.repeat(59998) + '😀', 'a'.repeat(60000) + '😀', '한'.repeat(19999) + '😀😀', '😀'.repeat(29999) + 'ab', '😀'.repeat(29999) + 'abc',
  'é' + 'a'.repeat(59998) + '한', 'é' + 'a'.repeat(59999) + '한'];
for (const value of summaries) {
  const result = compact.cutSummary(value);
  const kept = result.cut ? wholeUnits(value, 60000) : value;
  assert.equal(result.cut, value.length > 60000);
  if (result.cut) assert.equal(result.summary, value.slice(0, 60000) + compact.SUMMARY_CUT_NOTE);
  else assert.equal(result.summary, value);
  add('summary/' + value.length + '/' + byteLength(value), row('K', hex(value)), byteLength(kept), Number);
}

// messageText: kind 0 string content, 2 array, 1 any other content.
const contents = ['', 'hello', '한글 😀', 'a\nb', undefined, null, 5, true, {}, { type: 'text', text: 'x' }, [], [{ type: 'text', text: 'a' }],
  [{ type: 'text', text: 'a' }, { type: 'text', text: 'b' }], [{ type: 'text', text: '' }, { type: 'text', text: '' }],
  [{ type: 'text', text: 'a' }, { type: 'text', text: '' }, { type: 'text', text: 'b' }], [{ type: 'image', text: 'x' }, { type: 'text', text: 'k' }],
  [{ type: 'text', text: 5 }, { type: 'text', text: 'k' }, { type: 'text' }, null, 'str', ['nested'], { text: 'no type' }],
  [{ type: 'text', text: '한글' }, { type: 'tool_use', name: 'x' }, { type: 'text', text: '😀 é' }, { type: 'text', text: '\n' }],
  [{ type: 'text', text: 'x'.repeat(5000) }, { type: 'text', text: 'y'.repeat(3000) }], [null, undefined, 5], [{ type: 'text', text: ' a ' }, { type: 'text', text: 'b\n\n' }],
  Array.from({ length: 300 }, (_, i) => ({ type: i % 7 === 3 ? 'thinking' : 'text', text: 'block ' + i + (i % 5 ? '' : ' 한글') }))];
function messageRow(content) {
  const text = compact.messageText({ message: { content } });
  const kind = typeof content === 'string' ? 0 : Array.isArray(content) ? 2 : 1;
  const blocks = kind === 2 ? content.map(b => b !== null && typeof b === 'object' && !Array.isArray(b) && b.type === 'text' && typeof b.text === 'string' ? b.text : null) : [];
  const lens = blocks.map(b => b === null ? -1 : byteLength(b));
  const joined = blocks.filter(b => b !== null).join('');
  return { text, line: row('M', kind, hex(kind === 0 ? content : ''), hex(joined), lens.length ? lens.join(',') : '-') };
}
contents.forEach((content, i) => { const { text, line } = messageRow(content); add('message/' + i, line, text, unhex); });
// a message without `message` at all behaves like a non-array content
assert.equal(compact.messageText({}), '');

// count: kind 1 an exact integer in i64, any other value kind carries no number.
const numbers = [0, -0, 1, 2, 41, 2147483648, Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER + 1, 2 ** 62, -1, -5, Number.MIN_SAFE_INTEGER, NaN, 1.5, -1.5, 0.5,
  Infinity, -Infinity, 1e300, -1e300, 2 ** 70, '5', '', null, undefined, true, {}, [], 9007199254740990, 4503599627370496];
const hostNumber = value => {
  if (typeof value !== 'number' || !Number.isInteger(value)) return [0, 0n];
  if (Math.abs(value) < 2 ** 63) return [1, BigInt(value)];
  return [value > 0 ? 2 : 3, 0n];
};
numbers.forEach((value, i) => {
  const [kind, big] = hostNumber(value);
  // KD-3: -0 reads as 0 (an i64 has no negative zero).
  const norm = x => x === undefined ? -1 : x + 0;
  add('count/' + i, row('C', kind, big), norm(compact.count(value)), Number);
  add('count0/' + i, row('Z', kind, big), summaryCount(value) + 0, Number);
});

// minimalArgs: the argv joined by NUL.
const models = ['default', 'opus', 'claude-sonnet-5-5', 'a', 'x.y:z/w[1m]', 'defaul', 'Default', 'default2', 'default '.trim() + 'x'];
const threads = [undefined, '', '0123abcd-0123-0123-0123-0123456789ab', 'a'];
const extras = [{}, { enabledPlugins: { 'p@m': false } }, { note: '한글 "q" \\ \n 😀' }, { a: [1, 2, { b: null }] }];
let argvCount = 0;
for (const model of models) {
  for (const threadId of threads) {
    for (const extra of extras) {
      channel = extra;
      const args = minimalArgs({ model, threadId, account: { home: '/h' } });
      const settings = JSON.stringify({ permissions: { ask: [] }, ...extra });
      assert.equal(args[args.indexOf('--tools') + 1], '');
      assert.equal(args[args.indexOf('--settings') + 1], settings);
      assert.ok(args.every(a => !a.includes('\0')));
      assert.equal(args.includes('--model'), model !== 'default');
      assert.equal(args.includes('--resume'), Boolean(threadId));
      add('args/' + argvCount++, row('A', hex(model), hex(threadId ?? ''), hex(settings)), args.join('\0'), unhex);
    }
  }
}

// random mixes
let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];
const bits = ['a', 'Z', ' ', '\n', 'é', '¿', '한', '😀', ' ', '0', needle, 'Not enough', ' messages', 'x'.repeat(400), '한'.repeat(300), '😀'.repeat(250)];
for (let i = 0; i < Number(count); i++) {
  let text = '';
  for (let n = 1 + next() % 12; n > 0; n--) text += pick(bits);
  const { code } = reasonOf(text);
  add('random failure', row('F', hex(text)), code, Number);
  add('random reason', row('R', hex(text)), wholeUnits(text, 2000), unhex);
  let big = '';
  for (let n = 1 + next() % 40; n > 0; n--) big += pick(['a'.repeat(3000), 'é'.repeat(1500), '한'.repeat(1000), '😀'.repeat(750), '😀', 'é', 'a']);
  const cutResult = compact.cutSummary(big);
  add('random summary', row('K', hex(big)), byteLength(cutResult.cut ? wholeUnits(big, 60000) : big), Number);
  const blocks = Array.from({ length: next() % 6 }, () => pick([{ type: 'text', text: wholeUnits(text, 20) }, { type: 'text', text: '' }, { type: 'image' }, { type: 'text', text: 3 }, { type: 'text', text: 'é한😀' }]));
  const { text: expected, line } = messageRow(blocks);
  add('random message', line, expected, unhex);
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair excerpts');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], {
    input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 512 * 1024 * 1024,
  });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const lines = run.stdout.trimEnd().split('\n');
  assert.equal(lines.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    const fields = lines[i].split('|');
    assert.equal(fields.length, 2);
    try {
      assert.deepStrictEqual(fixture.decode(fields[lane === 'hand' ? 0 : 1]), fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, fields.map(f => f.slice(0, 80)), e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
