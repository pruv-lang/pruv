// 실행: node judge.mjs <lair-copy> <wire-out> <seed> <random-count>
// 고정한 Lair 원본과 발췌 범위의 SHA-256을 확인한다.
// 경계 사례 뒤에 시드 기반 사례를 기록하고 표준 오류에 결과 빈도를 출력한다.
import assert from 'node:assert/strict';
import { createHash, randomBytes, timingSafeEqual } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { stripTypeScriptTypes } from 'node:module';
import { createConnection } from 'node:net';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

const [source, output, seed, count] = process.argv.slice(2);
assert(source && output && /^-?\d+$/.test(seed) && /^\d+$/.test(count),
  'node judge.mjs <lair-copy> <wire-out> <seed> <random-count>');
assert(Number.isSafeInteger(Number(count)));
const file = join(source, 'src/backend/app-mcp-http.ts');
const text = readFileSync(file, 'utf8');
const sha256 = value => createHash('sha256').update(value).digest('hex');
assert.equal(sha256(text), '5b72475a7d0b6326ad3cd64ddb651f367b9a39a9ed57341da079296480e78c4f', file);
const lines = text.split('\n');
const hashes = new Map([
  ['4-10', '33403b9355f17bdf029441c8b37302c0682f5db98c418f02077c3f7f049067be'],
  ['143-148', '5e14f9c57a02b941917bb8438460270a34f7bb8a7bd15d53356877601a34662e'],
  ['153-154', 'f4c68f8ccff98e7baefd6058537917985c9d65fdbf078fc55915c856791d8971'],
  ['150-150', 'c1c0a2cf773a7444636d0d233143dd604991bd1e257721fe892ea55f9f68cf20'],
  ['356-356', '449ee2d921a3a02bf7aae457f00568ae02d273883e5e3b23d4a76cc61a3fff6c'],
  ['330-330', '2a216ae76f5e76a05e28c663ea96bc5648261e8dd54ce421b3e72eefe6a2d5f5'],
  ['352-352', '12294b9d8f07303cd1092b08793b0776201c3873bd39f0c02de2b3493d3cf422'],
  ['357-358', '31f4e98265c93ec40ba8bd7d7e8a15a3dc8e98a873381d81b86da6f55ea53514'],
  ['327-327', '56a65fa36d9ef6a82013bb16a9aafb79fed6370578ba4d00eb94b0113771bc1f'],
  ['388-389', 'b263eed2a82f87aef7625ec3087b03ecf81a311305d755665667b5f2c99463a7'],
  ['88-88', 'baeaa0465d1bd5f75bc853ba9cb94d521a044cc706efab1d9ab747ab5156642f'],
  ['229-229', 'ff8d41f27d6e1c4aa99bac3eb16e41fbc2a41cea223cc52bfbf618dbacc769ac'],
  ['161-161', 'f48eb3436cbf01b3a9e89590d13aaa3ef7d8a6e2fc94e16bdb8a1ed0e8249bcb'],
  ['250-250', 'bf53042948735ae3e713e1d1a3478fd18ff09de0e24e938d418e550e3cef301d'],
  ['80-80', '157718e1b45f9519826ceb2a3316eb4e5c35b5c38b1fdf2aa6cac9f1b9f7c046'],
  ['240-240', '649f9cebf4f820dd861a54584a03264b583c272bf370e8de4b8d479d2b1d5ff1'],
  ['169-176', 'f7949753380037783553532d107ea17d98b087ba638187b34ffb201557d90892'],
  ['54-56', 'fadb49d434d309d0d8a745fc66f2439de5628e6f0348dd24de54049c4b620b0e'],
]);
function excerpt(start, end = start) {
  const range = start + '-' + end;
  const code = lines.slice(start - 1, end).join('\n');
  assert.equal(sha256(code), hashes.get(range), file + ':' + range);
  return code;
}
function unit(parameters, ...parts) {
  const wrapped = 'return function(' + parameters.split(' ').join(',') + ') {\n' + parts.join('\n') + '\n};';
  const code = stripTypeScriptTypes('function make() {\n' + wrapped + '\n}');
  return new Function(code + '\nreturn make();')();
}
const hex = value => value === undefined ? '-' : 'x' + Buffer.from(value).toString('hex');
const list = values => values.length ? values.map(hex).join(',') : '-';
const bit = value => Number(Boolean(value));
const idKind = id => id === undefined ? 0 : typeof id === 'string' ? 1 : typeof id === 'number' ? 2 : 3;
const idText = id => idKind(id) === 1 || idKind(id) === 2 ? hex(String(id)) : '-';
const rows = [];
const letters = 'DWRTHPEYKNZVUX';
const distribution = Object.fromEntries(Array.from(letters, letter => [letter, new Map()]));
function row(letter, ...fields) {
  assert(fields.every(field => /^\S+$/.test(String(field))));
  rows.push([letter, ...fields].join(' '));
  const outcome = String(fields.at(-1));
  const tally = distribution[letter];
  tally.set(outcome, (tally.get(outcome) ?? 0) + 1);
}

excerpt(4, 10);
const executable = stripTypeScriptTypes(text).split('\n').filter((_, i) => i < 3 || i > 9)
  .join('\n').replace(/^export /gm, '');
const servers = new Set();
function trackedServer(handler) {
  const server = createServer((req, res) => {
    handler(req, res);
    arrivals.get(req.headers['x-judge-arrival'])?.();
  });
  servers.add(server);
  server.once('close', () => servers.delete(server));
  return server;
}
const limits = { webhookBodyMax: 262144, eventKeyMax: 200 };
let ingestFake;
const { startAppMcpHttp, webhookPort } = new Function(
  'createServer', 'randomBytes', 'timingSafeEqual', 'wire', 'WireError', 'taskIngest', 'TASK_EVENT_LIMITS',
  executable + '\nreturn {startAppMcpHttp, webhookPort};',
)(trackedServer, randomBytes, timingSafeEqual, () => 'x', class WireError extends Error {},
  () => ingestFake, limits);

const route = unit('req relays send res', excerpt(143, 148), 'return relay ? 1 : 0;');
const acceptsType = unit('req send res', excerpt(153, 154), 'return 1;');
const mainHost = unit('req host send res', excerpt(150), 'return 1;');
const hookHost = unit('req port reply res', excerpt(356), 'return 1;');
const hookMatch = unit('req', excerpt(330), excerpt(352), 'return match;');
const acceptsEvent = unit('req TASK_EVENT_LIMITS reply res', excerpt(357, 358), 'return 1;');
const keepsType = unit('req', excerpt(327), excerpt(388, 389), 'return contentType !== undefined;');
const key = unit('path id', excerpt(88), excerpt(229), 'return key;');
const afterRead = unit('raw stopped send res', excerpt(161), 'return "go";');
const writeGate = unit('controller gen generation send res rpcResult id result', excerpt(250));
const sendGate = unit('res', excerpt(80), 'return 1;');
const cancelGate = unit('res', excerpt(240));
const cancelNotice = unit('body method gen generation calls path send res',
  excerpt(54, 56), excerpt(88), excerpt(169, 176));

function routeCase(url, slugs) {
  let status;
  const result = route({ url }, new Map(slugs.map(slug => [slug, { slug }])),
    (_res, code) => { status = code; });
  row('R', hex(url), list(slugs), status ?? (result ? '1:' + hex(url.split('?')[0].slice(5)) : 0));
}
function typeCase(value) {
  row('T', hex(value), bit(acceptsType({ headers: { 'content-type': value } }, () => {})));
}
function hostCase(door, host, port) {
  const req = { headers: { host } };
  const accepted = door === 'm' ? mainHost(req, '127.0.0.1:' + port, () => {}) : hookHost(req, port, () => {});
  row('H', door, hex(host), port, bit(accepted));
}
function pathCase(url) {
  const match = hookMatch({ url });
  row('P', hex(url), match ? hex(match[1]) + '/' + hex(match[2]) : '-');
}
function eventCase(kind, value, max) {
  const header = kind === 2 ? ['x', 'y'] : value;
  row('E', kind, hex(value), max, bit(acceptsEvent({ headers: { 'x-lair-event-id': header } },
    { eventKeyMax: max }, () => {})));
}
function keptCase(value) {
  row('Y', hex(value), bit(keepsType({ headers: { 'content-type': value } })));
}
function keyCase(path, id) {
  row('K', hex(path), idKind(id), idText(id), hex(key(path, id)));
}
function readCase(rawnull, stopped) {
  let status;
  const outcome = afterRead(rawnull ? null : '', stopped, (_res, code) => { status = code; });
  row('Z', rawnull, stopped, status ?? outcome ?? 'drop');
}
function writeCase(aborted, same) {
  let writes = 0;
  writeGate({ signal: { aborted } }, 0, same ? 0 : 1, () => { writes++; }, null, () => {});
  row('V', aborted, same, writes);
}
function writableCase(headersSent, destroyed) {
  let status;
  let ends = 0;
  const res = { headersSent, destroyed, writeHead: code => { status = code; }, end: () => { ends++; } };
  cancelGate(res);
  const writes = bit(sendGate(res));
  assert.equal(ends, writes);
  assert.equal(status, writes ? 204 : undefined);
  row('U', headersSent, destroyed, writes);
}
function noticeCase(method, same, target, keytext, path) {
  let cancelled = false;
  let status;
  const calls = new Map([[keytext, { cancel() { cancelled = true; } }]]);
  cancelNotice({ params: { requestId: target } }, method, 0, same ? 0 : 1, calls, path,
    (_res, code) => { status = code; });
  assert.equal(status, 202);
  row('X', hex(method), same, idKind(target), idText(target), hex(keytext), hex(path), cancelled ? 'cancel' : 'keep');
}

const makeTools = (names, hang) => names.map(name => ({
  name, description: '', inputSchema: {},
  call: name === 'hang' && hang ? hang : async () => ({ text: 'x' }),
}));
const makeRelays = slugs => slugs.map(slug => ({
  slug,
  call: async () => ({ content: [{ type: 'text', text: 'r' }] }),
  listTools: async () => [{ name: 't' }],
}));
async function attachCase(openNames, openSlugs, nextNames, nextSlugs) {
  const server = await startAppMcpHttp(makeTools(openNames), { serverName: 'appsrv', relays: makeRelays(openSlugs) });
  let outcome = 'ok';
  try {
    server.attach(makeTools(nextNames), makeRelays(nextSlugs));
  } catch (error) {
    if (error.message.includes('앱 도구 이름 집합')) outcome = 'names';
    else if (error.message.includes('중계 slug 집합')) outcome = 'slugs';
    else throw error;
  } finally {
    server.stop();
  }
  row('N', list(openNames), list(openSlugs), list(nextNames), list(nextSlugs), outcome);
}

const arrivals = new Map();
let serial = 0;
function request(port, { url, verb = 'POST', headers, body, chunked = false, partial, allowNone = false }) {
  const socket = createConnection({ host: '127.0.0.1', port });
  let received = Buffer.alloc(0);
  let settled = false;
  let resolveArrived;
  const arrived = new Promise(resolve => { resolveArrived = resolve; });
  const marker = partial === undefined ? undefined : String(++serial);
  if (marker !== undefined) arrivals.set(marker, resolveArrived);

  function writeBody(data, last) {
    if (!chunked) {
      socket.write(data);
      return;
    }
    for (let offset = 0; offset < data.length; offset += 65536) {
      const chunk = data.subarray(offset, offset + 65536);
      socket.write(chunk.length.toString(16) + '\r\n');
      socket.write(chunk);
      socket.write('\r\n');
    }
    if (last) socket.write('0\r\n\r\n');
  }

  const done = new Promise((resolve, reject) => {
    function finish(error, response) {
      if (settled) return;
      settled = true;
      if (marker !== undefined) arrivals.delete(marker);
      socket.destroy();
      if (error) reject(error);
      else resolve(response);
    }
    function readResponse(closed) {
      const headEnd = received.indexOf('\r\n\r\n');
      if (headEnd < 0) {
        if (closed) finish(allowNone && !received.length ? null : new Error('HTTP 응답 헤더 누락'), null);
        return;
      }
      const head = received.subarray(0, headEnd).toString('latin1');
      const status = Number(/^HTTP\/1\.[01] (\d{3})/.exec(head)?.[1]);
      const length = status === 204 ? 0 : Number(/^Content-Length: (\d+)\r?$/im.exec(head)?.[1]);
      const payload = received.subarray(headEnd + 4);
      if (Number.isFinite(length) && payload.length >= length) {
        finish(null, { status, body: payload.subarray(0, length).toString('utf8') });
      } else if (closed) {
        if (Number.isFinite(length)) finish(new Error('HTTP 응답 본문 누락'));
        else finish(null, { status, body: payload.toString('utf8') });
      }
    }
    socket.on('data', data => {
      received = Buffer.concat([received, data]);
      readResponse(false);
    });
    socket.on('end', () => readResponse(true));
    socket.on('close', () => readResponse(true));
    socket.on('error', error => finish(allowNone && ['ECONNREFUSED', 'ECONNRESET'].includes(error.code)
      ? null : error, null));
    socket.setTimeout(2000, () => finish(allowNone ? null : new Error('HTTP 응답 시간 초과: ' + url), null));
    socket.once('connect', () => {
      const lines = [verb + ' ' + url + ' HTTP/1.1', 'Connection: close'];
      for (const [name, value] of Object.entries(headers)) {
        if (value !== undefined) lines.push(name + ': ' + value);
      }
      if (marker !== undefined) lines.push('X-Judge-Arrival: ' + marker);
      socket.write(lines.join('\r\n') + '\r\n\r\n', 'latin1');
      writeBody(body.subarray(0, partial), partial === undefined);
    });
  });
  // 부하 연결은 측정 요청을 처리한 뒤 함께 회수한다.
  done.catch(() => {});
  return {
    done,
    ready: () => Promise.race([arrived, done.then(() => {})]),
    finishBody() {
      if (!settled && partial !== undefined) writeBody(body.subarray(partial), true);
    },
    close: () => socket.destroy(),
  };
}

const actualHost = (host, port) => host.replace('5555', String(port));
const framing = (chunked, length) => chunked ? { 'Transfer-Encoding': 'chunked' } : { 'Content-Length': length };
const rpc = (method = 'ping', id = 1, params) => ({ jsonrpc: '2.0', method, id, params });
const isObject = value => value !== null && typeof value === 'object' && !Array.isArray(value);
function bodyFacts(body, main) {
  let value;
  try { value = JSON.parse(body); } catch { return [0, 0, 0, '-', 0, '-', 0, 0, 0, 0]; }
  const obj = isObject(value) ? value : {};
  const params = isObject(obj.params) ? obj.params : {};
  const method = typeof obj.method === 'string' && obj.method ? obj.method : undefined;
  const name = typeof params.name === 'string' ? params.name : undefined;
  return [1, bit(isObject(value)), bit(obj.jsonrpc === '2.0'), hex(method), idKind(obj.id), idText(obj.id),
    bit(typeof params.protocolVersion === 'string'), bit(name !== undefined),
    bit(main && ['echo', 'hang'].includes(name)),
    params.arguments === undefined ? 0 : isObject(params.arguments) ? 1 : 2];
}

function doorOutcome(response, value, cached) {
  if (!response) return 'none';
  const status = 'S' + response.status;
  if (!response.body) return status;
  const reply = JSON.parse(response.body);
  if (reply.error) return status + ':e' + reply.error.code;
  const result = reply.result;
  switch (value.method) {
    case 'initialize': {
      const name = result.serverInfo.name;
      const bits = bit(result.protocolVersion === value.params?.protocolVersion) +
        2 * bit(name.startsWith('lair_')) + 4 * bit(Object.hasOwn(result, 'instructions'));
      return status + ':init' + bits + ':' + hex(name);
    }
    case 'ping':
      assert.deepEqual(result, {});
      return status + ':ping';
    case 'tools/list':
      if (result.tools[0]?.name === 't') return status + (cached ? ':lcache' : ':lrelay');
      assert.deepEqual(result.tools.map(tool => tool.name), ['echo', 'hang']);
      return status + ':lmain';
    case 'tools/call':
      if (!result.isError) return status + ':ok';
      assert.equal(result.content[0].text, 'Too many app tools called at once.');
      return status + ':toomany';
    default:
      throw new Error('예상하지 않은 JSON-RPC 응답: ' + response.body);
  }
}

const mainLimit = 1048576;
const goodHost = '127.0.0.1:5555';
const appGroups = new Map();
async function openApp(slugs, hasins) {
  const releases = [];
  let signalStarted;
  const tools = makeTools(['echo', 'hang'], () => new Promise(resolve => {
    releases.push(() => resolve({ text: 'x' }));
    signalStarted();
  }));
  const relays = makeRelays(slugs);
  const app = await startAppMcpHttp(tools, { serverName: 'appsrv', relays, instructions: hasins ? 'use me' : undefined });
  return {
    app, port: Number(new URL(app.url).port), attach: () => app.attach(tools, relays), releases,
    nextHang: () => new Promise(resolve => { signalStarted = resolve; }),
  };
}

async function doorCase({
  url = '/mcp', slugs = [], stopped = 0, verb = 'POST', host = goodHost, origin = 0,
  auth = 'correct', ctype = 'application/json', recv = 0, value = rpc(), raw, att = 1, genmove = 0,
  calln = 0, keyrun = 0, cache = 0, hasins = 0, size, chunked = 0,
} = {}) {
  const path = url.split('?')[0];
  const main = path === '/mcp';
  const fresh = stopped || (!main && value?.method === 'tools/list');
  const groupKey = JSON.stringify([slugs, hasins]);
  if (!fresh && !appGroups.has(groupKey)) appGroups.set(groupKey, await openApp(slugs, hasins));
  const group = fresh ? await openApp(slugs, hasins) : appGroups.get(groupKey);
  const { app, port, attach, releases, nextHang } = group;
  const authorization = {
    correct: app.authorization, wrong: app.authorization.slice(0, -1) + (app.authorization.endsWith('a') ? 'b' : 'a'),
    shorter: app.authorization.slice(0, -1), longer: app.authorization + 'a', missing: undefined,
  }[auth];
  const goodHeaders = { Host: actualHost(goodHost, port), Authorization: app.authorization, 'Content-Type': 'application/json' };
  const setup = [];
  const receivers = [];
  let running = 0;
  let sameRunning = 0;
  let receiving = 0;
  let measured;
  try {
    if (cache) {
      const data = Buffer.from(JSON.stringify(rpc('tools/list')));
      const response = await request(port, { url, headers: { ...goodHeaders, ...framing(false, data.length) }, body: data }).done;
      assert.equal(doorOutcome(response, rpc('tools/list'), false), 'S200:lrelay');
    }
    if (!att) app.detach();
    if (stopped) app.stop();

    // 같은 키를 먼저 등록하면 나머지 호출이 상한에 도달해도 중복 검사 순서를 볼 수 있다.
    for (let i = -keyrun; i < calln; i++) {
      const data = Buffer.from(JSON.stringify(rpc('tools/call', i < 0 ? value.id : 'h' + (i + 1), { name: 'hang' })));
      const started = nextHang();
      const hanging = request(port, { url, headers: { ...goodHeaders, ...framing(false, data.length) }, body: data });
      setup.push(hanging);
      const response = await Promise.race([started, hanging.done]);
      if (!response) {
        if (i < 0) sameRunning = 1;
        else running++;
      } else {
        assert.equal(doorOutcome(response, rpc('tools/call'), false), 'S200:toomany');
      }
    }
    for (let i = 0; i < recv; i++) {
      const reader = request(port, { url, headers: { ...goodHeaders, ...framing(false, 5) },
        body: Buffer.from('false'), partial: 0 });
      receivers.push(reader);
      await reader.ready();
    }
    receiving = Math.min(recv, 4);

    const encoded = Buffer.from(raw ?? JSON.stringify(value));
    const length = size ?? encoded.length;
    assert(length >= encoded.length);
    const data = Buffer.alloc(length, 32);
    encoded.copy(data);
    const sent = !chunked && length > mainLimit ? data.subarray(0, 16) : data;
    measured = request(port, {
      url, verb, body: sent, chunked, allowNone: Boolean(stopped),
      partial: genmove ? Math.floor(length / 2) : undefined,
      headers: {
        Host: actualHost(host, port), Origin: origin ? 'https://example.invalid' : undefined,
        Authorization: authorization, 'Content-Type': ctype ?? undefined, ...framing(chunked, length),
      },
    });
    if (genmove) {
      await measured.ready();
      await delay(30);
      if (genmove === 1) attach();
      else app.detach();
      measured.finishBody();
    }
    const response = await measured.done;
    const expected = doorOutcome(response, value, cache && (!att || genmove));
    if (stopped) assert.equal(expected, 'none');
    row('D', hex(url), stopped, bit(verb === 'POST'), hex(host), origin,
      bit(authorization?.length === app.authorization.length), bit(authorization === app.authorization),
      hex(ctype ?? undefined), bit(!chunked), chunked ? 0 : length, receiving, ...bodyFacts(data, main),
      att, genmove, running, sameRunning, cache, hasins, list(slugs), length, chunked, expected);
  } finally {
    measured?.close();
    for (const reader of receivers) reader.finishBody();
    for (const release of releases.splice(0)) release();
    try {
      await Promise.all([...receivers, ...setup].map(connection => connection.done));
    } finally {
      for (const connection of [...receivers, ...setup]) connection.close();
      if (fresh) app.stop();
      else attach();
    }
  }
}

async function webhookCase(port, {
  url = '/hooks/job/secret', verb = 'POST', host = goodHost, event, recv = 0,
  hasingest = 1, notfound = 0, size = 5, chunked = 0, absent = false, type = 'text/plain',
} = {}) {
  const holders = [];
  ingestFake = hasingest ? { webhook: () => notfound ? 'not-found' : 'ok' } : undefined;
  let decode = 0;
  const match = hookMatch({ url });
  if (match) {
    try {
      decodeURIComponent(match[1]);
      decodeURIComponent(match[2]);
      decode = 1;
    } catch (error) {
      if (!(error instanceof URIError)) throw error;
    }
  }
  try {
    for (let i = 0; i < recv; i++) {
      const holder = request(port, { url: '/hooks/job/secret', headers: { Host: actualHost(goodHost, port), ...framing(false, 5) },
        body: Buffer.from('hello'), partial: 0 });
      holders.push(holder);
      await holder.ready();
    }
    const sent = !chunked && size > limits.webhookBodyMax ? 16 : size;
    const response = await request(port, { url, verb, chunked, body: Buffer.alloc(sent, 97), headers: {
      Host: actualHost(host, port), 'x-lair-event-id': event, 'Content-Type': type,
      ...(!absent ? framing(chunked, size) : {}),
    } }).done;
    assert.equal(response.body, '');
    row('W', hex(url), bit(verb === 'POST'), hex(host), bit(event !== undefined), hex(event),
      bit(!chunked && !absent), chunked || absent ? 0 : size, Math.min(recv, 8), decode,
      hasingest, notfound, size, chunked, 'S' + response.status);
  } finally {
    for (const holder of holders) holder.finishBody();
    try {
      await Promise.all(holders.map(holder => holder.done));
    } finally {
      for (const holder of holders) holder.close();
      ingestFake = undefined;
    }
  }
}

const types = [undefined, 'application/json', 'Application/JSON ; charset=utf-8', 'application/json;',
  'application/jsonx', 'text/plain', '', '\t application/json \t', '\u00a0application/json\u00a0',
  '\vapplication/json\f', ';application/json', 'application/;json', 'application/json;;x'];
const hosts = [goodHost, 'localhost:5555', '127.0.0.1:55550', '127.0.0.1:05555',
  '127.0.0.1:555', '127.0.0.1:', '127.0.0.1', 'LOCALHOST:5555', 'x'];
const hookUrls = ['/hooks/job/secret', '/hooks/a%20b/%2F?x=/x', '/hooks/%ED%95%9C/%F0%9F%98%80',
  '/hooks/%ZZ/secret', '/hooks/job/%FF', '/hooks/job', '/hooks//secret',
  '/hooks/job/secret/', '/HOOKS/job/secret', '/mcp'];
const events = [undefined, '', ' ', '\t', '\u00a0', '  key\t', 'a'.repeat(199), 'a'.repeat(200), 'a'.repeat(201)];
const routes = ['/mcp', '/mcp?x', '/mcp/', '/mcp/slug', '/mcp/slug?a=b/c', '/mcp//x',
  '/MCP', '/mcpx', '/mcp/a/b', '', '?', '/mcp/한😀', '/mcp/\0'];
const methods = ['initialize', 'ping', 'tools/list', 'tools/call', 'notifications/cancelled', 'foo', ''];
const notices = ['notifications/cancelled', 'notifications/initialized', 'x'];

async function boundaries(port) {
  for (const url of ['/mcp', '/mcp?x', '/mcp/a', '/mcp/a?x=/b', '/mcp/b', '/mcp/']) await doorCase({ url, slugs: ['a'] });
  for (const entry of ['GET', 'PUT']) await doorCase({ verb: entry });
  for (const host of hosts) await doorCase({ host });
  await doorCase({ origin: 1 });
  for (const auth of ['correct', 'wrong', 'shorter', 'longer', 'missing']) await doorCase({ auth });
  for (const ctype of types.filter(value => !value?.includes('\v'))) await doorCase({ ctype: ctype ?? null });
  for (const recv of [1, 3, 4, 5]) await doorCase({ recv });
  for (const value of [null, [], true, 7, 'x', {}, { ...rpc(), jsonrpc: '1.0' }, { ...rpc(), method: 3 },
    ...methods.map(method => rpc(method)), { ...rpc(), id: undefined }, rpc('notifications/cancelled', null),
    rpc('ping', false), rpc('ping', {}), rpc('ping', []), rpc('ping', ''), rpc('ping', -7)]) {
    await doorCase({ value });
  }
  await doorCase({ raw: '{x' });
  for (const hasins of [0, 1]) {
    for (const url of ['/mcp', '/mcp/a']) {
      for (const protocolVersion of [undefined, '', 123, '2026-12-06']) {
        await doorCase({ url, slugs: ['a'], hasins, value: rpc('initialize', 'init', { protocolVersion }) });
      }
    }
  }
  for (const params of [null, [], 'x', { name: '' }, { name: 7 }, { name: 'unknown' },
    ...[undefined, {}, null, [], 'x', 7].map(args => ({ name: 'echo', arguments: args }))]) {
    await doorCase({ value: rpc('tools/call', 1, params) });
    await doorCase({ url: '/mcp/a', slugs: ['a'], value: rpc('tools/call', 'relay', params) });
  }
  for (const att of [0, 1]) {
    for (const genmove of [0, 1, 2]) {
      await doorCase({ att, genmove, value: rpc('tools/call', 1, { name: 'echo' }) });
      for (const cache of [0, 1]) {
        await doorCase({ url: '/mcp/a', slugs: ['a'], att, genmove, cache, value: rpc('tools/list') });
      }
    }
  }
  await doorCase({ att: 0, value: rpc('tools/list') });
  for (const calln of [0, 1, 7, 8, 9]) {
    for (const keyrun of [0, 1]) {
      await doorCase({ calln, keyrun, value: rpc('tools/call', keyrun ? 'same' : 1, { name: 'echo' }) });
    }
  }
  await doorCase({ calln: 1, keyrun: 1, value: rpc('tools/call', 42, { name: 'echo' }) });
  await doorCase({ calln: 8, genmove: 2, value: rpc('tools/call', 'move', { name: 'echo' }) });
  for (const stopped of [1, 1]) await doorCase({ stopped });
  for (const size of [262144, mainLimit, mainLimit + 1, mainLimit + 5000]) {
    for (const chunked of [0, 1]) await doorCase({ size, chunked });
  }

  for (const url of hookUrls) await webhookCase(port, { url });
  for (const verb of ['GET', 'PUT']) await webhookCase(port, { verb });
  for (const host of hosts) await webhookCase(port, { host });
  for (const event of events) await webhookCase(port, { event });
  for (const recv of [1, 7, 8, 9]) await webhookCase(port, { recv });
  await webhookCase(port, { hasingest: 0 });
  await webhookCase(port, { notfound: 1 });
  await webhookCase(port, { size: 0, absent: true });
  for (const size of [262144, 262145, 267144]) {
    for (const chunked of [0, 1]) await webhookCase(port, { size, chunked });
  }
}

async function unitBoundaries() {
  for (const url of routes) {
    for (const slugs of [[], ['slug', '', 'a/b', '한😀']]) routeCase(url, slugs);
  }
  for (const value of [...types, 'application/json;' + 'a'.repeat(65537), 'a'.repeat(65537)]) typeCase(value);
  for (const door of ['m', 'k']) {
    for (const host of [...hosts, undefined]) hostCase(door, host, 5555);
    for (const port of [1, 65535]) hostCase(door, '127.0.0.1:' + port, port);
  }
  for (const url of [...hookUrls, '', '?', '/hooks/한/😀']) pathCase(url);
  for (const max of [1, 5, 200]) {
    eventCase(0, undefined, max);
    eventCase(2, undefined, max);
    for (const value of [...events.slice(1), '한', '😀', 'a'.repeat(max - 1) + '😀', 'a'.repeat(max)]) {
      eventCase(1, value, max);
    }
  }
  for (const value of [undefined, '', ...[199, 200, 201].flatMap(n =>
    ['a'.repeat(n), '😀' + '한'.repeat(n - 2)])]) keptCase(value);
  for (const path of ['/mcp', '/mcp/a', '/mcp/한|:']) {
    for (const id of ['', '42', '한😀|number:7', 42, -7, 1.5, 1e21]) keyCase(path, id);
  }
  for (const sets of [
    [['echo', 'hang'], ['a', 'b'], ['hang', 'echo'], ['b', 'a']],
    [['a', 'b'], ['r'], ['a'], ['r']], [['a'], ['r'], ['a', 'b'], ['r']],
    [['a', 'b'], ['r'], ['a', 'a'], ['r']], [['a'], ['r'], ['b'], ['x']],
    [['a', 'a'], ['r', 'r'], ['a'], ['r']], [[], [], [], []],
    [[], ['r'], [], ['s']], [[], [], [], ['r']], [[], ['r'], [], []],
  ]) await attachCase(...sets);
  for (const a of [0, 1]) for (const b of [0, 1]) {
    readCase(a, b);
    writeCase(a, b);
    writableCase(a, b);
  }
  for (const method of notices) for (const same of [0, 1]) for (const target of [undefined, '', '42', 42, null]) {
    for (const keytext of ['/mcp|string:42', '/mcp|number:42', '/mcp|string:', '/mcp/a|string:42']) {
      noticeCase(method, same, target, keytext, '/mcp');
    }
  }
}

let state = Number(BigInt(seed) & 0xffffffffn);
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = values => values[random(values.length)];
const coin = () => random(2);
const latin = () => String.fromCharCode(...Array.from({ length: random(25) }, () => random(256)));
const utf8 = () => Buffer.from(Array.from({ length: random(20) }, () => random(256))).toString('utf8');
const ids = ['', '7', 'é', 7, -5, 1e21];
const names = [[], ['echo'], ['hang'], ['echo', 'hang'], ['hang', 'echo'], ['echo', 'echo']];
const slugSets = [[], ['a'], ['b'], ['a', 'b'], ['b', 'a'], ['a', 'a']];

async function randomCase(letter, port) {
  switch (letter) {
    case 'D': {
      const method = pick(methods);
      const value = { ...rpc(method, pick([...ids, null, false]), {
        name: pick(['echo', 'unknown', '', undefined, 7]),
        arguments: pick([undefined, {}, [], null]),
        protocolVersion: pick(['custom', undefined, 4]),
      }) };
      if (random(7) === 0) delete value.id;
      if (random(9) === 0) value.jsonrpc = '1.0';
      const url = pick(['/mcp', '/mcp?random=1', '/mcp/a', '/mcp/b', '/mcp/']);
      const options = { value, url, slugs: ['a'], hasins: coin(), att: random(4) ? 1 : 0, chunked: coin() };
      switch (random(10)) {
        case 0: options.host = pick(hosts); break;
        case 1: options.verb = pick(['GET', 'PUT']); break;
        case 2: options.auth = pick(['wrong', 'shorter', 'longer', 'missing']); break;
        case 3: options.ctype = pick([null, '', 'application/jsonx', 'Application/JSON ; charset=utf-8']); break;
        case 4: options.origin = 1; break;
        case 5: options.raw = '{x'; break;
        case 6: options.genmove = pick([1, 2]); break;
        case 7: options.recv = random(6); break;
      }
      await doorCase(options);
      break;
    }
    case 'W':
      await webhookCase(port, { url: random(3) ? '/hooks/job/secret' : pick(hookUrls),
        host: random(4) ? goodHost : pick(hosts), event: pick(events), chunked: coin(),
        hasingest: coin(), notfound: coin(), size: random(300) });
      break;
    case 'R': {
      const slug = utf8();
      routeCase(pick([...routes, slug, '/mcp/' + slug]), ['slug', 'a/b', slug]);
      break;
    }
    case 'T': typeCase(pick([...types, latin(), 'application/json;' + latin()])); break;
    case 'H': {
      const port = random(65535) + 1;
      const host = pick([...hosts, undefined]);
      hostCase(pick(['m', 'k']), host?.replace('5555', String(port)), port);
      break;
    }
    case 'P': pathCase(pick([...hookUrls, utf8(), '/hooks/' + utf8() + '/' + utf8()])); break;
    case 'E': {
      const kind = random(3);
      eventCase(kind, kind === 1 ? pick([...events.slice(1), latin(), '😀한']) : undefined, pick([1, 5, 200]));
      break;
    }
    case 'Y': keptCase(pick([undefined, latin(), '😀'.repeat(random(120)), 'x'.repeat(180 + random(40))])); break;
    case 'K': keyCase(pick(['/mcp', '/mcp/a', utf8()]), pick([...ids, utf8(), random(100000) - 50000])); break;
    case 'N': {
      const openNames = pick(names);
      const openSlugs = pick(slugSets);
      await attachCase(openNames, openSlugs, coin() ? [...openNames].reverse() : pick(names),
        coin() ? [...openSlugs].reverse() : pick(slugSets));
      break;
    }
    case 'Z': readCase(coin(), coin()); break;
    case 'V': writeCase(coin(), coin()); break;
    case 'U': writableCase(coin(), coin()); break;
    case 'X': {
      const path = pick(['/mcp', '/mcp/a', utf8()]);
      const target = pick([...ids, undefined, null, utf8()]);
      const candidate = pick([...ids, target]);
      noticeCase(pick(notices), coin(), target, key(coin() ? path : '/mcp', candidate), path);
      break;
    }
  }
}

try {
  const port = await webhookPort();
  await boundaries(port);
  await unitBoundaries();
  const boundaryCount = rows.length;
  const order = [...letters];
  for (let i = order.length - 1; i > 0; i--) {
    const j = random(i + 1);
    [order[i], order[j]] = [order[j], order[i]];
  }
  for (let i = 0; i < Number(count); i++) await randomCase(order[i % order.length], port);
  assert.equal(rows.length, boundaryCount + Number(count));
  for (const letter of letters.slice(2)) assert(distribution[letter].size > 1, letter + ' 결과 다양성');
  const wire = rows.join('\n') + '\n';
  assert(Buffer.byteLength(wire) < 40_000_000);
  writeFileSync(output, wire);
  for (const letter of letters) {
    console.error(letter + ' ' + JSON.stringify(Object.fromEntries(distribution[letter])));
  }
  console.log(Array.from(letters, letter => letter + '=' +
    [...distribution[letter].values()].reduce((sum, n) => sum + n, 0)).join(' '));
} finally {
  for (const { app } of appGroups.values()) app.stop();
  await Promise.all([...servers].filter(server => server.listening).map(server => new Promise(resolve => {
    server.close(resolve);
    server.closeAllConnections();
  })));
}
