import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { dirname, join } from 'node:path';
import { timingSafeEqual } from 'node:crypto';

const [lair, seed, randomCount] = process.argv.slice(2);
// Exact Lair source lines (5f14b25b src/server/terminal-socket.ts), asserted line by line against the copy.
const excerpts = [
 [
  7,
  [
   "const MAX_SOCK_PATH = process.platform === 'darwin' ? 104 : 108;",
   "const MAX_FRAME = 8 * 1024 * 1024;",
   "const HANDSHAKE_MS = 5_000;",
   "const MAX_PENDING = 4;",
   "const MAX_QUEUE_BYTES = 8 * 1024 * 1024;"
  ]
 ],
 [
  19,
  [
   "function assertDir(path: string): void {",
   "  if (Buffer.byteLength(path, 'utf8') > MAX_SOCK_PATH) throw new Error(`\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \uacbd\ub85c\uac00 \ub108\ubb34 \uae38\uc5b4(${Buffer.byteLength(path, 'utf8')} > ${MAX_SOCK_PATH}).`);",
   "  const dir = dirname(path);",
   "  try {",
   "    mkdirSync(dir, { mode: 0o700 });",
   "  } catch (error) {",
   "    if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error;",
   "  }",
   "  const stat = lstatSync(dir);",
   "  if (stat.isSymbolicLink() || !stat.isDirectory()) throw new Error('\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \ud3f4\ub354\uac00 \uc62c\ubc14\ub974\uc9c0 \uc54a\uc544.');",
   "  if ((stat.mode & 0o777) !== 0o700) throw new Error('\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \ud3f4\ub354 \uad8c\ud55c\uc774 0700\uc774 \uc544\ub2c8\uc57c.');",
   "  const expectedUid = process.getuid?.();",
   "  if (expectedUid !== undefined && stat.uid !== expectedUid) throw new Error('\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \ud3f4\ub354 \uc18c\uc720\uc790\uac00 \ud604\uc7ac \uc0ac\uc6a9\uc790\uc640 \ub2ec\ub77c.');",
   "}",
   "",
   "function assertSocketFile(path: string): void {",
   "  const stat = lstatSync(path);",
   "  if (stat.isSymbolicLink()) throw new Error('\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \uacbd\ub85c\uc5d0 \uc2ec\ubcfc\ub9ad \ub9c1\ud06c\uac00 \uc788\uc5b4.');",
   "  if ((stat.mode & constants.S_IFMT) !== constants.S_IFSOCK) throw new Error('\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \ud30c\uc77c \uc885\ub958\uac00 \ub9de\uc9c0 \uc54a\uc544.');",
   "  if ((stat.mode & 0o777) !== 0o600) throw new Error('\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \uad8c\ud55c\uc774 0600\uc774 \uc544\ub2c8\uc57c.');",
   "  const expectedUid = process.getuid?.();",
   "  if (expectedUid !== undefined && stat.uid !== expectedUid) throw new Error('\ud130\ubbf8\ub110 \ucd9c\ub825 \uc18c\ucf13 \uc18c\uc720\uc790\uac00 \ud604\uc7ac \uc0ac\uc6a9\uc790\uc640 \ub2ec\ub77c.');",
   "}"
  ]
 ],
 [
  53,
  [
   "function secretsMatch(left: string, right: string): boolean {",
   "  const a = Buffer.from(left);",
   "  const b = Buffer.from(right);",
   "  return a.length === b.length && a.length > 0 && timingSafeEqual(a, b);",
   "}"
  ]
 ],
 [
  119,
  [
   "  const enqueue = (client: ActiveClient, frame: string) => {",
   "    if (client.closed) return;",
   "    const bytes = Buffer.byteLength(frame, 'utf8');",
   "    if (bytes > MAX_FRAME || client.queuedBytes + bytes > MAX_QUEUE_BYTES) { dropClient(client); return; }",
   "    client.queue.push(frame);",
   "    client.queuedBytes += bytes;",
   "    flushQueue(client);",
   "  };"
  ]
 ],
 [
  128,
  [
   "  const onData = (client: ActiveClient, chunk: string) => {",
   "    client.buffer += chunk;",
   "    let index = client.buffer.indexOf('\\n');",
   "    while (index >= 0) {",
   "      const frame = client.buffer.slice(0, index);",
   "      client.buffer = client.buffer.slice(index + 1);",
   "      index = client.buffer.indexOf('\\n');",
   "      if (!frame) continue;",
   "      if (Buffer.byteLength(frame, 'utf8') > MAX_FRAME) { dropClient(client); return; }",
   "      let message: unknown;",
   "      try { message = JSON.parse(frame); } catch { dropClient(client); return; }",
   "      messageListener?.(message);",
   "    }",
   "    if (Buffer.byteLength(client.buffer, 'utf8') > MAX_FRAME) dropClient(client);",
   "  };"
  ]
 ],
 [
  161,
  [
   "  const tryHandshake = (client: ActiveClient) => {",
   "    const index = client.buffer.indexOf('\\n');",
   "    if (index < 0) {",
   "      if (Buffer.byteLength(client.buffer, 'utf8') > MAX_FRAME) dropClient(client, false);",
   "      return;",
   "    }",
   "    const line = client.buffer.slice(0, index);",
   "    client.buffer = client.buffer.slice(index + 1);",
   "    if (Buffer.byteLength(line, 'utf8') > MAX_FRAME) { dropClient(client, false); return; }",
   "    let payload: unknown;",
   "    try { payload = JSON.parse(line); } catch { dropClient(client, false); return; }",
   "    if (payload === null || typeof payload !== 'object' || Array.isArray(payload)) { dropClient(client, false); return; }",
   "    const hello = payload as { t?: unknown; secret?: unknown; epoch?: unknown };",
   "    if (hello.t !== 'hello' || typeof hello.secret !== 'string' || hello.epoch !== bootEpoch || !secretsMatch(hello.secret, bootSecret)) {",
   "      dropClient(client, false);",
   "      return;",
   "    }",
   "    finishHandshake(client);",
   "  };"
  ]
 ],
 [
  181,
  [
   "  const accept = (socket: Socket) => {",
   "    if (pending.size >= MAX_PENDING) {",
   "      try { socket.destroy(); } catch { /* \uac70\uc808 */ }",
   "      return;",
   "    }"
  ]
 ]
];
const text = readFileSync(join(lair, 'src/server/terminal-socket.ts'), 'utf8');
const pinned = text.split(/\r?\n/);
for (const [start, lines] of excerpts) lines.forEach((line, i) => assert.equal(pinned[start + i - 1], line, 'terminal-socket.ts:' + (start + i)));

// The real module with its imports replaced by fakes; nothing is reimplemented here.
const js = stripTypeScriptTypes(text.replace(/^import .*$/gm, '')).replace(/^export /gm, '') +
  '\nreturn { openTerminalOutputSocket, secretsMatch };';
const MAX_FRAME = 8 * 1024 * 1024;
const MAX_QUEUE = 8 * 1024 * 1024;
const S_IFMT = 0o170000, S_IFSOCK = 0o140000;

function load({ platform = 'linux', uid = 1000, fs }) {
  const process = { platform, getuid: uid === null ? undefined : () => uid };
  return new Function('timingSafeEqual', 'chmodSync', 'constants', 'lstatSync', 'mkdirSync', 'unlinkSync', 'createServer',
    'dirname', 'process', 'setTimeout', 'clearTimeout', js)(
    timingSafeEqual, () => {}, { S_IFMT, S_IFSOCK }, fs.lstat, () => {}, () => {}, fs.createServer, dirname, process,
    () => 0, () => {});
}

function stat({ link = false, dir = false, mode, uid = 1000 }) {
  return { isSymbolicLink: () => link, isDirectory: () => dir, mode, uid };
}
function enoent() { return Object.assign(new Error('missing'), { code: 'ENOENT' }); }

const goodDir = stat({ dir: true, mode: 0o40700 });
const goodSock = stat({ mode: 0o140600 });
function plainFs(dirStat, sockStat, state = {}, socketPath = '/tmp/t/s.sock') {
  return {
    lstat: path => path === socketPath ? (sockStat() ?? (() => { throw enoent(); })()) : dirStat,
    createServer: accept => { state.accept = accept; return { once() {}, listen(_p, cb) { cb(); }, close(cb) { cb(); } }; },
  };
}

function open(options, dirStat, sockStat) {
  const mod = load({ ...options, fs: plainFs(dirStat, () => sockStat, {}, options.path ?? '/tmp/t/s.sock') });
  return () => mod.openTerminalOutputSocket({ socketPath: options.path ?? '/tmp/t/s.sock', bootSecret: 'S', bootEpoch: 7 });
}
function thrown(fn) { try { fn(); return null; } catch (e) { return e.message; } }

function fakeSocket(state) {
  const handlers = {};
  const socket = {
    writes: [], destroyed: 0, writeOk: true,
    setEncoding() {},
    on(ev, fn) { (handlers[ev] ??= []).push(fn); return socket; },
    once(ev, fn) { (handlers[ev] ??= []).push(fn); return socket; },
    removeAllListeners(ev) { delete handlers[ev]; },
    write(frame) { socket.writes.push(frame); return socket.writeOk; },
    destroy() { socket.destroyed++; },
    emit(ev, ...args) { for (const fn of [...(handlers[ev] ?? [])]) fn(...args); },
  };
  return socket;
}

async function session(platform = 'linux') {
  const state = {};
  const mod = load({ platform, fs: plainFs(goodDir, () => goodSock, state) });
  const result = mod.openTerminalOutputSocket({ socketPath: '/tmp/t/s.sock', bootSecret: 'S', bootEpoch: 7 });
  const messages = [];
  result.port.onMessage(m => messages.push(m));
  result.port.start();
  await result.whenListening();
  const connect = () => { const s = fakeSocket(); state.accept(s); return s; };
  return { mod, result, messages, connect };
}
const hello = (extra = '') => `{"t":"hello","secret":"S","epoch":7${extra}}\n`;
async function active() {
  const s = await session();
  const sock = s.connect();
  sock.emit('data', hello());
  assert.equal(sock.destroyed, 0);
  assert.deepEqual(sock.writes, ['{"t":"ok"}\n']);
  return { ...s, sock };
}

const hex = t => Buffer.from(t).toString('hex') || '-';
const cases = [];
function add(label, args, expected) { cases.push({ label, input: [label, ...args].join(' '), expected: [String(expected)] }); }

// A buffer is a list of segments: a literal string or { rep: string, n } (the string repeated n times).
const lit = t => t;
const rep = (t, n) => ({ rep: t, n });
const realText = segs => segs.map(s => typeof s === 'string' ? s : s.rep.repeat(s.n)).join('');
const tokens = segs => segs.map(s => typeof s === 'string' ? hex(s) : 'r' + hex(s.rep) + 'x' + s.n).join(' ') || '-';
const bytesOf = segs => segs.reduce((n, s) => n + (typeof s === 'string' ? Buffer.byteLength(s) : Buffer.byteLength(s.rep) * s.n), 0);
const frameText = t => t.length > 0 ? t : '';
const fmt = frame => Buffer.byteLength(frame) > 256 ? '#' + Buffer.byteLength(frame) : hex(frame);

// ---- constants, path length
add('consts', [], '104 108 8388608 4 8388608');
for (const darwin of [true, false]) {
  const lengths = [2, 50, 102, 103, 104, 105, 106, 107, 108, 109, 110, 200, 1000];
  for (const n of lengths) pathCase('/' + 'a'.repeat(n - 1), darwin);
  for (const k of [50, 51, 52, 53, 54, 55]) pathCase('/' + 'é'.repeat(k), darwin);
  pathCase('/\u{1f408}'.repeat(26), darwin);
  pathCase('/\u{1f408}'.repeat(27), darwin);
}
function pathCase(path, darwin) {
  const message = thrown(open({ platform: darwin ? 'darwin' : 'linux', path }, goodDir, undefined));
  const tooLong = message !== null && message.startsWith('터미널 출력 소켓 경로가 너무 길어');
  assert.ok(message === null || tooLong, message);
  add('path', [Buffer.byteLength(path), +darwin], +!tooLong);
}

// ---- directory and socket file facts
const DIR_MESSAGES = ['터미널 출력 소켓 폴더가 올바르지 않아.',
  '터미널 출력 소켓 폴더 권한이 0700이 아니야.',
  '터미널 출력 소켓 폴더 소유자가 현재 사용자와 달라.'];
const SOCK_MESSAGES = ['터미널 출력 소켓 경로에 심볼릭 링크가 있어.',
  '터미널 출력 소켓 파일 종류가 맞지 않아.',
  '터미널 출력 소켓 권한이 0600이 아니야.',
  '터미널 출력 소켓 소유자가 현재 사용자와 달라.'];
const UIDS = [['known-equal', 1000, 1000], ['known-other', 1000, 1001], ['unknown', null, 4242]];
function dirCase(link, dir, mode, [, uid, statUid]) {
  const message = thrown(open({ uid }, stat({ link, dir, mode, uid: statUid }), undefined));
  const code = message === null ? 0 : DIR_MESSAGES.indexOf(message) + 1;
  assert.ok(code >= 0 && (message === null || code > 0), message);
  add('dir', [+link, +dir, mode, +(uid !== null), +(uid === statUid)], code);
}
function sockCase(link, mode, [, uid, statUid]) {
  const message = thrown(open({ uid }, goodDir, stat({ link, mode, uid: statUid })));
  const code = message === null ? 0 : SOCK_MESSAGES.indexOf(message) + 1;
  assert.ok(message === null || code > 0, message);
  add('sock', [+link, mode, +(uid !== null), +(uid === statUid)], code);
}
const DIR_MODES = [0o40700, 0o40755, 0o40600, 0o700, 0o40777, 0o40000, 0o41700, 0o42700, 0o40701, 0o100700];
for (const link of [false, true]) for (const dir of [false, true]) for (const mode of DIR_MODES) for (const u of UIDS) dirCase(link, dir, mode, u);
const SOCK_MODES = [0o140600, 0o140666, 0o140700, 0o140000, 0o100600, 0o120600, 0o40600, 0o600, 0o141600, 0o140601];
for (const link of [false, true]) for (const mode of SOCK_MODES) for (const u of UIDS) sockCase(link, mode, u);

// ---- secrets
const secretMod = load({ fs: plainFs(goodDir, () => goodSock) });
function secretCase(a, b) { add('secret', [hex(a), hex(b)], +secretMod.secretsMatch(a, b)); }
const sixtyFour = '0123456789abcdef'.repeat(4);
for (const [a, b] of [['', ''], ['a', 'a'], ['a', 'b'], ['a', ''], ['', 'a'], ['abc', 'abd'], ['abc', 'ab'], ['é', 'é'],
  ['é', 'ab'], ['é', 'é'], [sixtyFour, sixtyFour], [sixtyFour, sixtyFour.slice(0, 63) + 'g'],
  [sixtyFour, 'x' + sixtyFour.slice(1)], ['\u{1f408}', '\u{1f408}'], ['\u{1f408}', '\u{1f409}']]) secretCase(a, b);

// ---- frames after the handshake (onData): one buffer, whole or in chunks
async function framesCase(segs, chunks = 1, rand = null) {
  const { sock, messages } = await active();
  const full = realText(segs);
  if (chunks > 1 && full.length < 100000) {
    let at = 0;
    for (let i = 1; i < chunks; i++) {
      let next = at + Math.floor(rand() * (full.length - at + 1));
      if (next > 0 && next < full.length && full.charCodeAt(next - 1) >= 0xd800 && full.charCodeAt(next - 1) < 0xdc00) next++;
      sock.emit('data', full.slice(at, next));
      at = next;
    }
    sock.emit('data', full.slice(at));
  } else sock.emit('data', full);
  const delivered = messages.map(m => fmt(JSON.stringify(m)));
  add('frames', [tokens(segs)], (delivered.length ? delivered.join(',') : '-') + ' ' + +(sock.destroyed > 0));
}
const j = v => JSON.stringify(v);
const NL = '\n';
const small = [j({ a: 1 }), j('x'), j([1, 2]), j(null), j({ t: 'é\u{1f408}' }), j(5)];
await framesCase([]);
await framesCase([NL]);
await framesCase([NL, NL, NL]);
await framesCase([small[0]]);
await framesCase([small[0], NL]);
await framesCase([NL, small[0], NL]);
await framesCase([small[0], NL, NL, small[1], NL, small[4], NL, small[5]]);
await framesCase([small[0], NL, small[1], NL, small[2], NL, small[3], NL]);
// a frame of exactly MAX_FRAME bytes, one more byte, ASCII and two-byte text
const quoted = (ch, n, tail = '') => ['"', rep(ch, n), ...(tail ? [tail] : []), '"'];
await framesCase([...quoted('a', MAX_FRAME - 2), NL]);
await framesCase([...quoted('a', MAX_FRAME - 1), NL]);
await framesCase([...quoted('é', (MAX_FRAME - 2) / 2), NL]);
await framesCase([...quoted('é', (MAX_FRAME - 2) / 2 - 1, 'ab'), NL]);
await framesCase([...quoted('é', (MAX_FRAME - 2) / 2, 'a'), NL]);
await framesCase([small[0], NL, ...quoted('a', MAX_FRAME - 1), NL, small[1], NL]);
// the unfinished tail: at the cap, over it, bytes versus UTF-16 units
await framesCase([small[0], NL, '"', rep('a', MAX_FRAME - 1)]);
await framesCase([small[0], NL, '"', rep('a', MAX_FRAME)]);
await framesCase([small[0], NL, rep('é', MAX_FRAME / 2)]);
await framesCase([small[0], NL, rep('é', MAX_FRAME / 2), 'a']);
await framesCase([small[0], NL, small[1], NL, rep('é', MAX_FRAME / 2 + 1)]);

// ---- the first line of a connection (tryHandshake): no newline and the line cap
async function hsCase(segs) {
  const s = await session();
  const sock = s.connect();
  sock.emit('data', realText(segs));
  add('hs', [tokens(segs)], sock.destroyed > 0 ? 'drop' : 'go');
}
const padded = n => [`{"t":"hello","secret":"S","epoch":7,"p":"`, rep('a', n), '"}'];
const padBase = bytesOf(padded(0));
await hsCase([]);
await hsCase([hello().slice(0, 10)]);
await hsCase([hello()]);
await hsCase([...padded(MAX_FRAME - padBase), NL]);
await hsCase([...padded(MAX_FRAME - padBase + 1), NL]);
await hsCase([...padded(MAX_FRAME - padBase - 1)]);
await hsCase([...padded(MAX_FRAME - padBase)]);
await hsCase([...padded(MAX_FRAME - padBase + 1)]);
await hsCase([rep('é', MAX_FRAME / 2)]);
await hsCase([rep('é', MAX_FRAME / 2), 'a']);
await hsCase([rep('é', MAX_FRAME / 2), 'a', NL]);

// ---- the hello gate: per-field flags, in the order of the source condition
function helloExpected(f) {
  if (!f.object) return 1;
  if (!f.hello) return 2;
  if (!f.string) return 3;
  if (!f.epoch) return 4;
  if (!f.secret) return 5;
  return 0;
}
async function helloCase(f, payloadText) {
  const code = helloExpected(f);
  add('hello', [+f.object, +f.hello, +f.string, +f.epoch, +f.secret], code);
  if (payloadText === undefined) return;
  const s = await session();
  const sock = s.connect();
  sock.emit('data', payloadText + '\n');
  assert.equal(sock.destroyed === 0, code === 0, payloadText);
  assert.equal(sock.writes.length, code === 0 ? 1 : 0, payloadText);
}
for (let mask = 0; mask < 32; mask++) {
  const f = { object: !!(mask & 1), hello: !!(mask & 2), string: !!(mask & 4), epoch: !!(mask & 8), secret: !!(mask & 16) };
  let body;
  if (!f.object) body = ['null', '[]', '"x"', '5', '[{"t":"hello"}]'][mask % 5];
  else if (!f.string && f.secret) body = undefined; // the host cannot hold a secret match without a string
  else {
    const secret = f.string ? j(f.secret ? 'S' : 'T') : j(mask % 2 ? 12 : null);
    const t = f.hello ? 'hello' : 'bye';
    body = `{"t":"${t}","secret":${secret},"epoch":${f.epoch ? 7 : 8}}`;
    if (!f.string && mask % 4 === 0) body = `{"t":"${t}","epoch":${f.epoch ? 7 : 8}}`;
  }
  await helloCase(f, body);
}
await helloCase({ object: true, hello: true, string: true, epoch: true, secret: true }, '{"t":"hello","secret":"S","epoch":7,"extra":[1]}');
await helloCase({ object: true, hello: true, string: true, epoch: false, secret: true }, '{"t":"hello","secret":"S","epoch":"7"}');
await helloCase({ object: true, hello: true, string: true, epoch: false, secret: true }, '{"t":"hello","secret":"S"}');
await helloCase({ object: true, hello: true, string: true, epoch: true, secret: false }, '{"t":"hello","secret":"","epoch":7}');

// ---- the queue limit: write blocked, frames pile up
const ENQUEUE_CONDITION = 'bytes > MAX_FRAME || client.queuedBytes + bytes > MAX_QUEUE_BYTES';
assert.equal(pinned[121], '    if (' + ENQUEUE_CONDITION + ') { dropClient(client); return; }');
const enqueueOracle = (queued, bytes) => !new Function('MAX_FRAME', 'MAX_QUEUE_BYTES', 'client', 'bytes', 'return ' + ENQUEUE_CONDITION)(
  MAX_FRAME, MAX_QUEUE, { queuedBytes: queued }, bytes);
async function queueRun(sizes) {
  const { sock, result } = await active();
  sock.writeOk = false;
  let queued = 0, first = true;
  for (const size of sizes) {
    const before = sock.destroyed;
    const frameBytes = size;
    result.port.postMessage('a'.repeat(size - 3));
    const dropped = sock.destroyed > before;
    if (frameBytes <= MAX_FRAME) {
      assert.equal(!dropped, enqueueOracle(queued, frameBytes), 'queue step ' + size);
      add('enq', [queued, frameBytes], +!dropped);
    }
    if (dropped) break;
    if (!first) queued += frameBytes;
    first = false;
  }
}
await queueRun([100, 100, 100]);
await queueRun([4194304, 4194304, 4194304, 4194304, 1000]);
await queueRun([1000, MAX_FRAME, 100]);
await queueRun([1000, 1000, MAX_FRAME]);
await queueRun([1000, 1000, MAX_FRAME - 1000, 1000]);
await queueRun([1000, 1000, MAX_FRAME - 1000, 1001]);
await queueRun([1000, 1000, MAX_FRAME - 1000 - 3, 3, 3]);
await queueRun([1000, 1000, 4000000, 4000000, 388608]);
await queueRun([1000, 1000, 4000000, 4000000, 388609]);
for (const [q, b] of [[0, 0], [0, MAX_FRAME], [0, MAX_FRAME + 1], [MAX_QUEUE, 0], [MAX_QUEUE, 1], [MAX_QUEUE - 1, 1], [MAX_QUEUE - 1, 2],
  [1, MAX_FRAME], [MAX_QUEUE + 1, 0], [4194304, 4194304], [4194304, 4194305], [MAX_QUEUE, MAX_FRAME + 1]]) add('enq', [q, b], +enqueueOracle(q, b));

// ---- pending connections
for (let pending = 0; pending <= 4; pending++) {
  const s = await session();
  for (let i = 0; i < pending; i++) assert.equal(s.connect().destroyed, 0);
  const sock = s.connect();
  add('accept', [pending], +(sock.destroyed === 0));
}
{
  const s = await session();
  const socks = [0, 1, 2, 3].map(() => s.connect());
  assert.equal(s.connect().destroyed, 1);
  socks[0].emit('data', '5\n');
  assert.equal(socks[0].destroyed, 1);
  add('accept', [3], +(s.connect().destroyed === 0));
  const fresh = [socks[1], socks[2]];
  fresh[0].emit('data', hello());
  assert.equal(s.connect().destroyed, 0);
  add('accept', [3], 1);
}

// ---- random cases
let state = Number(seed) >>> 0;
const roll = n => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return Math.floor(state * n / 2 ** 32); };
const rand = () => roll(1 << 20) / (1 << 20);
const pick = values => values[roll(values.length)];
for (let i = 0; i < Number(randomCount); i++) {
  const modeKind = roll(3);
  const mode = modeKind === 0 ? roll(0o200000) : pick([0o40700, 0o140600, 0o40700 | roll(8) << 9, 0o140000 | roll(512)]);
  const u = pick(UIDS);
  dirCase(roll(4) === 0, roll(5) !== 0, mode, u);
  sockCase(roll(4) === 0, mode, u);
  const piece = () => pick(['a', 'S', 'é', '\u{1f408}', '0', 'abcdefghij', '́']);
  const rs = () => Array.from({ length: roll(8) }, piece).join('');
  const s1 = rs();
  secretCase(s1, roll(2) ? s1 : rs());
  pathCase('/a' + Array.from({ length: roll(110) }, piece).join('').slice(0, 130), roll(2) === 0);
  const frames = Array.from({ length: roll(6) }, () => pick([...small, j({ k: rs() }), j(rs())]));
  const segs = [];
  for (const f of frames) { segs.push(f); for (let k = 1 + roll(3); k > 0; k--) segs.push(NL); if (roll(5) === 0) segs.push(NL); }
  if (roll(3) === 0) segs.push(pick(small));
  await framesCase(segs, 1 + roll(5), rand);
  if (roll(2)) await hsCase([hello(',"x":"' + rs() + '"')]);
  else await hsCase([rs()]);
  enqueueRandom();
}
function enqueueRandom() {
  const q = pick([0, roll(MAX_QUEUE), MAX_QUEUE - roll(3), MAX_QUEUE + roll(3)]);
  const b = pick([roll(100), MAX_FRAME - roll(3), MAX_FRAME + roll(3), roll(MAX_QUEUE) , MAX_QUEUE - q + roll(3) - 1]);
  if (b >= 0) add('enq', [q, b], +enqueueOracle(q, b));
}
process.stdout.write(JSON.stringify(cases));
