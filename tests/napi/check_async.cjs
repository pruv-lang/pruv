// R-7-9a-d under UV_THREADPOOL_SIZE=1. The test gate holds the pool thread
// inside a task, so queued and running cancellation are deterministic.
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const m = require(process.argv[2]);

assert.equal(process.env.UV_THREADPOOL_SIZE, '1');
const invalid = { code: 'InvalidArg' };
const abort = { name: 'AbortError', code: 'Cancelled', message: 'AbortError' };
const sha = data => crypto.createHash('sha256').update(data).digest('hex');
const started = () => m.gateCounts()[0];
const finished = () => m.gateCounts()[1];
let unhandled = 0;
process.on('unhandledRejection', () => { unhandled += 1; });

function bytesApi() {
  const empty = m.emptyPruvBytes();
  assert.equal(empty, m.emptyPruvBytes());
  assert.equal(empty.byteLength, 0);
  assert.equal(m.copyPruvBytes(new Uint8Array(0)), empty);
  assert.equal(m.copyPruvBytes(Buffer.alloc(0), 0), empty);
  const source = Buffer.from('abc');
  const b = m.copyPruvBytes(source);
  source[0] = 0x7a;  // The copy does not alias its source.
  assert.equal(b.byteLength, 3);
  assert(Object.isFrozen(b) && Object.isFrozen(empty));
  assert.deepEqual(Object.keys(b), []);
  assert.equal(m.copyPruvBytes(source.subarray(1), 2).byteLength, 2);
  // No fixed cap: only the caller's limit.
  assert.equal(m.copyPruvBytes(new Uint8Array(17 << 20)).byteLength, 17 << 20);
  for (const limit of [2, -1, 1.5, NaN]) assert.throws(() => m.copyPruvBytes(source, limit), invalid);
  for (const bad of [[1, 2], 'abc', new Uint16Array(2), new Uint8Array(new SharedArrayBuffer(2)), {}]) {
    assert.throws(() => m.copyPruvBytes(bad), invalid);
  }
  assert.throws(() => new m.PruvBytes(), Error);
  return b;
}

async function results(b) {
  assert.equal((await m.digest(b)).toString('hex'), sha('abc'));
  assert.equal((await m.digest(m.emptyPruvBytes())).toString('hex'), sha(''));
  assert.equal(await m.pairLen(b, 'xy', b), 8);
  assert.equal(await m.need(0), null);
  assert.equal(await m.need(4), 4);
  await assert.rejects(m.need(-1), invalid);
  await assert.rejects(m.fails(-1), { code: 'GenericFailure' });
  assert.equal(await m.fails(5), 5);
  assert.equal(await m.scan(['a', 'bc']), 2);
  // Byte inputs must be PruvBytes. Each failure is synchronous.
  const detached = new ArrayBuffer(4);
  structuredClone(detached, { transfer: [detached] });
  const fakes = [Buffer.from('abc'), new Uint8Array(3), detached,
    new Uint8Array(new SharedArrayBuffer(3)), Object.create(m.PruvBytes.prototype), { byteLength: 3 }, null];
  for (const fake of fakes) assert.throws(() => m.digest(fake), invalid);
  assert.throws(() => m.need(1.5), invalid);
  assert.throws(() => m.need(1, {}), TypeError);
  assert.throws(() => m.need(1, 'signal'), Error);
  // One object serves many concurrent calls, and every call releases its clone.
  const big = m.copyPruvBytes(crypto.randomBytes(1 << 20));
  const all = await Promise.all(Array.from({ length: 8 }, () => m.digest(big)));
  assert.equal(new Set(all.map(x => x.toString('hex'))).size, 1);
  assert.equal(m.bytesRefs(big), 1);
}

async function cancellation(b) {
  // Already aborted: no submission, a rejected promise, inputs released.
  const before = started();
  const pre = new AbortController();
  pre.abort();
  await assert.rejects(m.digest(b, pre.signal), abort);
  assert.equal(started(), before);
  assert.equal(m.bytesRefs(b), 1);

  // Queued: the pool thread is held by another task.
  m.gateArm();
  const first = m.need(1);
  m.gateWaitStarted(before + 1);
  const queued = new AbortController();
  const second = assert.rejects(m.digest(b, queued.signal), abort);
  assert.equal(m.bytesRefs(b), 2);
  queued.abort();
  // The event loop keeps running while the pool thread is busy.
  await new Promise(resolve => setImmediate(resolve));
  m.gateRelease();
  assert.equal(await first, 1);
  await second;
  assert.equal(started(), before + 1);
  assert.equal(m.bytesRefs(b), 1);

  // Running: the checked call finishes, then the result is dropped.
  m.gateArm();
  const running = new AbortController();
  const done = finished();
  const call = m.digest(b, running.signal);
  m.gateWaitStarted(before + 2);
  running.abort();
  m.gateRelease();
  await assert.rejects(call, abort);
  assert.equal(finished(), done + 1);
  assert.equal(m.bytesRefs(b), 1);

  // After completion: no effect.
  const late = new AbortController();
  assert.equal((await m.digest(b, late.signal)).toString('hex'), sha('abc'));
  late.abort();

  // One caller signal for several calls. Its own onabort is kept.
  const shared = new AbortController();
  let fired = 0;
  const own = () => { fired += 1; };
  shared.signal.onabort = own;
  const values = await Promise.all([m.need(2, shared.signal), m.need(3, shared.signal), m.digest(b, shared.signal)]);
  assert.deepEqual(values.slice(0, 2), [2, 3]);
  assert.equal(shared.signal.onabort, own);
  const ahead = started();
  m.gateArm();
  const held = assert.rejects(m.need(4, shared.signal), abort);
  m.gateWaitStarted(ahead + 1);
  const behind = [m.need(5, shared.signal), m.digest(b, shared.signal)].map(p => assert.rejects(p, abort));
  shared.abort();
  assert.equal(fired, 1);
  m.gateRelease();
  await Promise.all([held, ...behind]);
  await assert.rejects(m.need(6, shared.signal), abort);
  assert.equal(m.bytesRefs(b), 1);

  // Each promise settles once, and the next call succeeds.
  let settled = 0;
  const single = new AbortController();
  const count = started();
  m.gateArm();
  const once = m.need(7, single.signal).then(() => { settled += 1; }, () => { settled += 1; });
  m.gateWaitStarted(count + 1);
  single.abort();
  single.abort();
  m.gateRelease();
  await once;
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(settled, 1);
  assert.equal(await m.need(8), 8);
}

async function states() {
  const s = m.accStart(3);
  assert.equal(s.constructor, m.Acc);
  assert.throws(() => new m.Acc(), Error);
  assert.deepEqual(Object.keys(s), []);
  const page = m.copyPruvBytes(Buffer.from('page'));
  assert.deepEqual(await m.accPage(s, page), { more: true });
  // One call in flight per state.
  const next = m.accPage(s, page);
  assert.throws(() => m.accPage(s, page), { code: 'InvalidArg', message: 'state busy' });
  assert.throws(() => m.accCount(s), { message: 'state busy' });
  assert.deepEqual(await next, { more: true });
  assert.equal(m.accCount(s), 2);
  assert.deepEqual(await m.accPage(s, page), { more: false });
  assert.equal(m.accFinish(s), 12);
  assert.throws(() => m.accFinish(s), { message: 'state consumed' });
  assert.throws(() => m.accCount({}), invalid);
  assert.throws(() => m.accPage(page, page), invalid);

  // A cancelled submission keeps the state. A cancelled running page fails it.
  const kept = m.accStart(5);
  const pre = new AbortController();
  pre.abort();
  await assert.rejects(m.accPage(kept, page, pre.signal), abort);
  const count = started();
  m.gateArm();
  const hold = m.need(1);
  m.gateWaitStarted(count + 1);
  const queued = new AbortController();
  const behind = assert.rejects(m.accPage(kept, page, queued.signal), abort);
  queued.abort();
  m.gateRelease();
  await hold;
  await behind;
  assert.equal(m.accCount(kept), 0);
  m.gateArm();
  const running = new AbortController();
  const call = m.accPage(kept, page, running.signal);
  m.gateWaitStarted(count + 2);
  running.abort();
  m.gateRelease();
  await assert.rejects(call, abort);
  assert.throws(() => m.accCount(kept), { message: 'state failed' });
  assert.throws(() => m.accFinish(kept), { message: 'state failed' });

  assert.equal(m.accFinish(m.accStart(0)), 0);
  assert.throws(() => m.accStart(-1), invalid);

  // A borrowed small state stays usable. Take consumes it.
  const mark = m.markNew(7);
  assert.equal(await m.markGet(mark), 7);
  assert.equal(await m.markGet(mark), 7);
  assert.equal(m.markEnd(mark), 7);
  assert.throws(() => m.markGet(mark), { message: 'state consumed' });
}

async function reader() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-read-'));
  try {
    const file = path.join(dir, 'a.bin');
    fs.writeFileSync(file, '0123456789');
    const st = fs.statSync(file, { bigint: true });
    let r = await m.readPruvBytes(file);
    assert.equal(r.size, 10);
    assert.equal(r.mtimeMs, fs.statSync(file).mtimeMs);
    assert.deepEqual(r.id, { dev: st.dev, ino: st.ino });
    assert.equal((await m.digest(r.bytes)).toString('hex'), sha('0123456789'));
    const span = async (options, text) => {
      const got = await m.readPruvBytes(file, options);
      assert.equal(got.bytes.byteLength, text.length);
      assert.equal((await m.digest(got.bytes)).toString('hex'), sha(text), JSON.stringify(options));
    };
    await span({ head: 2, tail: 3 }, '01789');
    await span({ head: 8, tail: 8 }, '0123456789');
    await span({ head: 20 }, '0123456789');
    await span({ tail: 4 }, '6789');
    await span({ head: 0, tail: 0 }, '');
    assert.equal((await m.readPruvBytes(file, { head: 0 })).bytes, m.emptyPruvBytes());
    await m.readPruvBytes(file, { expectId: { dev: st.dev, ino: st.ino } });
    await m.readPruvBytes(file, { expectId: { dev: Number(st.dev), ino: Number(st.ino) } });
    await assert.rejects(m.readPruvBytes(file, { expectId: { dev: st.dev, ino: st.ino + 1n } }), { code: 'IdentityMismatch' });
    if (process.platform !== 'win32') {
      fs.symlinkSync(file, path.join(dir, 'link'));
      await assert.rejects(m.readPruvBytes(path.join(dir, 'link')), { code: 'IsLink' });
    }
    await assert.rejects(m.readPruvBytes(path.join(dir, 'missing')), { code: 'NotFound' });
    await assert.rejects(m.readPruvBytes(dir), { code: 'NotAFile' });
    for (const options of [{ head: -1 }, { tail: 1.5 }, { head: 2 ** 53 }, { expectId: 1 }, { expectId: { dev: -1n, ino: 1n } }]) {
      assert.throws(() => m.readPruvBytes(file, options), invalid);
    }
    assert.throws(() => m.readPruvBytes({}), invalid);
    const fd = fs.openSync(file, 'r');
    r = await m.readPruvBytes(fd, { head: 1, expectId: { dev: st.dev, ino: st.ino } });
    fs.closeSync(fd);
    assert.equal(r.bytes.byteLength, 1);
    const pre = new AbortController();
    pre.abort();
    await assert.rejects(m.readPruvBytes(file, { signal: pre.signal }), abort);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

(async () => {
  const b = bytesApi();
  await results(b);
  await cancellation(b);
  await states();
  await reader();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(unhandled, 0);
})().catch(e => { console.error(e); process.exitCode = 1; });
