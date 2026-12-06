// 앱 도구를 MCP streamable HTTP 서버(127.0.0.1 한 문)로 여는 곳(docs/notes/agent-browser-grok-2026-10-03.md G1·G7).
// ACP 로 도구를 받는 엔진(Grok)이 시도마다 하나 열고 끝나면 닫는다. 엔진 이름은 모르고 옵션만 받는다.
// 인증 경계는 시도마다 만든 비밀이다. 비밀·요청 본문은 기록하지 않는다.
import { createServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http';
import type { Socket } from 'node:net';
import { randomBytes, timingSafeEqual } from 'node:crypto';
import type { AppTool, McpRelay } from './engine-contract';
import { wire, WireError } from '../shared/i18n/wire';
import { taskIngest } from './automation/ingest-port';
import { TASK_EVENT_LIMITS } from '../shared/task-actions';

const MAX_BODY = 1024 * 1024;
const HEADERS_TIMEOUT = 10_000;
const BODY_TIMEOUT = 30_000;
/** 본문을 받는 중인 연결 수 상한 */
const MAX_RECEIVING = 4;
/** 동시에 도는 도구 호출 상한 */
const MAX_CALLS = 8;
const DEFAULT_PROTOCOL = '2025-06-18';

type RecordValue = Record<string, unknown>;
type RpcId = string | number;

export interface AppMcpHttpOptions {
  serverName: string;
  /** initialize 답에 싣는 사용 안내 */
  instructions?: string;
  /** 있으면 그림을 싣지 않고 글 끝에 이 글을 붙인다(그림을 못 읽는 엔진용). */
  imageText?: string;
  /** MCP 서버 중계들. `/mcp/<slug>` 경로로 열린다(docs/notes/mcp-registry-2026-10-04.md R1). */
  relays?: McpRelay[];
}

export interface AppMcpHttp {
  url: string;
  /** Authorization 머리 값("Bearer <비밀>") */
  authorization: string;
  /** Bearer 뒤의 비밀 그대로 */
  token: string;
  /** 중계 하나의 주소(`/mcp/<slug>`) */
  relayUrl(slug: string): string;
  /** `lair_${slug}` 이름들 */
  relayNames: ReadonlySet<string>;
  /** `${serverName}__${도구 이름}` 정확한 이름들 */
  names: ReadonlySet<string>;
  /** 살려 둔 연결의 다음 요청: 도구 처리기·중계를 바꾼다. tools 이름 집합이나 relays slug 집합이 문을 열 때와 다르면 예외. 앞 세대 진행 호출은 취소하고 늦은 응답은 버린다. */
  attach(tools: AppTool[], relays?: McpRelay[]): void;
  /** 요청 끝: 진행 호출을 모두 취소하고, 다음 attach 까지 tools/call 과 중계의 tools/call 을 JSON-RPC 오류로 거절한다. initialize·tools/list 는 문을 열 때 정의로 답한다(중계 tools/list 는 마지막으로 성공한 목록을 기억해 답하고, 없으면 오류). */
  detach(): void;
  /** 새 요청을 막고 도는 호출을 취소하고 서버를 닫는다. 여러 번 불러도 된다. */
  stop(): void;
}

function object(value: unknown): RecordValue | undefined {
  return value !== null && typeof value === 'object' && !Array.isArray(value) ? value as RecordValue : undefined;
}

export async function startAppMcpHttp(tools: AppTool[], options: AppMcpHttpOptions): Promise<AppMcpHttp> {
  const secret = randomBytes(32).toString('base64url');
  const expected = Buffer.from(`Bearer ${secret}`);
  // 문 수명과 처리기 수명을 가른다: byName·liveRelays 는 attach 마다 바뀌고, tools·relays 는 문을 열 때 정의 그대로다.
  let byName = new Map(tools.map(tool => [tool.name, tool]));
  const relays = new Map((options.relays ?? []).map(relay => [relay.slug, relay]));
  let liveRelays = relays;
  const openToolNames = new Set(tools.map(tool => tool.name));
  const calls = new Map<string, { cancel(): void }>();
  /** 진행 중인 중계 tools/list(calls 표 밖). 세대가 바뀌면 같이 취소한다. */
  const listings = new Set<{ cancel(): void }>();
  /** 중계별로 마지막으로 성공한 tools/list 결과. detach 동안 이것으로 답한다. */
  const lastRelayList = new Map<string, Record<string, unknown>[]>();
  /** 처리기 세대. attach·detach 마다 오르고, 호출은 시작 때 잡은 세대가 그대로일 때만 응답을 쓴다. */
  let generation = 0;
  let attached = true;
  const sockets = new Set<Socket>();
  let receiving = 0;
  let stopped = false;
  let host = '';

  const send = (res: ServerResponse, status: number, body?: unknown) => {
    if (res.headersSent || res.destroyed) return;
    if (body === undefined) { res.writeHead(status, { 'Content-Length': '0' }); res.end(); return; }
    const payload = JSON.stringify(body);
    res.writeHead(status, { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(payload) });
    res.end(payload);
  };
  const rpcError = (id: RpcId | null, code: number, reason: string) => ({ jsonrpc: '2.0', id, error: { code, message: reason } });
  const rpcResult = (id: RpcId, result: unknown) => ({ jsonrpc: '2.0', id, result });
  const idKey = (id: RpcId) => `${typeof id}:${id}`;

  /** 본문을 상한 안에서 받는다. 넘으면 null(413 은 여기서 보낸다). */
  const readBody = (req: IncomingMessage, res: ServerResponse): Promise<string | null> => new Promise(resolve => {
    const chunks: Buffer[] = [];
    let size = 0;
    let done = false;
    const end = (value: string | null) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      req.off('data', onData);
      resolve(value);
    };
    const timer = setTimeout(() => { send(res, 408); req.destroy(); end(null); }, BODY_TIMEOUT);
    const onData = (chunk: Buffer) => {
      size += chunk.length;
      if (size > MAX_BODY) { send(res, 413); res.once('finish', () => req.destroy()); end(null); return; }
      chunks.push(chunk);
    };
    req.on('data', onData);
    req.once('end', () => end(Buffer.concat(chunks).toString('utf8')));
    req.once('error', () => end(null));
    req.once('close', () => end(null));
  });

  const toolResult = async (tool: AppTool, args: RecordValue, signal: AbortSignal): Promise<RecordValue> => {
    try {
      const out = await tool.call(args, signal);
      if (out.mcpResult) return out.mcpResult;
      const content: RecordValue[] = [];
      let body = out.text;
      if (out.images?.length && options.imageText) body = `${body}\n\n${options.imageText}`;
      content.push({ type: 'text', text: body });
      if (out.images?.length && !options.imageText) {
        for (const image of out.images) content.push({ type: 'image', data: image.data, mimeType: image.mimeType });
      }
      return { content, ...(out.isError ? { isError: true } : {}) };
    } catch (error) {
      return { content: [{ type: 'text', text: error instanceof Error ? error.message : String(error) }], isError: true };
    }
  };

  const relayResult = async (relay: McpRelay, name: string, args: RecordValue, signal: AbortSignal): Promise<RecordValue> => {
    try {
      return await relay.call(name, args, signal);
    } catch (error) {
      return { content: [{ type: 'text', text: error instanceof Error ? error.message : String(error) }], isError: true };
    }
  };

  const handle = async (req: IncomingMessage, res: ServerResponse): Promise<void> => {
    if (stopped) { send(res, 503); return; }
    // 세대는 본문을 읽기 전에 잡는다. 읽는 동안 detach→attach 가 있었으면 앞 세대 요청은 새 처리기를 쓰지 않는다.
    const gen = generation;
    const path = (req.url ?? '').split('?')[0]!;
    let relay: McpRelay | undefined;
    if (path !== '/mcp') {
      relay = path.startsWith('/mcp/') ? relays.get(path.slice('/mcp/'.length)) : undefined;
      if (!relay) { send(res, 404); return; }
    }
    if (req.method !== 'POST') { res.setHeader('Allow', 'POST'); send(res, 405); return; }
    if (req.headers.host !== host || req.headers.origin !== undefined) { send(res, 403); return; }
    const given = Buffer.from(req.headers.authorization ?? '');
    if (given.length !== expected.length || !timingSafeEqual(given, expected)) { send(res, 401); return; }
    const type = (req.headers['content-type'] ?? '').split(';')[0]!.trim().toLowerCase();
    if (type !== 'application/json') { send(res, 415); return; }
    const declared = Number(req.headers['content-length']);
    if (Number.isFinite(declared) && declared > MAX_BODY) { send(res, 413); res.once('finish', () => req.destroy()); return; }
    if (receiving >= MAX_RECEIVING) { send(res, 503); return; }
    receiving++;
    let raw: string | null;
    try { raw = await readBody(req, res); } finally { receiving--; }
    if (raw === null || stopped) { if (stopped) send(res, 503); return; }

    let message: unknown;
    // 모델에게만 가는 프로토콜 오류, 대화 언어를 몰라 영어(아래 오류 글 모두).
    try { message = JSON.parse(raw); } catch { send(res, 400, rpcError(null, -32700, 'Body is not JSON.')); return; }
    const body = object(message);
    const method = body && typeof body.method === 'string' ? body.method : undefined;
    if (!body || body.jsonrpc !== '2.0' || !method) { send(res, 400, rpcError(null, -32600, 'Not a valid JSON-RPC request.')); return; }
    if (body.id === undefined) {
      if (method === 'notifications/cancelled' && gen === generation) {
        const target = object(body.params)?.requestId;
        if (typeof target === 'string' || typeof target === 'number') calls.get(`${path}|${idKey(target)}`)?.cancel();
      }
      send(res, 202);
      return;
    }
    if (typeof body.id !== 'string' && typeof body.id !== 'number') { send(res, 400, rpcError(null, -32600, 'Invalid id.')); return; }
    const id = body.id;
    const params = object(body.params);

    if (method === 'initialize') {
      const version = typeof params?.protocolVersion === 'string' ? params.protocolVersion : DEFAULT_PROTOCOL;
      send(res, 200, rpcResult(id, { protocolVersion: version, capabilities: { tools: { listChanged: false } },
        serverInfo: { name: relay ? `lair_${relay.slug}` : options.serverName, version: '1' },
        ...(!relay && options.instructions ? { instructions: options.instructions } : {}) }));
    } else if (method === 'ping') {
      send(res, 200, rpcResult(id, {}));
    } else if (relay && method === 'tools/list') {
      // 중계 호출은 승인 카드를 기다릴 수 있어 시간 제한을 두지 않는다. 연결이 닫히면 취소한다.
      const slug = relay.slug;
      if (!attached || gen !== generation) {
        const cached = lastRelayList.get(slug);
        send(res, 200, cached ? rpcResult(id, { tools: cached }) : rpcError(id, -32603, 'The tool list is not available right now.'));
        return;
      }
      const live = liveRelays.get(slug) ?? relay;
      const controller = new AbortController();
      // 세대가 바뀌어 취소하면 호출과 같이 본문 없는 204 로 끝낸다. 연결이 닫힌 경우는 쓸 곳이 없다.
      const onClose = () => { if (!res.writableFinished) entry.cancel(); };
      const entry = {
        cancel() {
          listings.delete(entry);
          res.off('close', onClose);
          controller.abort();
          if (!res.headersSent && !res.destroyed) { res.writeHead(204); res.end(); }
        },
      };
      listings.add(entry);
      res.once('close', onClose);
      try {
        const listed = await live.listTools(controller.signal);
        if (!controller.signal.aborted && gen === generation) {
          lastRelayList.set(slug, listed);
          send(res, 200, rpcResult(id, { tools: listed }));
        }
      } catch (error) {
        if (!controller.signal.aborted && gen === generation) send(res, 200, rpcError(id, -32603, error instanceof Error ? error.message : String(error)));
      } finally {
        listings.delete(entry);
        res.off('close', onClose);
      }
    } else if (method === 'tools/list') {
      send(res, 200, rpcResult(id, { tools: tools.map(tool => ({ name: tool.name, description: tool.description, inputSchema: tool.inputSchema, ...(tool.annotations ? { annotations: tool.annotations } : {}) })) }));
    } else if (method === 'tools/call') {
      if (!attached || gen !== generation) { send(res, 200, rpcError(id, -32000, 'App tools are not available right now.')); return; }
      const tool = relay ? undefined : typeof params?.name === 'string' ? byName.get(params.name) : undefined;
      if (!tool && !(relay && typeof params?.name === 'string')) { send(res, 200, rpcError(id, -32602, 'Unknown tool.')); return; }
      if (params!.arguments !== undefined && !object(params!.arguments)) { send(res, 200, rpcError(id, -32602, 'arguments must be an object.')); return; }
      const key = `${path}|${idKey(id)}`;
      if (calls.has(key)) { send(res, 400, rpcError(id, -32600, 'A call with the same id is still running.')); return; }
      if (calls.size >= MAX_CALLS) { send(res, 200, rpcResult(id, { content: [{ type: 'text', text: 'Too many app tools called at once.' }], isError: true })); return; }
      const controller = new AbortController();
      // 취소(알림·연결 닫힘·stop)는 호출 자리와 리스너를 바로 치우고, 응답이 아직이며 연결이 살아 있으면 본문 없는 204 로 끝낸다.
      const onClose = () => { if (!res.writableFinished) entry.cancel(); };
      const entry = {
        cancel() {
          if (calls.get(key) === entry) calls.delete(key);
          res.off('close', onClose);
          controller.abort();
          if (!res.headersSent && !res.destroyed) { res.writeHead(204); res.end(); }
        },
      };
      calls.set(key, entry);
      res.once('close', onClose);
      try {
        const args = object(params!.arguments) ?? {};
        const result = relay
          ? await relayResult(liveRelays.get(relay.slug) ?? relay, params!.name as string, args, controller.signal)
          : await toolResult(tool!, args, controller.signal);
        if (!controller.signal.aborted && gen === generation) send(res, 200, rpcResult(id, result));
      } finally {
        if (calls.get(key) === entry) calls.delete(key);
        res.off('close', onClose);
      }
    } else {
      send(res, 200, rpcError(id, -32601, 'Method not supported.'));
    }
  };

  /** 도는 도구 호출과 중계 tools/list 를 모두 취소한다(세대가 바뀔 때). */
  const cancelRunning = () => {
    for (const entry of [...calls.values()]) entry.cancel();
    for (const entry of [...listings]) entry.cancel();
  };

  const server: Server = createServer((req, res) => {
    handle(req, res).catch(() => send(res, 500));
  });
  server.headersTimeout = HEADERS_TIMEOUT;
  server.requestTimeout = BODY_TIMEOUT;
  server.on('connection', socket => { sockets.add(socket); socket.once('close', () => sockets.delete(socket)); });
  server.on('clientError', (_error, socket) => { try { socket.destroy(); } catch { /* 이미 끊겼다 */ } });

  await new Promise<void>((ok, bad) => {
    server.once('error', bad);
    server.listen(0, '127.0.0.1', () => { server.off('error', bad); ok(); });
  });
  const address = server.address();
  if (!address || typeof address === 'string') { server.close(); throw new WireError(wire('wireMcp.app.portUnknown'), '앱 도구 문의 포트를 알 수 없어.'); }
  host = `127.0.0.1:${address.port}`;
  server.on('error', () => { /* 열린 뒤의 오류는 요청 하나의 문제다 */ });

  return {
    url: `http://${host}/mcp`,
    authorization: `Bearer ${secret}`,
    token: secret,
    relayUrl: (slug: string) => `http://${host}/mcp/${slug}`,
    relayNames: new Set([...relays.keys()].map(slug => `lair_${slug}`)),
    names: new Set(tools.map(tool => `${options.serverName}__${tool.name}`)),
    attach(nextTools: AppTool[], nextRelays?: McpRelay[]) {
      const nextByName = new Map(nextTools.map(tool => [tool.name, tool]));
      const nextLive = new Map((nextRelays ?? []).map(relay => [relay.slug, relay]));
      if (nextByName.size !== openToolNames.size || [...nextByName.keys()].some(name => !openToolNames.has(name))) {
        throw new Error(/* i18n-keep: 내부 불변식 오류, 사용자에게 가지 않음 */ '앱 도구 이름 집합이 문을 열 때와 달라.');
      }
      if (nextLive.size !== relays.size || [...nextLive.keys()].some(slug => !relays.has(slug))) {
        throw new Error(/* i18n-keep: 내부 불변식 오류, 사용자에게 가지 않음 */ '중계 slug 집합이 문을 열 때와 달라.');
      }
      generation++;
      cancelRunning();
      byName = nextByName;
      liveRelays = nextLive;
      attached = true;
    },
    detach() {
      generation++;
      cancelRunning();
      attached = false;
    },
    stop() {
      if (stopped) return;
      stopped = true;
      for (const entry of [...calls.values()]) entry.cancel();
      calls.clear();
      try { server.close(); } catch { /* 이미 닫혔다 */ }
      server.closeAllConnections();
      for (const socket of sockets) socket.destroy();
    },
  };
}

// ---- 감시 작업 웹훅 문(2-A) ----
// 위 MCP 문은 엔진 시도마다 열고 닫으므로, 웹훅은 백엔드가 사는 동안 127.0.0.1 에 따로 하나 연다. 인증은 주소의 작업별 비밀값뿐이고 MCP Bearer 비밀과 섞지 않는다.
// POST /hooks/<작업 번호>/<비밀값>. 본문·비밀값은 기록하지 않는다.

// 웹훅 본문 상한(바이트)·X-Lair-Event-Id 머리 길이 상한은 공유 상한 TASK_EVENT_LIMITS(webhookBodyMax·eventKeyMax)를 쓴다.
const HOOK_CONTENT_TYPE_MAX = 200;
/** 본문을 받는 중인 웹훅 연결 수 상한 */
const HOOK_RECEIVING_MAX = 8;
const HOOK_PATH = /^\/hooks\/([^/]+)\/([^/]+)$/;

let hookDoor: Promise<number> | undefined;

/** 웹훅 문의 포트. 처음 부를 때 127.0.0.1 의 빈 포트에 연다(백엔드를 다시 켜면 포트가 바뀔 수 있다). 열지 못하면 다음 부름이 다시 연다. */
export function webhookPort(): Promise<number> {
  if (!hookDoor) {
    hookDoor = openHookDoor();
    hookDoor.catch(() => { hookDoor = undefined; });
  }
  return hookDoor;
}

async function openHookDoor(): Promise<number> {
  let port = 0;
  let receiving = 0;
  const reply = (res: ServerResponse, status: number) => {
    if (res.headersSent || res.destroyed) return;
    res.writeHead(status, { 'Content-Length': '0' });
    res.end();
  };
  const handle = async (req: IncomingMessage, res: ServerResponse): Promise<void> => {
    const match = HOOK_PATH.exec((req.url ?? '').split('?')[0]!);
    if (!match) { reply(res, 404); return; }
    if (req.method !== 'POST') { res.setHeader('Allow', 'POST'); reply(res, 405); return; }
    // 다른 이름으로 들어온 요청(DNS 다시 묶기)은 받지 않는다.
    if (req.headers.host !== `127.0.0.1:${port}` && req.headers.host !== `localhost:${port}`) { reply(res, 403); return; }
    const eventHeader = req.headers['x-lair-event-id'];
    if (Array.isArray(eventHeader) || (eventHeader !== undefined && (!eventHeader.trim() || eventHeader.length > TASK_EVENT_LIMITS.eventKeyMax))) { reply(res, 400); return; }
    const declared = Number(req.headers['content-length']);
    if (Number.isFinite(declared) && declared > TASK_EVENT_LIMITS.webhookBodyMax) { reply(res, 413); res.once('finish', () => req.destroy()); return; }
    if (receiving >= HOOK_RECEIVING_MAX) { reply(res, 503); return; }
    receiving++;
    let body: string | null;
    try {
      body = await new Promise<string | null>(resolve => {
        const chunks: Buffer[] = [];
        let size = 0;
        let done = false;
        const end = (value: string | null) => { if (done) return; done = true; clearTimeout(timer); req.off('data', onData); resolve(value); };
        const timer = setTimeout(() => { reply(res, 408); req.destroy(); end(null); }, BODY_TIMEOUT);
        const onData = (chunk: Buffer) => {
          size += chunk.length;
          if (size > TASK_EVENT_LIMITS.webhookBodyMax) { reply(res, 413); res.once('finish', () => req.destroy()); end(null); return; }
          chunks.push(chunk);
        };
        req.on('data', onData);
        req.once('end', () => end(Buffer.concat(chunks).toString('utf8')));
        req.once('error', () => end(null));
        req.once('close', () => end(null));
      });
    } finally { receiving--; }
    if (body === null) return;
    let scheduleId: string;
    let secret: string;
    try { scheduleId = decodeURIComponent(match[1]!); secret = decodeURIComponent(match[2]!); } catch { reply(res, 404); return; }
    const ingest = taskIngest();
    if (!ingest) { reply(res, 503); return; }
    const type = req.headers['content-type'];
    const contentType = typeof type === 'string' && type.length <= HOOK_CONTENT_TYPE_MAX ? type : undefined;
    const result = ingest.webhook(scheduleId, secret, eventHeader?.trim(), body, contentType);
    reply(res, result === 'not-found' ? 404 : 202);
  };
  const server: Server = createServer((req, res) => { handle(req, res).catch(() => reply(res, 500)); });
  server.headersTimeout = HEADERS_TIMEOUT;
  server.requestTimeout = BODY_TIMEOUT;
  server.on('clientError', (_error, socket) => { try { socket.destroy(); } catch { /* 이미 끊겼다 */ } });
  await new Promise<void>((ok, bad) => {
    server.once('error', bad);
    server.listen(0, '127.0.0.1', () => { server.off('error', bad); ok(); });
  });
  const address = server.address();
  if (!address || typeof address === 'string') { server.close(); throw new WireError(wire('wireMcp.app.portUnknown'), '웹훅 문의 포트를 알 수 없어.'); }
  port = address.port;
  server.on('error', () => { /* 열린 뒤의 오류는 요청 하나의 문제다 */ });
  // 웹훅 문 때문에 백엔드 프로세스가 끝나지 못하는 일은 없게 한다.
  server.unref();
  return port;
}
