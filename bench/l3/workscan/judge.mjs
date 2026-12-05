import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [copy, seed = '1', randomCount = '600'] = process.argv.slice(2);
const source = readFileSync(join(copy, 'src/backend/migrate/work-scan-engines.ts'), 'utf8').split('\n');
// The fixtures below are the pinned lines, with original whitespace.
const pinned = {
  "48": "/** 폴더 하나에서 머리를 읽어 보는 가장 최근 표본 수 */",
  "49": "const SAMPLE_NEWEST = 8;",
  "50": "/** Codex 앱 서버 전체 훑기 제한 시간 */",
  "51": "const CODEX_SCAN_MS = 120_000;",
  "52": "const CODEX_PAGE = 50;",
  "53": "/** Codex 롤아웃 첫 줄에서 읽는 앞쪽 바이트(첫 줄이 64KB 를 넘기도 해서 칸만 뽑는다) */",
  "54": "const CODEX_HEAD_BYTES = 16 * 1024;",
  "55": "/** 앱 서버를 못 쓸 때 파일 수준 훑기로 대체하는 오류 코드 */",
  "56": "const CODEX_FALLBACK_CODES: ReadonlySet<string> = new Set(['engine-missing', 'codex-unsupported', 'read-failed']);",
  "63": "/** mtime 최신 max 개만 남기는 작은 목록에 넣는다 */",
  "64": "function keepNewest<T extends { mtimeMs: number }>(list: T[], item: T, max: number): void {",
  "65": "  list.push(item);",
  "66": "  list.sort((a, b) => b.mtimeMs - a.mtimeMs);",
  "67": "  if (list.length > max) list.length = max;",
  "68": "}",
  "69": "",
  "70": "/** total 을 weights 비율로 나눈다(반올림, 합이 total 이 되게 마지막에 나머지) */",
  "71": "function shareOut(total: number, weights: readonly number[]): number[] {",
  "72": "  const sum = weights.reduce((acc, weight) => acc + weight, 0);",
  "73": "  const out: number[] = [];",
  "74": "  let given = 0;",
  "75": "  weights.forEach((weight, index) => {",
  "76": "    const part = index === weights.length - 1 ? total - given : Math.min(total - given, Math.round(total * weight / sum));",
  "77": "    out.push(part);",
  "78": "    given += part;",
  "79": "  });",
  "80": "  return out;",
  "81": "}",
  "82": "",
  "83": "/**",
  "84": " * 표본의 cwd 로 전체 수를 나눠 sink 로 보낸다(Claude·Grok 공통). cwd 없는 표본은 세지 않는다.",
  "85": " * cwd 가 있는 표본이 없으면 fallbackFolder 한 곳에 전체 수를 보낸다(절대 경로가 아니면 훑기 쪽이 unknown 으로 접는다).",
  "86": " */",
  "87": "function addSampled(",
  "88": "  context: ScanContext, fallbackFolder: string, total: number, lairTotal: number, samples: readonly Sample[], approx: boolean,",
  "89": "): void {",
  "90": "  const groups = new Map<string, { samples: number; human: number; lastMs: number }>();",
  "91": "  for (const sample of samples) {",
  "92": "    if (sample.cwd === undefined) continue;",
  "93": "    const group = groups.get(sample.cwd) ?? { samples: 0, human: 0, lastMs: 0 };",
  "94": "    group.samples++;",
  "95": "    if (sample.human) group.human++;",
  "96": "    group.lastMs = Math.max(group.lastMs, sample.mtimeMs);",
  "97": "    groups.set(sample.cwd, group);",
  "98": "  }",
  "99": "  const engine = context.source.engine;",
  "100": "  if (groups.size === 0) {",
  "101": "    const newest = samples.reduce((acc, sample) => Math.max(acc, sample.mtimeMs), 0);",
  "102": "    context.sink.add({ folder: fallbackFolder, engine, count: total, approx, lair: lairTotal, human: samples.filter(sample => sample.human).length, ...(newest > 0 ? { lastMs: newest } : {}) });",
  "103": "    return;",
  "104": "  }",
  "105": "  const entries = [...groups];",
  "106": "  const weights = entries.map(([, group]) => group.samples);",
  "107": "  const counts = shareOut(total, weights);",
  "108": "  const lairs = shareOut(lairTotal, weights);",
  "109": "  entries.forEach(([folder, group], index) => {",
  "110": "    // 두 배분을 따로 반올림해 lair 가 count 보다 커질 수 있어 count 로 묶는다(어림 값이라 남은 수는 옮기지 않는다)",
  "111": "    context.sink.add({ folder, engine, count: counts[index], approx, lair: Math.min(lairs[index], counts[index]), human: group.human, lastMs: group.lastMs });",
  "112": "  });",
  "113": "}",
  "179": "    return { ...(head.cwd !== undefined ? { cwd: head.cwd } : {}), human: head.entrypoint === undefined || !head.entrypoint.startsWith('sdk') };",
  "191": "/** originator 가 lair 로 시작하거나 source 가 exec 이거나 글자도 undefined 도 아닌 값(객체 등)이면 자동 실행으로 본다. source 가 없으면(undefined) 사람으로 본다 */",
  "192": "function codexAutomated(originator: string | undefined, source: unknown): boolean {",
  "193": "  return /^lair/.test(originator ?? '') || source === 'exec' || (source !== undefined && typeof source !== 'string');",
  "194": "}",
  "195": "",
  "196": "interface CodexTally { count: number; lair: number; human: number; lastMs: number }",
  "197": "",
  "198": "function tally(map: Map<string, CodexTally>, folder: string, lair: boolean, human: boolean, lastMs: number | undefined): void {",
  "199": "  const entry = map.get(folder) ?? { count: 0, lair: 0, human: 0, lastMs: 0 };",
  "200": "  entry.count++;",
  "201": "  if (lair) entry.lair++;",
  "202": "  if (human) entry.human++;",
  "203": "  entry.lastMs = Math.max(entry.lastMs, lastMs ?? 0);",
  "204": "  map.set(folder, entry);",
  "205": "}",
  "206": "",
  "207": "function flush(context: ScanContext, map: Map<string, CodexTally>): void {",
  "208": "  for (const [folder, entry] of map) {",
  "209": "    context.sink.add({ folder, engine: 'codex', count: entry.count, approx: false, lair: entry.lair, human: entry.human, ...(entry.lastMs > 0 ? { lastMs: entry.lastMs } : {}) });",
  "210": "  }",
  "211": "}",
  "235": "      for (const raw of data) {",
  "236": "        const thread = record(raw);",
  "237": "        const id = str(thread?.id);",
  "238": "        const cwd = str(thread?.cwd);",
  "239": "        if (!thread || thread.ephemeral === true || !id || !validThread(id) || !cwd) continue;",
  "240": "        const updated = isoOf(thread.updatedAt);",
  "241": "        tally(folders, cwd, bound.has(`codex:${id}`), !codexAutomated(str(thread.originator), thread.source), updated ? Date.parse(updated) : undefined);",
  "251": "/** 롤아웃 첫 줄 앞쪽에서 칸 하나(글자열)를 뽑는다. engine-terminal.ts findCodexSession 이 읽는 칸과 같은 모양 */",
  "252": "function headField(head: string, key: string): string | undefined {",
  "253": "  const match = new RegExp(`\"${key}\":(\"(?:[^\"\\\\\\\\]|\\\\\\\\.)*\")`).exec(head);",
  "254": "  try { return match ? JSON.parse(match[1]) as string : undefined; } catch { return undefined; }",
  "255": "}",
  "287": "            const id = headField(head, 'id');",
  "288": "            const cwd = headField(head, 'cwd');",
  "289": "            if (!/\"type\":\"session_meta\"/.test(head) || !id || !validThread(id) || !cwd) return;",
  "290": "            // headField 는 글자열 칸만 뽑는다. source 가 객체(`\"source\":{`)면 객체로 넘겨 앱 서버 훑기와 같은 판정(자동)을 쓴다. 칸이 없으면 undefined 라 사람이다.",
  "291": "            const sourceValue = /\"source\":\\s*\\{/.test(head) ? {} : headField(head, 'source');",
  "292": "            tally(folders, cwd, bound.has(`codex:${id}`), !codexAutomated(headField(head, 'originator'), sourceValue), info.mtimeMs);",
  "356": "  const folders = new Map<string, { count: number; lair: number; lastMs: number }>();",
  "357": "  for (const row of rows) {",
  "358": "    const entry = folders.get(row.directory) ?? { count: 0, lair: 0, lastMs: 0 };",
  "359": "    entry.count++;",
  "360": "    if (bound.has(`opencode:${row.id}`)) entry.lair++;",
  "361": "    entry.lastMs = Math.max(entry.lastMs, row.updatedMs);",
  "362": "    folders.set(row.directory, entry);",
  "363": "  }",
  "364": "  for (const [folder, entry] of folders) {",
  "365": "    context.sink.add({ folder, engine: 'opencode', count: entry.count, approx: false, lair: entry.lair, human: entry.count, ...(entry.lastMs > 0 ? { lastMs: entry.lastMs } : {}) });",
  "366": "  }"
};
function lines(from, to) {
  return Array.from({ length: to - from + 1 }, (_, i) => {
    const line = from + i;
    assert.equal(source[line - 1], pinned[line], 'Lair source line ' + line);
    return pinned[line];
  }).join('\n');
}

const oracle = runInNewContext(stripTypeScriptTypes([
  lines(48, 56), lines(63, 113), lines(191, 211), lines(251, 255),
  'const str = v => typeof v === "string" ? v : undefined;',
  'const record = v => v && typeof v === "object" && !Array.isArray(v) ? v : undefined;',
  'function claude(head) {', lines(179, 179), '}',
  'function server(data, validThread) {',
  'const folders = new Map(); const bound = new Set(); const isoOf = () => undefined;',
  lines(235, 241), '} return folders.size > 0; }',
  'function rollout(head, validThread, folders, info, bound) {',
  lines(287, 292), 'return true; }',
  'function meta(head) { const id = "x"; const cwd = "x"; const validThread = () => true;',
  lines(289, 289), 'return true; }',
  'function objectSource(head) { const headField = () => undefined;',
  lines(291, 291), 'return sourceValue !== undefined; }',
  'function opencode(context, rows, bound) {', lines(356, 366), '}',
  '({ SAMPLE_NEWEST, CODEX_SCAN_MS, CODEX_PAGE, CODEX_HEAD_BYTES, CODEX_FALLBACK_CODES,',
  'keepNewest, shareOut, addSampled, claude, codexAutomated, tally, flush,',
  'server, rollout, meta, objectSource, headField, opencode });',
].join('\n')));

const cases = [];
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const vector = values => values.join(',') || '-';
const bool = value => value ? '1' : '0';
function emit(op, args, expected, knownDifference) {
  cases.push({ input: [op, ...args].join(' '), expected: String(expected), ...(knownDifference ?? {}) });
}

function orderKeys(values) {
  if (values.every(Number.isInteger)) return BigInt;
  const view = new DataView(new ArrayBuffer(8));
  return value => {
    assert(value >= 0);
    view.setFloat64(0, value === 0 ? 0 : value);
    return view.getBigInt64(0);
  };
}

const vectorTime = (times, key) => vector(times.map(key));
function newest(times, time, cap) {
  const key = orderKeys([...times, time]);
  const list = times.slice(0, cap).map((mtimeMs, id) => ({ mtimeMs, id }));
  const count = list.length;
  const slots = Array.from({ length: cap }, (_, i) => i);
  const timeSlots = slots.map(i => i < count ? key(list[i].mtimeMs) : 0);
  const idSlots = slots.map(i => i < count ? list[i].id : -1);
  oracle.keepNewest(list, { mtimeMs: time, id: count }, cap);
  emit('newest', [vector(timeSlots), vector(idSlots), count, key(time), count],
    vectorTime(list.map(x => x.mtimeMs), key) + '/' + vector(list.map(x => x.id)));
}

function share(total, weights) {
  const actual = oracle.shareOut(total, weights);
  const guarded = total < 0 || total > 1073741824 || weights.length > 1048576 ||
    weights.some(w => w < 0 || w > 1048576) || weights.reduce((a, b) => a + b, 0) === 0;
  emit('share', [total, vector(weights)], vector(actual),
    guarded && actual.length ? { known: 'share guard', normalized: '-' } : undefined);
}

function aggregate(op, folders, selected, human, hasTime, times, total = 0, lairTotal = 0) {
  const key = orderKeys(times);
  const rows = [];
  const fallback = Symbol('fallback');
  const context = { source: { engine: 'claude' }, sink: { add: row => rows.push(row) } };
  if (op === 'sample') {
    oracle.addSampled(context, fallback, total, lairTotal,
      folders.map((cwd, i) => ({ cwd: selected[i] ? cwd : undefined, human: human[i], mtimeMs: times[i] })), true);
  } else if (op === 'tally') {
    const map = new Map();
    folders.forEach((folder, i) => oracle.tally(map, folder, selected[i], human[i], hasTime[i] ? times[i] : undefined));
    oracle.flush(context, map);
  } else {
    oracle.opencode(context, folders.map((directory, id) => ({ directory, id, updatedMs: times[id] })),
      new Set(selected.flatMap((value, i) => value ? ['opencode:' + i] : [])));
  }
  const args = [folders.length, ...folders.map(hex), vector(selected), vectorTime(times, key)];
  if (op !== 'open') args.push(vector(human));
  if (op === 'sample') args.push(total, lairTotal);
  if (op === 'tally') args.push(vector(hasTime));
  emit(op, args, vector(rows.flatMap(({ folder, count, lair, human, lastMs }) =>
    [folder === fallback ? -1 : folders.findIndex((x, i) => x === folder && (op !== 'sample' || selected[i])),
      count, lair, human, Number(lastMs !== undefined), key(lastMs ?? 0)])));
}

function field(head, key) {
  const result = oracle.headField(head, key);
  const loneSurrogate = result !== undefined && result !== result.toWellFormed();
  let expected = 'none';
  if (loneSurrogate) expected = 'some-js:' + JSON.stringify(result);
  else if (result !== undefined) expected = 'some:' + hex(result);
  emit('field', [hex(head), hex(key)], expected, loneSurrogate
    ? { known: 'lone surrogate UTF-8 encoding', normalized: 'some:' + hex(result.toWellFormed()) }
    : undefined);
}
function sourceObject(head) {
  const result = oracle.objectSource(head);
  // JS recognizes more whitespace than the port's ASCII set.
  const normalized = /"source":[\t-\r ]*\{/.test(head);
  emit('object', [hex(head)], bool(result), result !== normalized
    ? { known: 'non-ASCII JS whitespace', normalized: bool(normalized) } : undefined);
}

for (const name of ['sample_newest', 'codex_scan_ms', 'codex_page', 'codex_head_bytes']) emit(name, [], oracle[name.toUpperCase()]);
for (const code of ['engine-missing', 'codex-unsupported', 'read-failed', '', 'Read-failed', 'read-failed!']) {
  emit('fallback', [hex(code)], bool(oracle.CODEX_FALLBACK_CODES.has(code)));
}
for (const present of [false, true]) {
  for (const origin of ['', 'lai', 'lair', 'lair工具', 'Lair', 'xlair']) {
    for (const [kind, value] of [[0, undefined], [1, ''], [1, 'exec'], [1, 'exec2'], [2, {}], [2, null], [2, false], [2, 0]]) {
      emit('auto', [bool(present), hex(origin), kind, hex(typeof value === 'string' ? value : 'exec')],
        bool(oracle.codexAutomated(present ? origin : undefined, value)));
    }
  }
  for (const entry of ['', 'sd', 'sdk', 'sdk-x', 'SDK', 'xsdk']) {
    emit('claude', [bool(present), hex(entry)], bool(oracle.claude({ entrypoint: present ? entry : undefined }).human));
  }
}
for (const record of [false, true]) for (const ephemeral of [false, true]) {
  for (const valid of [false, true]) for (const id of ['', 'i']) for (const cwd of ['', '/x']) {
    // A truthy non-boolean marker is accepted by the exact === true filter.
    const thread = record ? { ephemeral: ephemeral ? true : 1, id, cwd } : null;
    emit('server', [bool(record), bool(ephemeral), hex(id), bool(valid), hex(cwd)],
      bool(oracle.server([thread], () => valid)));
  }
}
for (const marker of ['', '"type":"session_meta"', '"type": "session_meta"', 'x"type":"session_meta"y']) {
  emit('meta', [hex(marker)], bool(oracle.meta(marker)));
  for (const valid of [false, true]) for (const id of ['', 'i']) for (const cwd of ['', '/x']) {
    const head = marker + '"id":' + JSON.stringify(id) + '"cwd":' + JSON.stringify(cwd);
    emit('rollout', [bool(oracle.meta(head)), hex(id), bool(valid), hex(cwd)],
      bool(oracle.rollout(head, () => valid, new Map(), { mtimeMs: 0 }, new Set())));
  }
}
for (const space of ['', ' ', '\t\n\v\f\r', '\u00a0', '\u2028', '\ufeff', '\u0085', 'x']) {
  sourceObject('"source":' + space + '{');
}
sourceObject('"source" :{');
sourceObject('"source":"x" ... "source": {');

for (const raw of [
  '""', '"x"', '"é한😀"', '"\\uD83D\\uDE00"', '"\\uD800x"', '"\\uDC00"', '"\\uD800\\uD800\\uDC00"',
  '"\\u0041\\u0000\\u20ac"', '"\\ud800\\u0041"', '"\\uD800\\u00x0"', '"\\u123"', '"\\q"',
  '"\\b\\f\\n\\r\\t\\/\\\\\\""', '"\n"', '"\u0001"', '"\u2028"', '"\u2029"', '"unterminated',
  '"\\\n" xx "id":"next"', '"\\\r" xx "id":"next"', '"\\\u2028" xx "id":"next"', '"\\\u2029" xx "id":"next"',
  '"\\x" xx "id":"ignored"', '  "space"', 'null xx "id":"next"', '"first"xx"id":"second"',
]) field('"id":' + raw, 'id');
field('"id" : "x"', 'id');
field('x'.repeat(16375) + '"id":"ok"', 'id');
for (const key of ['cwd', 'originator', 'source']) field('junk"' + key + '":"value"', key);

for (const list of [[], [3], [5, 5, 3], [0.75, 0.5, 0.25], [0, -1, -8]]) {
  for (const limit of [0, 1, 2, 8]) for (const time of list.length ? list : [0, 5]) newest(list, time, limit);
}
for (const time of [3, 2, 5, 6]) newest([5, 5, 3], time, 3);
for (const [total, weights] of [[0, []], [1, [0]], [1, [0, 0]], [-1, [1]], [1073741825, [1]],
  [1, [-1, 4]], [1, [1048577]], [1073741824, [1048576, 1048576]], [7, [4]],
  [1, [1, 1]], [2, [1, 1, 1, 1]], [0, [1, 4]], [8, [0, 3, 0]]]) share(total, weights);

for (const op of ['sample', 'tally', 'open']) {
  aggregate(op, [], [], [], [], [], 5, 3);
  aggregate(op, ['', 'z', '', 'a', 'z'], [1, 1, 1, 1, 0], [1, 0, 0, 1, 1],
    [1, 0, 1, 1, 1], [0, 5, -1, 2, 3], 3, 4);
  aggregate(op, ['z', 'z', 'a'], [0, 0, 0], [1, 0, 1], [0, 1, 1], [0.25, 0.5, 0], 3, 2);
  aggregate(op, ['x', 'y', 'x'], [0, 1, 1], [1, 1, 1], [1, 1, 1], [-4, 0, -1], 1, 1);
}

let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
for (let i = 0; i < Number(randomCount); i++) {
  const n = random(24);
  const list = fn => Array.from({ length: n }, fn);
  const times = list(() => random(32) - 9);
  switch (i % 7) {
    case 0: newest(times.sort((a, b) => b - a), random(32) - 9, random(18)); break;
    case 1: share(random(1073741825), list(() => random(1048577))); break;
    case 2: case 3: case 4:
      aggregate(['sample', 'tally', 'open'][i % 7 - 2], list(() => ['', '/x', '/한', '/😀'][random(4)]),
        list(() => random(2)), list(() => random(2)), list(() => random(2)), times, random(30), random(30));
      break;
    case 5: {
      const key = ['id', 'cwd', 'source', 'originator'][random(4)];
      const raw = list(() => ['a', '\\\\', '\\"', 'é', '🙂', '\\r', '\\u0043', '\\g', '\r', '"'][random(10)]).join('');
      field('x"' + key + '":"' + raw + '" "' + key + '":"second"', key);
      break;
    }
    case 6: sourceObject('x"source":' + ['\n', ' ', '\u3000', 'n'][random(4)] + '{'); break;
  }
}
process.stdout.write(JSON.stringify(cases));
