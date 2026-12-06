import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { isIPv4, } from 'node:net';
import { timingSafeEqual } from 'node:crypto';

const [lair, seed, randomCount] = process.argv.slice(2);
// Exact Lair source lines (5f14b25b src/desktop/preview-proxy.ts), asserted line by line against the copy.
const excerpts = [
 [31, ["const HOP_BY_HOP = new Set(['connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization', 'proxy-connection', 'te', 'trailer', 'transfer-encoding', 'upgrade']);"]],
 [34, [
  "export function isLocalName(host: string): boolean {",
  "  let name = host.trim().toLowerCase();",
  "  if (name.startsWith('[') && name.endsWith(']')) name = name.slice(1, -1);",
  "  if (name.endsWith('.')) name = name.slice(0, -1);",
  "  return name === 'localhost' || name.endsWith('.localhost') || name === '::1' || (isIPv4(name) && name.startsWith('127.'));",
  "}"]],
 [42, [
  "function splitAuthority(text: string): { host: string; port: number } | null {",
  "  const match = /^(\\[[^\\]]+\\]|[^:\\[\\]]+):(\\d{1,5})$/.exec(text.trim());",
  "  if (!match) return null;",
  "  const port = Number(match[2]);",
  "  return port > 0 && port < 65536 ? { host: match[1]!, port } : null;",
  "}"]],
 [71, [
  "  const authorized = (headers: IncomingHttpHeaders): boolean => {",
  "    const given = Buffer.from(headers['proxy-authorization'] ?? '');",
  "    return given.length === expected.length && timingSafeEqual(given, expected);",
  "  };"]],
 [106, ["  const reason = (error: unknown): string => (error as Error)?.message || (error as { code?: string })?.code || String(error);"]],
 [113, [
  "  const server: Server = createServer((request: IncomingMessage, response: ServerResponse) => {",
  "    if (!authorized(request.headers)) { deny(response); return; }",
  "    let target: URL;",
  "    try { target = new URL(request.url ?? ''); } catch { response.writeHead(400, { connection: 'close' }); response.end(); return; }",
  "    // https\u00b7ws\u00b7wss \ub294 CONNECT \ub85c \uc628\ub2e4. \uc808\ub300 \uc8fc\uc18c \ud615\uc2dd\uc758 \uc77c\ubc18 \uc694\uccad\uc740 http \ubfd0\uc774\uace0, \uc5c5\uadf8\ub808\uc774\ub4dc\ub294 \ubc1b\uc9c0 \uc54a\ub294\ub2e4.",
  "    if (target.protocol !== 'http:' || request.headers.upgrade) { response.writeHead(501, { connection: 'close' }); response.end(); return; }",
  "    const port = Number(target.port || 80);",
  "    const headers: OutgoingHttpHeaders = {};",
  "    for (const [name, value] of Object.entries(request.headers)) if (!HOP_BY_HOP.has(name)) headers[name] = value;"]],
 [141, [
  "  server.on('connect', (request: IncomingMessage, client: Duplex, head: Buffer) => {",
  "    const done = (line: string): void => { client.end(`HTTP/1.1 ${line}\\r\\nconnection: close\\r\\n\\r\\n`); };",
  "    client.on('error', () => client.destroy());",
  "    if (!authorized(request.headers)) { client.end('HTTP/1.1 407 Proxy Authentication Required\\r\\nproxy-authenticate: Basic realm=\"lair\"\\r\\ncontent-length: 0\\r\\nconnection: close\\r\\n\\r\\n'); return; }",
  "    const target = splitAuthority(request.url ?? '');",
  "    if (!target) { done('400 Bad Request'); return; }"]],
];
const text = readFileSync(join(lair, 'src/desktop/preview-proxy.ts'), 'utf8');
const pinned = text.split(/\r?\n/);
for (const [start, lines] of excerpts) lines.forEach((line, i) => assert.equal(pinned[start + i - 1], line, 'preview-proxy.ts:' + (start + i)));

// The real module with its imports replaced by fakes; nothing is reimplemented here.
const js = stripTypeScriptTypes(text.replace(/^import .*$/gm, '')).replace(/^export /gm, '') +
  '\nreturn { isLocalName, splitAuthority, startPreviewProxy };';

const PASSWORD_BYTES = Buffer.alloc(24, 0xab);
const EXPECTED = `Basic ${Buffer.from(`lair:${PASSWORD_BYTES.toString('hex')}`).toString('base64')}`;
const state = { request: null, connect: null, opener: [], http: [], net: [], writes: [] };
const server = {
  on(event, fn) { if (event === 'connect') state.connect = fn; },
  once() {}, removeListener() {}, listen(_p, _h, cb) { cb(); }, address: () => ({ port: 4321 }), close() {}, closeAllConnections() {},
};
const fakeStream = { destroy() {}, once() {}, on() {}, write() {}, pipe() {}, destroyed: false };
const mod = new Function('createServer', 'httpRequest', 'netConnect', 'isIPv4', 'randomBytes', 'timingSafeEqual', 't', js)(
  handler => { state.request = handler; return server; },
  (options, answer) => { state.http.push({ options, answer }); return { on() {}, destroy() {} }; },
  options => { state.net.push(options); return { once(event, fn) { if (event === 'error') setImmediate(() => fn(new Error('refused'))); }, removeAllListeners() {} }; },
  isIPv4, () => PASSWORD_BYTES, timingSafeEqual, key => key);
const proxy = await mod.startPreviewProxy(() => {});
let openerMode = 'throw';
proxy.setOpener(async (name, port) => {
  state.opener.push([name, port]);
  if (openerMode === 'pass') return { stream: fakeStream, process: null };
  throw openerMode;
});
assert.ok(state.request && state.connect);

const tick = () => new Promise(resolve => setImmediate(resolve));
function fakeResponse(log) {
  return { headersSent: false, writableFinished: false, writeHead(code, ...rest) { log.push([code, ...rest]); }, end() {}, on() {}, destroy() {} };
}
// One request through the real handler. Returns the gate status (0 when the dial was reached) and the dial.
async function runRequest(headers, url, ...modeArg) {
  const mode = modeArg.length ? modeArg[0] : new Error('stop');
  state.opener.length = 0; state.http.length = 0; state.net.length = 0;
  openerMode = mode;
  const head = [];
  state.request({ headers, url, method: 'GET', pipe() {}, on() {} }, fakeResponse(head));
  await tick(); await tick();
  const dialed = state.opener.length + state.net.length > 0;
  return { head, dialed, status: dialed ? 0 : head[0]?.[0], opener: state.opener.slice(), net: state.net.slice(), http: state.http.slice() };
}

const hex = t => Buffer.from(t).toString('hex') || '-';
const cases = [];
function add(label, args, expected) { cases.push({ label, input: [label, ...args].join(' '), expected: [String(expected)] }); }

// ---- local names: the exported function itself.
function localCase(host) { add('local', [hex(host)], +mod.isLocalName(host)); }
function ipv4Case(value) { add('ipv4', [hex(value)], +isIPv4(value)); }

// ---- authority: the real splitAuthority, plus the CONNECT handler for a sample.
function authCase(value) {
  const r = mod.splitAuthority(value);
  add('auth', [hex(value)], r ? `1 ${r.port} ${hex(r.host)}` : '0 0 -');
}
async function connectSample(value) {
  state.opener.length = 0; state.net.length = 0;
  openerMode = new Error('stop');
  const ends = [];
  state.connect({ headers: { 'proxy-authorization': EXPECTED }, url: value }, { on() {}, end: t => ends.push(t), write() {}, destroy() {}, destroyed: false }, Buffer.alloc(0));
  await tick(); await tick();
  const r = mod.splitAuthority(value);
  if (r) assert.ok(state.opener.length + state.net.length === 1, 'CONNECT dials ' + JSON.stringify(value));
  else { assert.equal(state.opener.length + state.net.length, 0); assert.match(ends[0], /^HTTP\/1\.1 400 /); }
  if (r && state.opener.length) assert.deepEqual(state.opener[0], [r.host, r.port]);
}

// ---- hop-by-hop names: which request header names the real handler forwards, and which reply names it passes.
async function hopCase(name) {
  const headers = { 'proxy-authorization': EXPECTED, upgrade: '' };
  if (name !== 'upgrade' && name !== 'proxy-authorization') headers[name] = 'v';
  const r = await runRequest(headers, 'http://localhost:4100/p', 'pass');
  assert.equal(r.status, 0);
  assert.equal(r.http.length, 1);
  const forwarded = r.http[0].options.headers;
  const reply = [];
  const answer = { headers: { [name]: 'v' }, statusCode: 200, statusMessage: 'OK', pipe() {}, on() {} };
  const head = [];
  state.http.length = 0;
  // Re-run to capture the reply callback against a fresh response log.
  state.opener.length = 0; openerMode = 'pass';
  const response = fakeResponse(reply);
  state.request({ headers, url: 'http://localhost:4100/p', method: 'GET', pipe() {}, on() {} }, response);
  await tick(); await tick();
  state.http[0].answer(answer);
  void head;
  const passedReply = Object.keys(reply[0][2]);
  const dropped = !(name in forwarded);
  assert.equal(passedReply.includes(name), !dropped, 'reply side of ' + JSON.stringify(name));
  add('hop', [hex(name)], +dropped);
}

// ---- Proxy-Authorization: 407 or not for a given header value (a missing header is the empty text).
async function authzCase(given) {
  const headers = given === null ? {} : { 'proxy-authorization': given };
  const r = await runRequest(headers, 'http://localhost:4100/p');
  add('authz', [hex(given ?? ''), hex(EXPECTED)], +(r.status !== 407));
}

// ---- gate order over all 16 fact combinations through the real handler.
const BAD_URLS = ['', 'nope', 'http://', '//x', 'http://[::1'];
const NOT_HTTP = ['https://localhost/', 'ws://localhost/', 'ftp://localhost/x', 'file:///etc', 'HTTPS://x.y/'];
let upgradeToggle = 0;
async function gateCase(a, u, p, h, salt = 0) {
  const headers = {};
  if (a) headers['proxy-authorization'] = EXPECTED; else if (salt % 2) headers['proxy-authorization'] = 'Basic nope';
  if (h) headers.upgrade = ['websocket', 'h2c', 'x'][salt % 3]; else if (upgradeToggle++ % 2) headers.upgrade = '';
  const url = !u ? BAD_URLS[salt % BAD_URLS.length] : p ? ['http://localhost:4100/p', 'http://example.com/a?b', 'HTTP://LOCALHOST/'][salt % 3] : NOT_HTTP[salt % NOT_HTTP.length];
  const r = await runRequest(headers, url);
  if (r.status !== 0) assert.ok([407, 400, 501].includes(r.status), 'gate status ' + r.status);
  add('gate', [+a, +u, +p, +h], r.status);
}

// ---- default port: the port the real handler dials for the port text of the URL.
async function portCase(portText, host = 'localhost') {
  const url = `http://${host}${portText ? `:${portText}` : ''}/x`;
  const target = new URL(url);
  const r = await runRequest({ 'proxy-authorization': EXPECTED }, url);
  assert.equal(r.status, 0);
  const port = r.opener.length ? r.opener[0][1] : r.net[0].port;
  add('dport', [hex(target.port)], port);
}

// ---- error reason: which of message / code / String(error) the real module records for a refused dial.
let reasonPort = 1;
async function reasonCase(error, message, code) {
  const url = `http://localhost:${reasonPort++}/x`;
  await runRequest({ 'proxy-authorization': EXPECTED }, url, error);
  const refused = proxy.info(reasonPort - 1)?.refused;
  const kind = message ? 1 : code ? 2 : 3;
  assert.equal(refused, kind === 1 ? message : kind === 2 ? code : String(error), 'reason text');
  add('reason', [hex(message), hex(code)], kind);
}

// ---- fixed cases
const CORES = ['localhost', 'LocalHost', 'LOCALHOST', 'a.localhost', 'A.LOCALHOST', '.localhost', 'b.a.localhost', 'xlocalhost', 'localhostx', 'local host', 'localhost.localhost',
  '::1', '::2', '::', ':::1', '::1::', '127.0.0.1', '127.1', '127.0.0.01', '127.255.255.255', '127.0.0.256', '126.0.0.1', '128.0.0.1', '1.2.3.4', '10.0.0.1', '0.0.0.0',
  '255.255.255.255', '127.0.0.1.1', '127.0.0', '127..0.1', '127.000.000.001', '127.0.0.1a', 'a127.0.0.1', '127.0.0.1\u00a0', '', '.', '..', '[', ']', 'example.com', 'localhost.com',
  '127.\uff10.0.1', '\u0130.localhost', '\u212alocalhost', 'LOCALHO\u017ft', 'localhost\u200b', 'localhos', 'ocalhost', '[::1', '::1]', ' ::1 ', 'l\u00f6calhost', '\ud55c\uae00.localhost', '127.0.0.1\n'];
const WRAPS = [['', ''], ['[', ']'], ['', '.'], ['[', '].'], ['[', '.]'], ['[[', ']]'], ['  ', '  '], ['\t', '\r\n'], ['\u00a0', '\u00a0'], ['\u3000', '\ufeff'], ['\u2028', '\u2029'],
  ['\u0085', '\u200b'], ['\u180e', ''], [' [', '] '], ['[ ', ' ]'], ['\u1680', '\u202f'], ['\u205f', '\u2000'], ['\u200a', '\u200b'], ['', '..'], ['.', '']];
for (const core of CORES) for (const [a, b] of WRAPS) localCase(`${a}${core}${b}`);
for (const v of ['127.0.0.1', '1.2.3.4', '0.0.0.0', '255.255.255.255', '256.0.0.1', '1.2.3', '1.2.3.4.5', '01.2.3.4', '1.2.3.04', '1.2.3.00', '1.2.3.0', '0', '', '...', '1..2.3', '1.2.3.',
  '.1.2.3', '1.2.3.4 ', ' 1.2.3.4', '1.2.3.1000', '1.2.3.256', '1.2.3.255', '1.2.3.250', '1.2.3.199', '1.2.3.299', '200.255.0.9', '2.5.5.5', '25.55.5.5', '0x7f.0.0.1', '\u0663.1.1.1', '1.1.1.\uff11',
  '999.999.999.999', '127.0.0.0001', '1.2.3.4a', 'a.b.c.d', '-1.2.3.4', '+1.2.3.4']) ipv4Case(v);

const HOSTS = ['example.com', '[::1]', '[2001:db8::1]', '[a]', '[]', '[', ']', 'a:b', '', '[a]b', 'a[b', 'a]b', '\ud55c\uae00', ' h ', 'h\n', 'localhost', '127.0.0.1', '[a:b[c]', '[[a]', '[a]]', 'a.b.c', 'x y', '-', '\u00e9'];
const PORTS = ['80', '0', '65535', '65536', '99999', '100000', '007', '00000', '1', '00080', '', 'a', '\u0663', '8 0', ' 80', '80 ', '1e3', '-1', '+1', '0x50', '08', '12345', '123456', '4294967376', '\n80'];
for (const h of HOSTS) for (const p of PORTS) { authCase(`${h}:${p}`); }
for (const v of ['', ':', '::', ':80', 'h', 'h:', '  h:80  ', '\t[::1]:3000\n', '\u00a0h:80\u00a0', '\ufeffh:80', 'h:80\u2028', '[::1]:3000 ', 'a:80:81', '[a]:80:81', 'h:80\n', 'h\u200b:80', 'h:80\u200b', '[a:80', 'a]:80', 'a[:80',
  '[a]:', '[]:', '[ ]:80', '[\n]:80', 'h h:80', 'h:\u00a080']) authCase(v);
for (const v of ['example.com:443', '[::1]:3000', 'localhost:8080', 'bad', 'h:0', '[a]:99999', ' [x]:1 ']) await connectSample(v);

for (const name of ['connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization', 'proxy-connection', 'te', 'trailer', 'transfer-encoding', 'upgrade',
  'host', 'accept', 'content-type', 'content-length', 'cookie', 'x-forwarded-for', 'Connection', 'KEEP-ALIVE', 'Proxy-Authorization', 'Te', 'TE', 'tee', 'te ', ' te', 'trailers', 'trailer-x',
  'connection2', 'xconnection', 'proxy', 'proxy-', 'proxy-connection ', 'transfer', 'transfer-encoding2', 'upgrade-insecure-requests', 'keepalive', 'keep-alive-x', 'proxy-authenticat', 'proxy-authenticates',
  'proxy-authorization2', 'x-upgrade', 'content-encoding', 'user-agent', '', 'a', 'constructor', 'toString', 'hasOwnProperty', '\ud55c', 'conn\u0435ction']) await hopCase(name);

await authzCase(EXPECTED);
await authzCase(null);
await authzCase('');
await authzCase(EXPECTED.slice(0, -1));
await authzCase(`${EXPECTED}x`);
await authzCase(EXPECTED.slice(0, -1) + (EXPECTED.endsWith('=') ? '!' : '='));
await authzCase(`b${EXPECTED.slice(1)}`);
await authzCase(`Basic ${EXPECTED.slice(6)}`.toLowerCase());
await authzCase(EXPECTED.replace('Basic', 'basic'));
await authzCase(`${EXPECTED.slice(0, -1)}\u00e9`);
await authzCase(`\u00e9${EXPECTED.slice(2)}`);
await authzCase(EXPECTED.slice(0, 10) + '\u00e9' + EXPECTED.slice(12));
await authzCase(`${EXPECTED} `);
await authzCase(` ${EXPECTED}`);
await authzCase(EXPECTED.toUpperCase());
await authzCase('Basic');
await authzCase('Basic ');
await authzCase('x'.repeat(EXPECTED.length));
await authzCase('\ud55c'.repeat(Math.floor(EXPECTED.length / 3)) + 'x'.repeat(EXPECTED.length % 3));

for (let m = 0; m < 16; m++) await gateCase(!!(m & 8), !!(m & 4), !!(m & 2), !!(m & 1), m);
for (let s = 0; s < 6; s++) for (let m = 0; m < 16; m++) await gateCase(!!(m & 8), !!(m & 4), !!(m & 2), !!(m & 1), s * 16 + m + 1);

for (const p of ['', '80', '0', '1', '2', '8080', '443', '4100', '65535', '081', '00080', '8', '99', '100', '999', '1000', '9999', '10000', '12345', '54321', '00', '000', '0000', '00000', '65534', '08080']) await portCase(p);
await portCase('8080', 'example.com');
await portCase('', 'example.com');
await portCase('65535', '[::1]');
await portCase('', '127.0.0.1');
await portCase('0', 'host');

await reasonCase(new Error('boom'), 'boom', '');
await reasonCase(Object.assign(new Error(''), { code: 'ECODE' }), '', 'ECODE');
await reasonCase(Object.assign(new Error('msg'), { code: 'ECODE' }), 'msg', 'ECODE');
await reasonCase({ code: 'EONLY' }, '', 'EONLY');
await reasonCase({ message: 'plain', code: 'ZZZ' }, 'plain', 'ZZZ');
await reasonCase('string error', '', '');
await reasonCase(null, '', '');
await reasonCase(undefined, '', '');
await reasonCase(0, '', '');
await reasonCase({}, '', '');
await reasonCase({ message: '', code: '' }, '', '');
await reasonCase({ message: '\ud55c\uae00', code: 'x' }, '\ud55c\uae00', 'x');
await reasonCase({ message: ' ', code: 'x' }, ' ', 'x');
await reasonCase({ code: 'EACCES', message: undefined }, '', 'EACCES');

// ---- random cases
let seedState = Number(seed) >>> 0;
const roll = n => { seedState = (Math.imul(seedState, 1664525) + 1013904223) >>> 0; return Math.floor(seedState * n / 2 ** 32); };
const pick = values => values[roll(values.length)];
const PIECES = ['a', 'b', 'Z', '9', '1', '0', '.', '..', ':', '::', '[', ']', 'localhost', '.localhost', '127', '127.0.0.1', '255', '256', ' ', '\t', '\u00a0', '\u3000', '\ufeff', '\u2028',
  '\u0085', '\u200b', '\u00e9', '\ud55c', '\ud83d\udc08', '-', '_', '\n', '80', '65535', '::1', 'LOCAL', 'Host'];
const WS = ['', '', '', ' ', '\t', '\u00a0', '\u3000', '\n', '\ufeff', '\u2029', '\u1680'];
const rand = max => Array.from({ length: 1 + roll(max) }, () => pick(PIECES)).join('');
const portPiece = () => pick(['80', '0', '65535', '65536', '8080', '007', '1', '', 'x', '99999', '123456', rand(2)]);
for (let i = 0; i < Number(randomCount); i++) {
  localCase(`${pick(WS)}${rand(5)}${pick(WS)}`);
  localCase(`${pick(WS)}${pick(['', '[', '[['])}${pick(['localhost', 'a.localhost', '::1', '127.0.0.1', '127.1.2.3', rand(3)])}${pick(['', '.', ']', '].', '.]'])}${pick(WS)}`);
  ipv4Case(`${roll(300)}.${roll(300)}.${roll(300)}.${roll(300)}`);
  ipv4Case(`${pick(['127', '0', '10', '255', '01', '256'])}.${pick(['0', '00', '1', '255', '9'])}.${pick(['0', '3'])}.${pick(['1', '07', '199', '2'])}${pick(['', '', '.', ' ', '.4'])}`);
  authCase(`${pick(WS)}${pick(['', '[', '[[', '['])}${rand(3)}${pick(['', ']', ']]'])}:${portPiece()}${pick(WS)}`);
  authCase(`${pick(WS)}${rand(4)}${pick(WS)}`);
  await authzCase(pick([null, '', EXPECTED, EXPECTED.slice(1), `${EXPECTED}${pick(['', 'a', '\u00e9'])}`, EXPECTED.slice(0, roll(EXPECTED.length)) + pick(['x', '\u00e9', '']) + EXPECTED.slice(roll(EXPECTED.length)), rand(40)]));
  await hopCase(pick(['connection', 'te', 'upgrade', 'trailer', 'keep-alive', 'transfer-encoding', 'proxy-connection', 'proxy-authenticate', 'proxy-authorization', rand(2), `x-${rand(2)}`, 'host', 'Connection']));
  const m = roll(16);
  await gateCase(!!(m & 8), !!(m & 4), !!(m & 2), !!(m & 1), roll(30));
}
process.stdout.write(JSON.stringify(cases));
