import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { fileURLToPath } from 'node:url';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string', default: fileURLToPath(new URL('./lair-copy/', import.meta.url)) },
  seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '300' },
} });

// Lair 8bd72631. Compare each line before removing TypeScript annotations.
const pins = {
  "parts": [
    "history",
    268,
    [
      "const DELEGATION_PARTS = ['task', 'result', 'partial', 'activity'] as const;"
    ]
  ],
  "page": [
    "history",
    281,
    [
      "  function textPage(text: string, offset: unknown, head: Record<string, unknown> = {}, whole?: { total: number; from: number }): Record<string, unknown> {",
      "    // whole 이 있으면 text 는 전체 글의 from 위치부터 이어지는 일부이고, 위치·total 은 전체 글 기준으로 낸다.",
      "    const from = whole?.from ?? 0;",
      "    const total = whole?.total ?? text.length;",
      "    // 글 끝을 넘은 위치(읽는 사이 글이 짧아진 때 포함)는 끝으로 당긴다(offset 이 end 보다 크지 않게).",
      "    const start = alignOffset(text, Math.min(offsetOf(offset), total) - from) + from;",
      "    const build = (body: string, end: number) => ({ ...head, offset: start, end, total, ...(end < total ? { nextOffset: end } : {}), text: body });",
      "    const { body, end } = fitSlice(text, start - from, (part, last) => build(part, last + from));",
      "    return build(body, end + from);",
      "  }"
    ]
  ],
  "delegation": [
    "history",
    292,
    [
      "  function readDelegation(sessionId: unknown, delegationId: unknown, part: unknown, offset: unknown): Record<string, unknown> {",
      "    if (part !== undefined && !DELEGATION_PARTS.includes(part as DelegationPart)) throw new WireError(wire('wireWork.aiResult.delegationPartInvalid'), 'part 는 task·result·partial·activity 중 하나여야 합니다.');",
      "    const chosen: DelegationPart = (part as DelegationPart | undefined) ?? 'result';",
      "    const found = deps.readDelegation(sessionId, delegationId);",
      "    // 요청한 part 의 글만 조립한다. 활동 글은 activity 일 때만, 그것도 offset 이 닿는 범위만 만들고, 다른 part 응답에는 활동 줄 수(activityCount)만 싣는다.",
      "    const base = { part: chosen, taskLength: found.task.length, resultLength: found.result.length, partialLength: found.partialResult?.length ?? 0 };",
      "    if (chosen === 'activity') {",
      "      const window = activityWindow(found.activity, offsetOf(offset));",
      "      return textPage(window.text, offset, { ...base, activityLength: window.total, ...(found.missing ? { missing: true } : {}) }, window);",
      "    }",
      "    const text = chosen === 'task' ? found.task : chosen === 'partial' ? found.partialResult ?? '' : found.result;",
      "    return textPage(text, offset, { ...base, activityCount: found.activity?.length ?? 0, ...(found.missing ? { missing: true } : {}) });",
      "  }"
    ]
  ],
  "entry": [
    "history",
    307,
    [
      "  function activityEntryText(entry: DelegationActivity): string {",
      "    const head = `${entry.state} ${entry.kind} ${entry.target ?? entry.tool}${entry.exitCode !== undefined ? ` (exit ${entry.exitCode})` : ''}`;",
      "    const tail = entry.outputTail ? `\\n${entry.outputTail.trimEnd().split('\\n').map(line => `  ${line}`).join('\\n')}${entry.outputTruncated ? '\\n  …(truncated)' : ''}` : '';",
      "    return head + tail;",
      "  }"
    ]
  ],
  "window": [
    "history",
    317,
    [
      "  function activityWindow(list: DelegationActivity[] | undefined, offset: number): { text: string; from: number; total: number } {",
      "    const wantFrom = Math.max(0, offset - 1);",
      "    const wantTo = offset + AI_RESULT_BYTES + 2;",
      "    const pieces: string[] = [];",
      "    let pos = 0;",
      "    let pieceStart = 0;",
      "    (list ?? []).forEach((entry, index) => {",
      "      const piece = (index > 0 ? '\\n' : '') + activityEntryText(entry);",
      "      const at = pos;",
      "      pos += piece.length;",
      "      if (pos > wantFrom && at < wantTo) {",
      "        if (!pieces.length) pieceStart = at;",
      "        pieces.push(piece);",
      "      }",
      "    });",
      "    const from = Math.min(wantFrom, pos);",
      "    return { text: pieces.join('').slice(from - pieceStart, wantTo - pieceStart), from, total: pos };",
      "  }"
    ]
  ],
  "queue": [
    "history",
    342,
    [
      "  function queueItemOf(item: QueuedRequest): QueueItem {",
      "    const text = redactProviderKeys(item.text);",
      "    const waiting = item.waitingFor;",
      "    const kind = !waiting ? undefined : waiting.prep ? 'prep' : waiting.children ? 'children' : waiting.engineUpdate ? 'engine-update' : waiting.admin ? 'admin' : 'session';",
      "    return { id: item.id, state: item.state, textVersion: TEXT_VERSION_SLOT, text: clipChars(text, 200), ...(text.length > 200 ? { textTruncated: true } : {}),",
      "      ...(item.attachments?.length ? { attachments: item.attachments.length } : {}), ...(item.delivery ? { delivery: true } : {}), ...(item.mode ? { mode: item.mode } : {}),",
      "      ...(item.heldReason ? { heldReason: clipChars(redactProviderKeys(item.heldReason), 200) } : {}),",
      "      ...(item.heldReasonI18n ? { heldReasonI18n: { key: item.heldReasonI18n.key } } : {}),",
      "      ...(waiting && kind ? { waitingFor: { kind, sessionId: waiting.sessionId, title: clipChars(redactProviderKeys(waiting.title), 120), ...(waiting.stuck ? { stuck: clipChars(redactProviderKeys(waiting.stuck), 200) } : {}) } } : {}) };",
      "  }"
    ]
  ],
  "trim": [
    "history",
    354,
    [
      "  function trimQueueItem(item: QueueItem, chars: number): QueueItem {",
      "    const text = clipChars(item.text, chars);",
      "    return { ...item, text, ...(text !== item.text ? { textTruncated: true } : {}),",
      "      ...(item.heldReason !== undefined ? { heldReason: clipChars(item.heldReason, chars) } : {}),",
      "      ...(item.waitingFor ? { waitingFor: { ...item.waitingFor, title: clipChars(item.waitingFor.title, chars), ...(item.waitingFor.stuck !== undefined ? { stuck: clipChars(item.waitingFor.stuck, chars) } : {}) } } : {}) };",
      "  }"
    ]
  ],
  "surrogates": [
    "ai-result",
    35,
    [
      "const isHighSurrogate = (code: number): boolean => code >= 0xd800 && code <= 0xdbff;",
      "const isLowSurrogate = (code: number): boolean => code >= 0xdc00 && code <= 0xdfff;"
    ]
  ],
  "align": [
    "ai-result",
    39,
    [
      "export function alignOffset(text: string, offset: number): number {",
      "  return offset > 0 && offset < text.length && isLowSurrogate(text.charCodeAt(offset)) && isHighSurrogate(text.charCodeAt(offset - 1)) ? offset - 1 : offset;",
      "}"
    ]
  ],
  "fit": [
    "ai-result",
    68,
    [
      "export function fitSlice(text: string, offset: number, build: (body: string, end: number) => unknown): { body: string; end: number } {",
      "  const total = text.length;",
      "  if (offset >= total) return { body: '', end: total };",
      "  // UTF-16 글자 하나는 JSON 에서 1바이트 이상이라 예산보다 많은 글자는 들지 않는다(남은 전문을 직렬화하지 않는다).",
      "  const size = largestFit(Math.min(total - offset, AI_RESULT_BYTES), count => bytesOf(build(text.slice(offset, offset + count), offset + count)) <= AI_RESULT_BYTES);",
      "  let end = offset + size;",
      "  if (end < total && isHighSurrogate(text.charCodeAt(end - 1)) && isLowSurrogate(text.charCodeAt(end))) end += end - 1 > offset ? -1 : 1;",
      "  return { body: text.slice(offset, end), end };",
      "}"
    ]
  ],
  "clip": [
    "ai-result",
    109,
    [
      "export function clipChars(text: string, chars: number): string {",
      "  if (text.length <= chars) return text;",
      "  const end = chars > 0 && isHighSurrogate(text.charCodeAt(chars - 1)) ? chars - 1 : chars;",
      "  return text.slice(0, end);",
      "}"
    ]
  ]
};
const source = Object.fromEntries(['history', 'ai-result'].map(file => [file,
  readFileSync(join(values['lair-copy'], 'src/backend/requests', file + '.ts'), 'utf8').split(/\r?\n/)]));
function pinned(name) {
  const [file, first, lines] = pins[name];
  lines.forEach((line, index) => assert.equal(source[file][first - 1 + index], line, file + ':' + (first + index)));
  return lines.join('\n');
}

const surrogate = pinned('surrogates').replaceAll(': number', '').replaceAll(': boolean', '');
const align = pinned('align').replace('export ', '').replaceAll(': string', '').replaceAll(': number', '');
const clip = pinned('clip').replace('export ', '').replaceAll(': string', '').replaceAll(': number', '');
const page = pinned('page').replace(/function textPage\(.*$/m, 'function textPage(text, offset, head = {}, whole) {').replaceAll(': string', '').replaceAll(': number', '');
const fit = pinned('fit').replace(/export function fitSlice\(.*$/m, 'function fitSlice(text, offset, build) {');
const entry = pinned('entry').replace('entry: DelegationActivity): string', 'entry)');
const windowSource = pinned('window')
  .replace(/function activityWindow\(.*$/m, 'function activityWindow(list, offset) {')
  .replace('pieces: string[]', 'pieces')
  .replace('activityEntryText(entry)', 'entry');
const queue = pinned('queue').replace('item: QueuedRequest): QueueItem', 'item)');
const trim = pinned('trim').replace('item: QueueItem, chars: number): QueueItem', 'item, chars)');
const parts = pinned('parts').replace(' as const', '');
const delegation = pinned('delegation')
  .replace(/function readDelegation\(.*$/m, 'function readDelegation(sessionId, delegationId, part, offset) {')
  .replace('part as DelegationPart', 'part')
  .replace('chosen: DelegationPart', 'chosen')
  .replace('part as DelegationPart | undefined', 'part');
const oracle = new Function('AI_RESULT_BYTES', 'forcedCount', `
  const deps = {readDelegation: () => ({task: 'T', result: 'R', partialResult: 'P', activity: []})};
  const WireError = Error, wire = key => key, TEXT_VERSION_SLOT = '';
  const redactProviderKeys = text => text, offsetOf = offset => offset;
  const largestFit = () => forcedCount, bytesOf = () => 0;
  ${surrogate}\n${align}\n${clip}\n${entry}\n${windowSource}\n${fit}\n${page}\n${queue}\n${trim}\n${parts}\n${delegation}
  return {alignOffset, clipChars, activityEntryText, activityWindow, textPage, queueItemOf, trimQueueItem, readDelegation};
`);
const ts = oracle(3000, 0);
const hex = text => Buffer.from(text).toString('hex') || '-';
const cases = [];
function add(op, args, expected, extra = {}) {
  cases.push({input: [op, ...args].join(' '), expected: String(expected), ...extra});
}
function entryCase(state, kind, target, exitCode, tail, truncated, extra) {
  const expected = ts.activityEntryText({state, kind, target, exitCode, outputTail: tail, outputTruncated: truncated});
  add('entry', [hex(state), hex(kind), hex(target), +(exitCode !== undefined), exitCode ?? 0, hex(tail), +truncated], hex(expected), extra);
  return expected;
}
function pageCases(text, offset, from, total) {
  const page = ts.textPage(text, offset, {}, {from, total});
  add('start', [hex(text), offset, from, total], page.offset);
  add('next', [page.end, total], page.nextOffset ?? -1);
}
function textCases(text, chars) {
  add('units', [hex(text)], text.length);
  const clipped = ts.clipChars(text, chars);
  add('clip', [hex(text), chars], Buffer.byteLength(clipped));
  for (const was of [false, true]) {
    add('trim', [+was, hex(text), chars], +(ts.trimQueueItem({text, textTruncated: was}, chars).textTruncated));
  }
}
let leftNarrowed = 0;
let rightNarrowed = 0;
let bothNarrowed = 0;
function windowCase(entries, offset, budget, extra) {
  const joined = entries.join('\n');
  const ref = oracle(budget, 0).activityWindow(entries, offset);
  assert.equal(ref.total, joined.length);
  const low = /^[\uDC00-\uDFFF]/.test(ref.text);
  const high = /[\uD800-\uDBFF]$/.test(ref.text);
  const expected = ref.text.slice(+low, ref.text.length - +high);
  const from = ref.from + +low;
  assert.equal(Buffer.from(expected).toString(), expected);
  assert.ok(expected.length <= budget + 3);
  leftNarrowed += +low;
  rightNarrowed += +high;
  bothNarrowed += +(low && high);
  const whole = {from, total: ref.total};
  const start = ts.textPage(ref.text, offset, {}, ref).offset;
  const ends = [];
  const pages = [];
  for (let count = 0; count <= Math.min(budget, ref.total - start); count++) {
    const refPage = oracle(budget, count).textPage(ref.text, offset, {}, ref);
    const specPage = oracle(budget, count).textPage(expected, offset, {}, whole);
    assert.deepEqual(specPage, refPage);
    assert.equal(refPage.text, joined.slice(refPage.offset, refPage.end));
    ends.push(refPage.end);
    pages.push([refPage.offset, refPage.end, refPage.nextOffset ?? -1, hex(refPage.text)].join(','));
  }
  add('window', [offset, budget, entries.length, ...entries.map(hex), ...ends],
    [from, ref.total, hex(expected), ...pages].join(' '), {...extra, pages: pages.length, ...(low || high ? {kd: 'KD-1'} : {})});
}
function queueCase(text, count, delivery, mode, held, stuck, mask) {
  const has = !!(mask & 16), prep = !!(mask & 8), children = !!(mask & 4);
  const engineUpdate = !!(mask & 2), admin = !!(mask & 1);
  const row = ts.queueItemOf({text, attachments: Array(count), delivery, mode: mode ? 'm' : '',
    heldReason: held, waitingFor: has ? {prep, children, engineUpdate, admin, title: '', stuck} : undefined});
  const code = [undefined, 'prep', 'children', 'engine-update', 'admin', 'session'].indexOf(row.waitingFor?.kind);
  add('kind', [+has, +prep, +children, +engineUpdate, +admin], code);
  add('flags', [hex(text), count, +delivery, +mode, hex(held), hex(stuck), code],
    code * 64 + +!!row.textTruncated + 2 * +!!row.attachments + 4 * +!!row.delivery +
    8 * +!!row.mode + 16 * +(row.heldReason !== undefined) + 32 * +(row.waitingFor?.stuck !== undefined));
}

for (const part of [undefined, 'task', 'result', 'partial', 'activity', '', 'TASK', '😀']) {
  let code = -1;
  try { code = ['task', 'result', 'partial', 'activity'].indexOf(ts.readDelegation('', '', part, 0).part); }
  catch (error) { assert.equal(error.message, 'wireWork.aiResult.delegationPartInvalid'); }
  add('part', [+(part !== undefined), hex(part ?? 'ignored')], code);
}
const whitespace = Array.from({length: 5}, (_, i) => String.fromCharCode(i + 9)).join('') +
  ' \u00a0\u1680' + Array.from({length: 11}, (_, i) => String.fromCharCode(i + 0x2000)).join('') +
  '\u2028\u2029\u202f\u205f\u3000\ufeff';
for (const tail of ['', '\n', '😀\r\n\nλ', whitespace, '\u0085', '\u180e', '\u200b', ...whitespace]) {
  for (const exit of [undefined, 0, -73, Number.MAX_SAFE_INTEGER]) {
    entryCase('done', 'tool', '', exit, tail, true);
    entryCase('', '', 'x', exit, 'body' + tail, false);
  }
}
for (const exit of [-(2n ** 63n), 2n ** 63n - 1n]) entryCase('done', 'kind', 'target', exit, '', false);
pageCases('😀', Number.MAX_SAFE_INTEGER, 0, 2);
pageCases('😀', 0, 1, 3);
windowCase(['😀'], Number.MAX_SAFE_INTEGER, 0);
for (const t of ['', 'a', '😀', 'a😀é中😀z', '😀😀😀😀', '\0\n', '😀'.repeat(101)]) {
  for (const limit of [0, 1, 2, 3, 4, 199, 200, 201, t.length, t.length + 1]) textCases(t, limit);
  if (t.length < 20) for (let offset = 0; offset <= t.length + 2; offset++) pageCases(t, offset + 3, 3, t.length + 3);
}
for (const entries of [[], [''], ['', '', ''], ['😀😀😀😀'], ['a😀', '', '😀b', '字😀z']]) {
  for (let offset = 0; offset < 16; offset++) {
    for (let budget = 0; budget < 6; budget++) windowCase(entries, offset, budget);
  }
}
for (let mask = 0; mask < 32; mask++) {
  for (const n of [199, 200, 201]) queueCase('a'.repeat(n), mask % 2, !!(mask & 2), !!(mask & 4), mask & 8 ? ' ' : '', '😀', mask);
}
let seed = Number(values.seed) >>> 0;
function pick(n) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return Math.floor(seed / 2 ** 32 * n);
}
const glyphs = [...'abcλé中😀🦉\n\r\t\0', ...whitespace];
const randomText = n => Array.from({length: pick(n + 1)}, () => glyphs[pick(glyphs.length)]).join('');
for (let i = 0; i < Number(values.random); i++) {
  const line = randomText(35);
  textCases(line, pick(48));
  const entry = entryCase(randomText(8), 'kind', randomText(10), pick(99) - 49, line, !!pick(2));
  const entries = Array.from({length: pick(7)}, () => pick(2) ? entry : randomText(15));
  windowCase(entries, pick(entries.join('\n').length + 4), pick(13));
  pageCases(line, pick(line.length + 6), pick(5), line.length + 5);
  queueCase(line.repeat(12), pick(3), !!pick(2), !!pick(2), randomText(3), randomText(3), pick(32));
}
assert.ok(leftNarrowed && rightNarrowed && bothNarrowed);
windowCase(Array.from({length: 500}, (_, i) => 'done tool target ' + i + '\n  😀 output data'),
  7000, 3000, {smoke: 'activity_window L'});
entryCase('done', 'tool', 'target😀', 0, 'Some output 😀 with detail\nSecond line\nThird line\u3000\n', true, {smoke: 'entry_text M'});
const clipSmoke = 'ASCII and UTF-8 😀 é 中 '.repeat(20);
add('clip', [hex(clipSmoke), 200], Buffer.byteLength(ts.clipChars(clipSmoke, 200)), {smoke: 'clip_len M'});
console.log(JSON.stringify(cases));
