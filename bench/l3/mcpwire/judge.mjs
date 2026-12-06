import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

// LMAP-QE judge: the pure wire judgements of Lair 5f14b25b src/backend/mcp-client.ts, run from the real source lines
// (asserted line by line against --lair-copy, then evaluated with Node fakes for the I/O around them).
const [copy, seed, random] = process.argv.slice(2);
const pinned = {
  "src/backend/mcp-client.ts": [
    [
      41,
      [
        "function challengeParam(header: string, name: string): string | undefined {",
        "  const match = new RegExp(`(?:^|[\\\\s,])${name}\\\\s*=\\\\s*(?:\"([^\"]*)\"|([^\\\\s,\"]+))`, 'i').exec(header);",
        "  const value = match?.[1] ?? match?.[2];",
        "  return value ? oneLine(value, 200) : undefined;",
        "}"
      ]
    ],
    [
      59,
      [
        "const MAX_LINE = 4 * 1024 * 1024;"
      ]
    ],
    [
      61,
      [
        "const MAX_PAGES = 5;",
        "const MAX_TOOLS = 500;"
      ]
    ],
    [
      68,
      [
        "const UNSUPPORTED = { code: -32601, message: 'Lair 앱은 이 요청을 지원하지 않아.' };"
      ]
    ],
    [
      88,
      [
        "function rpcErrorOf(error: RecordValue): RpcError {",
        "  const code = typeof error.code === 'number' ? error.code : -32603;",
        "  return typeof error.message === 'string' ? new RpcError(code, error.message) : new RpcError(code, '서버 오류', wire('wireMcp.client.serverError'));",
        "}"
      ]
    ],
    [
      107,
      [
        "const object = (value: unknown): RecordValue | undefined =>",
        "  value !== null && typeof value === 'object' && !Array.isArray(value) ? value as RecordValue : undefined;"
      ]
    ],
    [
      116,
      [
        "function oneLine(text: string, max = 300): string {",
        "  const line = text.replace(/\\s+/g, ' ').trim();",
        "  return line.length > max ? line.slice(0, max) : line;",
        "}"
      ]
    ],
    [
      121,
      [
        "function lastLine(text: string): string {",
        "  const lines = text.split(/\\r?\\n/).map(line => line.trim()).filter(Boolean);",
        "  return oneLine(lines[lines.length - 1] ?? '', 200);",
        "}"
      ]
    ],
    [
      130,
      [
        "function serverRequestReply(message: RecordValue): RecordValue {",
        "  const id = message.id as string | number;",
        "  return message.method === 'ping' ? { jsonrpc: '2.0', id, result: {} } : { jsonrpc: '2.0', id, error: UNSUPPORTED };",
        "}"
      ]
    ],
    [
      163,
      [
        "  const onMessage = (message: RecordValue) => {",
        "    if (message.id !== undefined && typeof message.method === 'string') { write(serverRequestReply(message)); return; }",
        "    if (typeof message.id !== 'number') return;",
        "    const entry = pending.get(message.id);",
        "    if (!entry) return;",
        "    pending.delete(message.id);",
        "    const error = object(message.error);",
        "    if (error) entry.reject(rpcErrorOf(error));",
        "    else entry.resolve(message.result);",
        "  };",
        "  const onLine = (line: string) => {",
        "    const text = line.trim();",
        "    if (!text.startsWith('{')) return;",
        "    let parsed: unknown;",
        "    try { parsed = JSON.parse(text); } catch { return; }",
        "    const message = object(parsed);",
        "    if (message) onMessage(message);",
        "  };"
      ]
    ],
    [
      347,
      [
        "  const statusFailure = (status: number, res?: Response): Error => {",
        "    if (launch.oauth && res && (status === 401 || status === 403)) {",
        "      const challenge = res.headers.get('www-authenticate') ?? '';",
        "      const scope = challengeParam(challenge, 'scope');",
        "      const authError = challengeParam(challenge, 'error');",
        "      const message = status === 401",
        "        ? '로그인이 풀렸어. 설정 MCP 연결에서 다시 로그인해 줘'",
        "        : authError === 'insufficient_scope'",
        "          ? `권한이 더 필요해${scope ? `(${scope})` : ''}. 다시 로그인해 줘`",
        "          : '이 계정에는 권한이 없어(HTTP 403)';",
        "      const i18n = status === 401 ? wire('wireWork.mcp.auth.loginLost')",
        "        : authError === 'insufficient_scope' ? (scope ? wire('wireMcp.client.scopeNeeded', { scope }) : wire('wireMcp.client.scopeNeededPlain'))",
        "          : wire('wireMcp.client.forbidden');",
        "      return new McpAuthFailure(status, message, { scope, authError }, i18n);",
        "    }",
        "    if (status === 401 || status === 403) return new McpFailure('connect', `로그인이 필요한 서버야(HTTP ${status})`, wire('wireMcp.client.loginNeededStatus', { status }));",
        "    return new McpFailure('connect', `HTTP ${status}`);",
        "  };"
      ]
    ],
    [
      371,
      [
        "  const pick = (message: RecordValue, id: number, signal: AbortSignal): RecordValue | undefined => {",
        "    if (message.id !== undefined && typeof message.method === 'string') { answerServerRequest(message, signal); return undefined; }",
        "    return message.id === id ? message : undefined;",
        "  };"
      ]
    ],
    [
      376,
      [
        "  const readSse = async (res: Response, id: number, signal: AbortSignal): Promise<RecordValue | undefined> => {",
        "    const reader = res.body?.getReader();",
        "    if (!reader) return undefined;",
        "    const decoder = new TextDecoder();",
        "    let text = '';",
        "    let data: string[] = [];",
        "    let found: RecordValue | undefined;",
        "    const dispatch = () => {",
        "      if (!data.length) return;",
        "      const joined = data.join('\\n');",
        "      data = [];",
        "      let parsed: unknown;",
        "      try { parsed = JSON.parse(joined); } catch { return; }",
        "      for (const item of Array.isArray(parsed) ? parsed : [parsed]) {",
        "        const message = object(item);",
        "        const hit = message ? pick(message, id, signal) : undefined;",
        "        if (hit) found = hit;",
        "      }",
        "    };",
        "    const eat = (line: string) => {",
        "      if (line === '') { dispatch(); return; }",
        "      if (line.startsWith('data:')) data.push(line.slice(5).replace(/^ /, ''));",
        "    };",
        "    try {",
        "      while (!found) {",
        "        const { done, value } = await reader.read();",
        "        if (done) break;",
        "        text += decoder.decode(value, { stream: true });",
        "        if (text.length > MAX_LINE * 2) throw new McpFailure('connect', '서버 응답이 너무 커.', wire('wireMcp.client.tooBig'));",
        "        for (let at = text.search(/\\r\\n|\\n|\\r/); at >= 0; at = text.search(/\\r\\n|\\n|\\r/)) {",
        "          const sep = text.startsWith('\\r\\n', at) ? 2 : 1;",
        "          eat(text.slice(0, at));",
        "          text = text.slice(at + sep);",
        "          if (found) break;",
        "        }",
        "      }",
        "      if (!found) { eat(text); dispatch(); }",
        "    } catch (error) {",
        "      if (signal.aborted) throw abortError();",
        "      throw error;",
        "    } finally {",
        "      reader.cancel().catch(() => undefined);",
        "    }",
        "    return found;",
        "  };"
      ]
    ],
    [
      512,
      [
        "    async tools(signal) {",
        "      const out: RecordValue[] = [];",
        "      let cursor: string | undefined;",
        "      for (let page = 0; page < MAX_PAGES; page++) {",
        "        let result: unknown;",
        "        try {",
        "          result = await wire.request('tools/list', cursor ? { cursor } : undefined, signal);",
        "        } catch (error) {",
        "          if (error instanceof McpFailure || (error as Error).name === 'AbortError') throw error;",
        "          throw new McpFailure('list', oneLine(errorText(error)), wireOf(error));",
        "        }",
        "        const body = object(result);",
        "        const list = Array.isArray(body?.tools) ? body.tools : [];",
        "        for (const item of list) {",
        "          const tool = object(item);",
        "          if (tool) out.push(tool);",
        "          if (out.length >= MAX_TOOLS) return out;",
        "        }",
        "        cursor = typeof body?.nextCursor === 'string' && body.nextCursor ? body.nextCursor : undefined;",
        "        if (!cursor) break;",
        "      }",
        "      return out;",
        "    },"
      ]
    ],
    [
      630,
      [
        "export function usableToolName(name: unknown): name is string {",
        "  return typeof name === 'string' && name.length >= 1 && name.length <= 200 && !/[\\u0000-\\u001f\\u007f-\\u009f\\u2028\\u2029]/.test(name);",
        "}"
      ]
    ],
    [
      634,
      [
        "export function toolInfo(raw: Record<string, unknown>): McpToolInfo | undefined {",
        "  if (!usableToolName(raw.name)) return undefined;",
        "  const annotations = object(raw.annotations);",
        "  return {",
        "    name: raw.name,",
        "    ...(typeof raw.title === 'string' && raw.title ? { title: raw.title } : {}),",
        "    // 설명은 여기서 300자로 자르지 않는다. 저장하는 쪽이 비밀을 가린 뒤 자른다(자른 경계에 비밀 일부가 남지 않게, 고침 확인 1). 큰 값만 막는다.",
        "    ...(typeof raw.description === 'string' ? { description: raw.description.slice(0, 65536) } : {}),",
        "    readOnly: annotations?.readOnlyHint === true,",
        "    ...(typeof annotations?.destructiveHint === 'boolean' ? { destructive: annotations.destructiveHint } : {}),",
        "    fingerprint: toolFingerprint(raw),",
        "  };",
        "}"
      ]
    ]
  ]
};

const file = readFileSync(join(copy, 'src/backend/mcp-client.ts'), 'utf8').split('\n');
for (const [start, expected] of pinned['src/backend/mcp-client.ts']) {
  expected.forEach((line, k) => assert.equal(file[start - 1 + k], line, `src/backend/mcp-client.ts:${start + k}`));
}
const R = (a, b) => file.slice(a - 1, b).join('\n');
const L = (a, b) => stripTypeScriptTypes(R(a, b)).replace(/^export /gm, '');

// ---- Node fakes for what the host owns (spawn, fetch, JSON.parse, error classes, i18n)
const FAKES = `
const wire = key => key;
class McpFailure extends Error { constructor(kind, message) { super(message); this.kind = kind; } }
class McpAuthFailure extends McpFailure { constructor(status, message, info, i18n) { super('auth', message); this.status = status; this.info = info; } }
class RpcError extends Error { constructor(code, message, i18n) { super(message); this.code = code; this.i18n = i18n; } }
const wireOf = () => undefined;
const errorText = error => error instanceof Error ? error.message : String(error);
const abortError = () => new Error('aborted');
`;
const make = (params, body, ret) => new Function(...params, `${FAKES}\n${body}\nreturn ${ret};`);

const oneLineSrc = L(116, 119);
const oracle = make([], [L(41, 45), oneLineSrc, L(121, 124), L(68, 68), L(88, 91), L(130, 133)].join('\n'),
  '{ challengeParam, oneLine, lastLine, rpcErrorOf, serverRequestReply }')();

function stdio() {
  const log = [];
  const parsed = [];
  const pending = new Map([[1, { resolve: () => log.push('resolve'), reject: () => log.push('reject') }]]);
  const write = message => log.push(message.error ? 'error' : 'result');
  const JSONfake = { parse: text => { parsed.push(text); return {}; } };
  const f = make(['pending', 'write', 'JSON'], [L(107, 108), L(68, 68), L(88, 91), L(130, 133), L(163, 180)].join('\n'),
    '{ onMessage, onLine }');
  return { log, parsed, ...f(pending, write, JSONfake) };
}
function picker() {
  const log = [];
  const f = make(['answerServerRequest'], [L(107, 108), L(371, 374)].join('\n'), 'pick');
  return { log, pick: f(() => log.push('answer')) };
}
function statusOracle(oauth) {
  return make(['oauth'], `const launch = { oauth };\n${L(41, 45)}\n${oneLineSrc}\n${L(347, 364)}`, 'statusFailure')(oauth);
}
const usable = make([], L(630, 632), 'usableToolName')();
const toolInfo = make([], [L(630, 632), L(107, 108), 'const toolFingerprint = () => "fp";', L(634, 646)].join('\n'), 'toolInfo')();
const MAX_LINE = make([], L(59, 59), 'MAX_LINE')();

const STOP = new Error('stop');
async function runSse(chunks, stop) {
  const payloads = [];
  const encoder = new TextEncoder();
  let k = 0;
  const reader = {
    read: async () => {
      if (k < chunks.length) return { done: false, value: encoder.encode(chunks[k++]) };
      if (stop) throw STOP;
      return { done: true };
    },
    cancel: () => Promise.resolve(),
  };
  const JSONfake = { parse: text => { payloads.push(text); return {}; } };
  const f = make(['JSON', 'answerServerRequest'], [L(59, 59), L(107, 108), L(371, 374), L(376, 420)].join('\n'), 'readSse');
  let tooBig = false;
  try { await f(JSONfake, () => undefined)({ body: { getReader: () => reader } }, 1, { aborted: false }); }
  catch (error) { if (error === STOP) { /* complete lines only */ } else if (error instanceof Error && error.kind === 'connect') tooBig = true; else throw error; }
  return { payloads, tooBig };
}
async function toolsRun(pages) {
  let calls = 0;
  const wireFake = {
    request: async () => { const i = calls++; const p = pages[Math.min(i, pages.length - 1)]; return p; },
  };
  const f = make([], [L(61, 62), L(107, 108), oneLineSrc, stripTypeScriptTypes(`function build(wire) {\nconst session = {\n${R(512, 534)}\n};\nreturn session;\n}`)].join('\n'), 'build');
  const out = await f()(wireFake).tools({ aborted: false });
  return { out, calls };
}

// ---- helpers
const kd = { cut: 0, undefinedAsEmpty: 0 };
const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex');
const T = text => text === '' ? '-' : `${hex(text)}*1`;
const TT = parts => parts.map(([text, count]) => `${hex(text)}*${count}`).join('+');
function dig(bytes) {
  if (bytes.length === 0) return '-';
  if (bytes.length <= 64) return Buffer.from(bytes).toString('hex');
  let h = 0x811c9dc5;
  for (const c of bytes) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${bytes.length}:${h.toString(16).padStart(8, '0')}`;
}
const D = text => dig(Buffer.from(text, 'utf8'));
// KD-1: a UTF-8 String cannot hold the lone high surrogate that `slice` leaves at a cut inside a pair; the port drops it.
function keep(text) {
  const last = text.charCodeAt(text.length - 1);
  if (text.length > 0 && last >= 0xd800 && last <= 0xdbff) { kd.cut++; return text.slice(0, -1); }
  return text;
}
const add = (label, input, expected) => cases.push({ label, input: input.join(' '), expected: String(expected) });
const flag = value => (value ? 1 : 0);

function oneLineCase(text, max) { add('one_line', ['one_line', max, T(text)], D(keep(oracle.oneLine(text, max)))); }
function lastLineCase(text) { add('last_line', ['last_line', T(text)], D(keep(oracle.lastLine(text)))); }
function paramCase(header, kind) {
  const got = oracle.challengeParam(header, kind === 0 ? 'scope' : 'error');
  if (got === undefined) kd.undefinedAsEmpty++;
  add('param', ['param', kind, T(header)], D(keep(got ?? '')));
}
function lineOkCase(line) {
  const s = stdio();
  s.onLine(line);
  add('line_ok', ['line_ok', T(line)], flag(s.parsed.length > 0));
}
function sseRun(prefix, text, last) {
  return runSse([prefix + text], !last);
}
// `sse open data last text` against the real reader: the state (open, data) is a prefix of data lines; last = false stops
// the stream after the chunk (complete lines only) and the trailer is read from the flush of the complete part.
async function sseCase(open, data, last, text) {
  const prefix = open ? data.split('\n').map(part => `data:${part}\n`).join('') : '';
  const complete = text.slice(0, Math.max(text.lastIndexOf('\n'), text.lastIndexOf('\r')) + 1);
  const whole = last ? await sseRun(prefix, text, true) : await sseRun(prefix, complete, false);
  let trailer = '0';
  if (!last) {
    const flushed = await sseRun(prefix, complete, true);
    assert.equal(flushed.payloads.slice(0, whole.payloads.length).join('\u0000'), whole.payloads.join('\u0000'));
    if (flushed.payloads.length > whole.payloads.length) trailer = '1' + flushed.payloads[flushed.payloads.length - 1];
  }
  add('sse', ['sse', flag(open), T(data), flag(last), T(text)], `${whole.payloads.map(D).join(',')};${D(trailer)}`);
}
async function chunksCase(chunks) {
  const { payloads } = await runSse(chunks, false);
  add('sse_chunks', ['sse_chunks', ...chunks.map(T)], `n=${payloads.length} ${payloads.length ? payloads.map(D).join(',') : '-'}`);
}
function restCase(text) {
  const idx = Math.max(text.lastIndexOf('\n'), text.lastIndexOf('\r')) + 1;
  add('rest', ['rest', T(text)], Buffer.byteLength(text.slice(0, idx), 'utf8'));
}
async function tooBigCase(parts) {
  const text = parts.map(([t, n]) => t.repeat(n)).join('');
  const { tooBig } = await runSse([text], true);
  add('too_big', ['too_big', TT(parts)], flag(tooBig));
}
function nameCase(name) { add('name', ['name', T(name)], flag(usable(name))); }
function keepCase(desc) {
  const info = toolInfo({ name: 't', description: desc });
  add('keep', ['keep', T(desc)], Buffer.byteLength(keep(info.description), 'utf8'));
}
function keepPartsCase(parts) {
  const desc = parts.map(([t, n]) => t.repeat(n)).join('');
  const info = toolInfo({ name: 't', description: desc });
  add('keep', ['keep', TT(parts)], Buffer.byteLength(keep(info.description), 'utf8'));
}
function flagsCase(titleLen, readOnlyKind, destructiveKind) {
  const annotations = {};
  if (readOnlyKind === 1) annotations.readOnlyHint = true; else if (readOnlyKind === 3) annotations.readOnlyHint = 'true'; else if (readOnlyKind === 2) annotations.readOnlyHint = false;
  if (destructiveKind === 1) annotations.destructiveHint = true; else if (destructiveKind === 2) annotations.destructiveHint = false; else if (destructiveKind === 3) annotations.destructiveHint = 'yes';
  const info = toolInfo({ name: 't', ...(titleLen > 0 ? { title: 'x'.repeat(titleLen) } : { title: '' }), annotations });
  const flags = (info.readOnly === true ? 1 : 0) + ('destructive' in info ? 2 : 0) + (info.destructive === true ? 4 : 0) + (info.title ? 8 : 0);
  add('flags', ['flags', titleLen, readOnlyKind === 1 ? 1 : 0, destructiveKind === 1 ? 1 : destructiveKind === 2 ? 2 : 0], flags);
}

// ---- random
let state = Number(seed) >>> 0;
function next(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = list => list[next(list.length)];
const SPACES = [' ', '\t', '\n', '\r', '\r\n', '\u000b', '\f', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', '　', '﻿'];
const NOT_SPACES = ['\u0085', '᠎', '​', '⁠', '￾', '‧', '‪', '、', '¡', 'ᚁ'];
const WORDS = ['a', 'ab', 'xyz', 'é', '한글', '😀', '\u{10041}', '-', '"', ',', '=', 'scope', 'error', 'SCOPE', 'Error', 'ſcope', 'insufficient_scope', 'x'.repeat(40), '한'.repeat(70), '😀'.repeat(60)];
const text = n => Array.from({ length: next(n) }, () => next(3) ? pick(WORDS) : pick(next(4) ? SPACES : NOT_SPACES)).join('');

// ---- cases
for (const text of ['', ' ', 'a', ' a ', 'a  b', 'a\r\nb', ' 　a﻿ b  ', 'x\u0085y', 'x​y', 'x᠎y', '😀', ' 😀 😀 ']) {
  for (const max of [0, 1, 2, 3, 4, 5, 200, 300]) oneLineCase(text, max);
}
for (const [text, max] of [['ab cd', 3], ['ab cd', 2], ['ab cd', 4], ['abc d', 3], ['ab  　 cd', 3], ['a 😀b', 2], ['a 😀b', 3], ['a 😀b', 4], ['a 😀b', 5],
  ['a😀', 1], ['a😀', 2], ['a😀', 3], ['😀😀', 1], ['😀😀', 2], ['😀😀', 3], ['😀😀', 4], ['😀 😀', 3], ['😀 😀', 4], ['😀 😀', 5], ['한 한', 2], ['한 한', 3], [' ab', 2], ['ab ', 2], ['a b c', 3], ['a b c', 4], ['a b c', 5]]) {
  oneLineCase(text, max);
}
for (const unit of ['a', ' ', '한', '😀', 'a ', '😀 ', '\n']) {
  for (const count of [99, 100, 101, 199, 200, 201, 202, 299, 300, 301, 600]) {
    oneLineCase(unit.repeat(count), 300);
    oneLineCase(unit.repeat(count), 200);
    oneLineCase(' ' + unit.repeat(count) + ' ', 200);
  }
}
for (const text of ['', ' ', '\n', 'a', 'a\n', '\na', 'a\nb', 'a\r\nb\r\n', 'a\n\n\n', 'a\n  　 \n', 'a\n b c \r\n', '   ', 'a b', 'a\nb ', 'a\rb', 'a\r\r', '한\n😀', 'x\u0085', 'x\n\u0085']) lastLineCase(text);
for (const count of [199, 200, 201, 202]) {
  for (const unit of ['a', '😀', '한 ']) lastLineCase('first\n' + unit.repeat(count) + '\n');
}
for (const header of ['', 'scope=a', 'scope="a b"', 'error=insufficient_scope', 'Bearer error="insufficient_scope", scope="read write"',
  'Bearer realm="x", error=invalid_token', 'scope=', 'scope=,', 'scope=""', 'scope="" scope="b"', 'scope="abc', 'scope="abc scope=b', 'scope = "a"',
  'scope\t=\t"a"', 'SCOPE=a', 'Scope=a', 'ſcope=a', 'xscope=a', 'x,scope=a', 'x scope=a', 'x scope=a', 'x　scope=a', '﻿scope=a', 'x;scope=a',
  'scopes=a', 'scop=a', 'scope', 'scope"=a', 'scope=a,b', 'scope=a b', 'scope=a"b', 'scope=a b', 'scope="a"b', 'scope="a\nb"', 'scope="  a   b  "',
  'scope="한글"', 'scope=한글,error=x', 'error=x error=y', 'error="" error=y', 'a=b, error=x', 'scope=a scope=b', 'scope="x" error="y"', 'error=a=b',
  'scope=="a"', 'scope= a', 'scope=﻿a', 'scope="😀"', 'scope=😀', 'scope=a b']) {
  paramCase(header, 0);
  paramCase(header, 1);
}
for (const count of [60, 66, 100, 101, 199, 200, 201, 202, 300]) {
  for (const unit of ['a', '😀', '한']) {
    paramCase(`scope="${unit.repeat(count)}"`, 0);
    paramCase(`error=${unit.repeat(count)}`, 1);
    paramCase(`x=${'q'.repeat(count)}, scope="${unit.repeat(count)}  b", error=z`, 0);
  }
}
for (const [id, method] of [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2], [2, 0], [2, 1], [2, 2]]) {
  const s = stdio();
  const message = {};
  if (id === 1) message.id = 1; else if (id === 2) message.id = 'x';
  if (method === 1) message.method = 'ping'; else if (method === 2) message.method = 'other';
  s.onMessage(message);
  const kind = s.log[0] === 'result' ? 1 : s.log[0] === 'error' ? 2 : s.log[0] === 'resolve' ? 3 : 0;
  add('stdio_kind', ['stdio_kind', id, method], kind);
  const p = picker();
  for (const matches of id === 1 ? [true, false] : [false]) {
    const pm = { ...message };
    if (id === 1 && !matches) pm.id = 2;
    const hit = p.pick(pm, 1, { aborted: false });
    const answered = p.log.pop() === 'answer';
    const reply = method === 0 ? 0 : oracle.serverRequestReply({ id: 1, method: pm.method }).result ? 1 : 2;
    add('pick_kind', ['pick_kind', id, method, flag(matches)], answered ? reply : hit ? 3 : 0);
  }
}
for (const method of ['ping', 'other', 'Ping', '']) add('reply', ['reply', flag(method === 'ping')],
  oracle.serverRequestReply({ id: 1, method }).result ? 0 : oracle.serverRequestReply({ id: 1, method }).error.code);
for (const code of [0, 1, -1, -32600, -32601, -32602, -32603, -32700, 2147483647, -2147483648, 9007199254740991, -9007199254740991, 1e6]) {
  const got = oracle.rpcErrorOf({ code, message: 'm' });
  add('rpc_code', ['rpc_code', 1, code], got.code);
  add('rpc_code', ['rpc_code', 0, 0], oracle.rpcErrorOf({ code: 'x', message: 'm' }).code);
}
for (const isString of [true, false]) add('rpc_app', ['rpc_app', flag(isString)], flag(oracle.rpcErrorOf({ code: 1, message: isString ? 'm' : 5 }).i18n !== undefined));
for (const line of ['', ' ', '{', ' {"a":1}', '　﻿{', '{}', '[1]', 'x{', 'data: {', '\u0085{', '​{', '\n\r\t {', '  {', 'ab', ' ', '﻿']) lineOkCase(line);
for (const status of [0, 200, 399, 400, 401, 402, 403, 404, 500, 503, 599]) {
  for (const oauth of [false, true]) {
    for (const hasRes of [false, true]) {
      for (const [insufficient, hasScope] of [[false, false], [false, true], [true, false], [true, true]]) {
        const header = (insufficient ? 'Bearer error="insufficient_scope"' : 'Bearer error="invalid_token"') + (hasScope ? ', scope="read write"' : '');
        const res = hasRes ? { headers: { get: () => header } } : undefined;
        const e = statusOracle(oauth)(status, res);
        let kind = 6;
        if (e.message.startsWith('로그인이 풀렸어')) kind = 1;
        else if (e.message.startsWith('권한이 더 필요해')) kind = e.message.includes('(') ? 2 : 3;
        else if (e.message.startsWith('이 계정에는 권한이 없어')) kind = 4;
        else if (e.message.startsWith('로그인이 필요한 서버야')) kind = 5;
        else assert(e.message === `HTTP ${status}`, e.message);
        add('status', ['status', status, flag(oauth), flag(hasRes), flag(insufficient), flag(hasScope)], kind);
      }
    }
  }
}
for (const value of ['insufficient_scope', 'Insufficient_Scope', 'insufficient_scope ', ' insufficient_scope', 'insufficient_scop', 'insufficient_scopes', 'insufficient-scope', '', 'x',
  'insufficient_scope ', 'insufficient_scopé']) add('insufficient', ['insufficient', T(value)], flag(value === 'insufficient_scope'));
{
  const full = await toolsRun([{ tools: Array.from({ length: 600 }, (_, i) => ({ name: `t${i}` })) }]);
  for (const have of [0, 1, 2, 100, 498, 499, 500, 501, 600, 10000]) add('full', ['full', have], flag(have >= full.out.length));
}
for (let page = 0; page < 5; page++) {
  for (const have of [0, 1, 250, 499, 500]) {
    for (const hasCursor of [false, true]) {
      const pages = [];
      for (let i = 0; i < page; i++) pages.push({ tools: [], nextCursor: 'c' });
      pages.push({ tools: Array.from({ length: have }, (_, i) => ({ name: `t${i}` })), ...(hasCursor ? { nextCursor: 'c' } : {}) });
      pages.push({ tools: [], nextCursor: 'c' });
      const { calls } = await toolsRun(pages);
      add('more', ['more', page, have, flag(hasCursor)], flag(calls > page + 1));
    }
  }
}
for (const name of ['a', 'mcp__s__t', 'a b', 'a\u0000b', 'a\u001fb', 'a b', 'a~b', 'a\u007fb', 'a\u0080b', 'a\u009fb', 'a b', 'a¡b', 'a‧b', 'a b', 'a b', 'a‪b',
  '\u0000', '\u0001', '', '한글', '😀', 'é', 'a\u0085b', 'a​b', 'a﻿b', 'a�b', 'a\u{10000}b', 'a\u{1f600}b', ' ', '\u007f', '\u009f', '\u0080']) nameCase(name);
for (const unit of ['a', 'é', '한', '😀']) {
  for (const count of [98, 99, 100, 101, 102, 150, 199, 200, 201, 202, 300]) {
    nameCase(unit.repeat(count));
    nameCase('a' + unit.repeat(count));
    nameCase(unit.repeat(count) + '\u0000');
    nameCase(unit.repeat(count) + ' ');
  }
}
for (const [unit, count] of [['a', 198], ['a', 199], ['a', 200], ['a', 201], ['😀', 99], ['😀', 100], ['😀', 101]]) nameCase(unit.repeat(count) + '\u0085');
keepCase(''); keepCase('a'); keepCase('😀'); keepCase('한'.repeat(100));
for (const [unit, counts] of [['a', [65535, 65536, 65537]], ['é', [32767, 32768, 32769, 65535, 65536, 65537]], ['한', [21845, 21846, 65535, 65536, 65537]], ['😀', [32767, 32768, 32769]]]) {
  for (const count of counts) keepPartsCase([[unit, count]]);
}
for (const before of [65534, 65535, 65536]) {
  for (const unit of ['😀', '한', 'é', '\u{10041}']) {
    keepPartsCase([['a', before], [unit, 1], ['b', 2]]);
    keepPartsCase([['a', before], [unit, 3]]);
    keepPartsCase([['é', before >> 1], [unit, 2]]);
  }
}
for (const titleLen of [0, 1, 5]) {
  for (const readOnlyKind of [0, 1, 2, 3]) {
    for (const destructiveKind of [0, 1, 2, 3]) flagsCase(titleLen, readOnlyKind, destructiveKind);
  }
}
// SSE: fixed lines
const SSE_LINES = ['', 'data:', 'data: ', 'data:  x', 'data:x', 'data: x', 'data:x:y', 'DATA: x', 'data : x', 'dat', 'data', 'event: message', ': comment', 'id: 5', 'data: {"a":1}', 'data: 한글', 'data: 😀', 'data: x', 'data:\tx', ' data: x', 'retry: 5'];
const TERMS = ['\n', '\r\n', '\r'];
for (const open of [false, true]) {
  for (const last of [false, true]) {
    for (const text of ['', '\n', '\r', '\r\n', 'data: a', 'data: a\n', 'data: a\n\n', 'data: a\r', 'data: a\r\n\r\n', 'data: a\ndata: b\n\ndata: c\n\n', 'data: a\n\ndata: b',
      'data: a\rdata: b\r\r', 'data: a\r\ndata: b\r\n\r\n', 'a\n\n', 'event: x\ndata: a\n\n', ': x\n\n', '\n\ndata: a\n\n\n\n', 'data:\n\n', 'data:\ndata:\n\n', 'data: a\n\r\n', 'data: a\n\r', 'data: a\n\r\r\n', 'data: 한\n\ndata: 😀\n\n']) {
      for (const [dopen, data] of open ? [[true, ''], [true, 'p'], [true, 'p\nq'], [true, '한']] : [[false, '']]) await sseCase(dopen, data, last, text);
    }
  }
}
for (const chunks of [[''], ['data: a'], ['data: a\r', '\ndata: b\n\n'], ['data: a\r', '\n'], ['data: a\n', '\ndata: b\n', '\n'], ['da', 'ta: a\n', '\n'], ['data: a\r\n', '\r\n'], ['data: a\r', '\r\n', '\r'],
  ['data: a\n\n', 'data: b\n\n'], ['data: a', '\n\n'], ['data:', ' a\n', '\n'], ['data: a\n', 'data: b\n', '\n'], ['\r', '\n', '\r', '\n'], ['data: a\r', '\ndata: b\r', '\n\r', '\n'], ['한', '\n', '\n'], ['data: 한', '글\n\n']]) {
  await chunksCase(chunks);
}
for (const text of ['', 'a', '\n', 'a\n', 'a\nb', 'a\r', 'a\rb', 'a\r\nb', 'a\r\n', 'a\n\r', '한\n한', '😀\r😀', '\r\r\r', 'x\ny\rz\r\nw']) restCase(text);
await tooBigCase([['a', 8388607]]);
await tooBigCase([['a', 8388608]]);
await tooBigCase([['a', 8388609]]);
await tooBigCase([['😀', 4194304]]);
await tooBigCase([['😀', 4194305]]);
await tooBigCase([['한', 8388608]]);
await tooBigCase([['한', 8388609]]);
await tooBigCase([['한', 2796202]]);
await tooBigCase([['é', 4194304], ['a', 1]]);
await tooBigCase([['é', 4194304], ['a', 1], ['b', 8388608 - 4194305]]);
await tooBigCase([['é', 4194304], ['a', 2]]);
await tooBigCase([['😀', 2097152], ['한', 2097152], ['a', 0]]);
await tooBigCase([['😀', 2097152], ['한', 4194304]]);
await tooBigCase([['😀', 2097152], ['한', 4194305]]);
await tooBigCase([['a', 100]]);
await tooBigCase([['😀', 8388608]]);
await tooBigCase([['한', 8388610]]);

for (let i = 0; i < Number(random); i++) {
  const max = pick([0, 1, 2, 3, 7, 50, 200, 300]);
  const t = text(40);
  oneLineCase(t, max);
  lastLineCase(text(30));
  const pieces = Array.from({ length: next(8) }, () => pick(['Bearer', 'realm="x"', 'scope="a b"', 'scope=a', 'scope="', 'scope=', 'error=insufficient_scope', 'error="e r"', 'error = x', 'SCOPE=Z', 'Error=Q',
    'resource_metadata="https://x/y"', 'x=y', text(6)]));
  const header = pieces.map(p => p + pick([' ', ',', ', ', '\t', ' ', '', '　', ' , '])).join('');
  paramCase(header, next(2));
  paramCase(text(25), next(2));
  nameCase(Array.from({ length: next(12) }, () => pick(['a', 'b', '_', '한', '😀', '\u007f', '\u0080', '\u009f', ' ', ' ', '\u0001', '‧'])).join('') + (next(8) === 0 ? 'a'.repeat(next(250)) : ''));
  flagsCase(next(3), next(4), next(4));
  keepPartsCase([['a', 65000 + next(1000)], [pick(['😀', '한', 'é', 'z']), next(4)], ['b', next(3)]]);
  // a whole stream: random lines and terminators, cut into random chunks at character boundaries
  const lines = [];
  for (let k = next(12); k > 0; k--) lines.push(next(3) ? pick(SSE_LINES) : text(8).replace(/[\r\n]/g, ''));
  const stream = lines.map(line => line + pick(TERMS)).join('') + (next(3) === 0 ? pick(SSE_LINES) : '');
  const chars = Array.from(stream);
  const cuts = [...new Set(Array.from({ length: next(5) }, () => next(chars.length + 1)))].sort((a, b) => a - b);
  const chunks = [];
  let from = 0;
  for (const cut of [...cuts, chars.length]) { chunks.push(chars.slice(from, cut).join('')); from = cut; }
  await chunksCase(chunks);
  await sseCase(false, '', next(2) === 0, stream);
  await sseCase(true, pick(['', 'p', 'p\nq', '한']), next(2) === 0, stream);
  restCase(stream);
}

process.stderr.write('known differences: ' + JSON.stringify(kd) + '\n');
console.log(JSON.stringify(cases));
