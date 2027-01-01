// R-7-9a-e under UV_THREADPOOL_SIZE=1. The test gate holds the pool thread
// inside a task, so queued and running cancellation are deterministic.
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const m = require(process.argv[2]);

const parallel = process.argv[3] === 'parallel';
assert.equal(process.env.UV_THREADPOOL_SIZE, parallel ? '2' : '1');
const invalid = { code: 'InvalidArg' };
const abort = { name: 'AbortError', code: 'Cancelled', message: 'AbortError' };
const sha = data => crypto.createHash('sha256').update(data).digest('hex');
const started = () => m.gateCounts()[0];
const finished = () => m.gateCounts()[1];
const busy = { code: 'InvalidArg', message: 'state busy' };
const consumed = { message: 'state consumed' };
// With one pool thread, a second task starts only after the first compute returned, including its last
// cancellation check. The JS thread has not yielded, so the first result is not delivered yet.
function computed(call) {
  const base = started();
  m.gateArm();
  const pending = call();
  m.gateWaitStarted(base + 1);
  const probe = m.need(1);
  m.gateRelease();
  m.gateWaitStarted(base + 2);
  return { pending, probe };
}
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
  // Anything but an AbortSignal is InvalidArg, with no exception left pending.
  for (const bad of [{}, Object.create(AbortSignal.prototype)]) assert.throws(() => m.need(1, bad), invalid);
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

async function procStates() {
  const fresh = () => m.trackerStart(process.pid);
  const update = (t, signal) => m.trackingTable(t, ['-p', String(process.pid), '-o', 'pid='], 3000, 4096, signal);
  const registry = m.registryStart(process.pid);
  assert.equal(m.registryCount(registry), 1);
  const tracker = fresh();
  assert.deepEqual(Object.keys(tracker), []);
  assert.throws(() => update(tracker, {}), invalid);
  assert.equal(m.trackerCount(tracker), 0);
  const pre = new AbortController();
  pre.abort();
  await assert.rejects(update(tracker, pre.signal), abort);
  assert.equal(m.trackerCount(tracker), 0);

  // A queued call owns its state even before it reaches the pool. Cancelling
  // it skips the Pruv call, restores the state and advances to the third job.
  const second = fresh(), third = fresh();
  const before = started();
  m.gateArm();
  const first = update(tracker);
  m.gateWaitStarted(before + 1);
  const cancel = new AbortController();
  const skipped = assert.rejects(update(second, cancel.signal), abort);
  const last = update(third);
  try {
    assert.throws(() => update(tracker), busy);
    assert.throws(() => m.trackerRead(second), busy);
    assert.throws(() => m.trackerCount(third), busy);
    cancel.abort();
  } finally { m.gateRelease(); }
  const [answer, , next] = await Promise.all([first, skipped, last]);
  assert.equal(started(), before + 2);
  assert.equal(m.trackerCount(second), 0);
  if (process.platform !== 'win32') {
    assert.deepEqual(answer, { count: 1 });
    assert.deepEqual(next, answer);
    assert.equal(m.trackerCount(tracker), 1);
    assert.equal(await m.trackerRead(tracker), 1);
  }

  // A worker has computed the result but JS has not settled the Promise yet.
  const running = new AbortController();
  const { pending, probe } = computed(() => update(second, running.signal));
  assert.throws(() => m.trackerCount(second), busy);
  running.abort();
  await assert.rejects(pending, abort);
  await probe;
  assert.throws(() => m.trackerCount(second), { message: 'state failed' });
  // Unlike the worker-side range check below, this fails in ToNapiValue
  // on the JS thread. A re-entrant read during conversion must still see Busy.
  const converting = fresh();
  let reentered = false;
  globalThis.probeBusy = () => {
    assert.throws(() => m.trackerCount(converting), busy);
    reentered = true;
    return true;
  };
  try {
    m.failConversion();
    const failure = { message: 'injected JS conversion failure' };
    await assert.rejects(m.trackerRead(converting), failure);
    assert(reentered);
    // A failed read restores the lease for synchronous and asynchronous use.
    assert.equal(m.trackerCount(converting), 0);
    assert.equal(await m.trackerRead(converting), 0);
    reentered = false;
    m.failConversion();
    await assert.rejects(update(converting), failure);
  } finally { delete globalThis.probeBusy; }
  assert(reentered);
  assert.throws(() => m.trackerCount(converting), { message: 'state failed' });

  await assert.rejects(m.trackerFail(third), invalid);
  assert.throws(() => m.trackerCount(third), { message: 'state failed' });

  const read = new AbortController();
  const borrowed = computed(() => m.trackerRead(tracker, read.signal));
  read.abort();
  await assert.rejects(borrowed.pending, abort);
  await borrowed.probe;
  assert.equal(m.trackerCount(tracker), answer === null ? 0 : 1);
  await assert.rejects(m.registryEnd(registry, pre.signal), abort);
  assert.equal(m.registryCount(registry), 1);
  const queuedTake = new AbortController();
  const startCount = started();
  m.gateArm();
  const leader = m.registryEnd(m.registryStart(1));
  m.gateWaitStarted(startCount + 1);
  const notTaken = assert.rejects(m.registryEnd(registry, queuedTake.signal), abort);
  const tail = m.registryEnd(m.registryStart(2));
  try {
    assert.throws(() => m.registryCount(registry), consumed);
    queuedTake.abort();
  } finally { m.gateRelease(); }
  await Promise.all([leader, notTaken, tail]);
  assert.equal(started(), startCount + 2);
  assert.equal(m.registryCount(registry), 1);
  const end = m.registryEnd(registry);
  assert.throws(() => m.registryCount(registry), consumed);
  assert.equal(await end, 1);
}

// Runs hook once, when the next write of an array's first element happens: inside ToNapiValue.
function onFirstElement(hook) {
  Object.defineProperty(Array.prototype, '0', {
    configurable: true,
    set(value) {
      delete Array.prototype[0];
      Object.defineProperty(this, '0', { value, enumerable: true, writable: true, configurable: true });
      hook(value);
    },
  });
}

function syncStateConversion() {
  const s = m.accStart(2);
  assert.deepEqual(m.accStep(s), { stepCount: [1] });
  assert.equal(m.accCount(s), 1);
  const failure = new Error('step conversion failed');
  const failed = { code: 'InvalidArg', message: 'state failed' };
  // Writing the result array runs JS inside ToNapiValue, after the update.
  let seen, result;
  try {
    onFirstElement(value => {
      assert.throws(() => m.accCount(s), busy);
      seen = value;
    });
    result = m.accStep(s);
  } finally { delete Array.prototype[0]; }
  assert.deepEqual(result, { stepCount: [2] });
  assert.equal(seen, 2);
  assert.equal(m.accCount(s), 2);

  const taken = m.accStart(1);
  const failing = run => () => {
    try {
      onFirstElement(() => { throw failure; });
      return run();
    } finally { delete Array.prototype[0]; }
  };
  assert.throws(failing(() => m.accView(s)), e => e === failure);
  assert.equal(m.accCount(s), 2);
  assert.throws(failing(() => m.accEnd(taken)), e => e === failure);
  assert.throws(() => m.accCount(taken), consumed);
  assert.throws(failing(() => m.accStep(s)), e => e === failure);
  assert.throws(() => m.accCount(s), failed);

  const set = m.accStart(1);
  assert.equal(m.accSet(set, 7), 7);
  assert.equal(m.accCount(set), 7);
  assert.equal(m.accReset(set), undefined);
  assert.equal(m.accCount(set), 0);
  assert.equal(m.accIncrement(set), 1);
  assert.equal(m.accCount(set), 1);
  assert.throws(() => m.accSet(set, -1), { code: 'GenericFailure', message: 'Pruv Err: -1' });
  assert.throws(() => m.accCount(set), failed);
}

async function states() {
  syncStateConversion();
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

  // A synchronous inout call whose result fails to convert leaves the state failed.
  const big = m.accStart(5);
  assert.throws(() => m.accBig(big), Error);
  assert.throws(() => m.accCount(big), { message: 'state failed' });

  // Aborted after the checked call returned but before delivery: the result is dropped.
  const late = m.accStart(5);
  const lateMark = m.markNew(3);
  for (const [call, after] of [
    [signal => m.accPage(late, page, signal), () => assert.throws(() => m.accCount(late), { message: 'state failed' })],
    [signal => m.markGet(lateMark, signal), async () => assert.equal(await m.markGet(lateMark), 3)],
  ]) {
    const stop = new AbortController();
    const { pending, probe } = computed(() => call(stop.signal));
    stop.abort();
    await assert.rejects(pending, abort);
    assert.equal(await probe, 1);
    await after();
  }
}

async function leases() {
  // A running borrow keeps its state busy until the Promise settles. Then it is usable again.
  const watch = m.markNew(9);
  const reading = new AbortController();
  const { pending: read, probe } = computed(() => m.markGet(watch, reading.signal));
  assert.throws(() => m.markTake(watch), busy);
  reading.abort();
  assert.throws(() => m.markEnd(watch), busy);
  assert.throws(() => m.markGet(watch), busy);
  await assert.rejects(read, abort);
  assert.equal(await probe, 1);
  assert.equal(await m.markGet(watch), 9);

  let base;
  // A queued take consumes at submission. Cancelled before it ran, it gives the state back on settlement.
  const owned = m.markNew(11);
  base = started();
  m.gateArm();
  const holder = m.need(1);
  m.gateWaitStarted(base + 1);
  const queued = new AbortController();
  const taking = assert.rejects(m.markTake(owned, queued.signal), abort);
  assert.throws(() => m.markGet(owned), consumed);
  queued.abort();
  assert.throws(() => m.markGet(owned), consumed);
  m.gateRelease();
  assert.equal(await holder, 1);
  await taking;
  assert.equal(await m.markGet(owned), 11);
  assert.equal(await m.markTake(owned), 11);
  assert.throws(() => m.markGet(owned), consumed);

  // A running take that is aborted has consumed the state.
  const gone = m.markNew(12);
  base = started();
  m.gateArm();
  const running = new AbortController();
  const call = m.markTake(gone, running.signal);
  m.gateWaitStarted(base + 1);
  running.abort();
  m.gateRelease();
  await assert.rejects(call, abort);
  assert.throws(() => m.markGet(gone), consumed);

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
    // The file kind is checked before the identity.
    await assert.rejects(m.readPruvBytes(dir, { expectId: { dev: st.dev, ino: st.ino } }), { code: 'NotAFile' });
    for (const options of [{ head: -1 }, { tail: 1.5 }, { head: 2 ** 53 }, { expectId: 1 }, { expectId: { dev: -1n, ino: 1n } }]) {
      assert.throws(() => m.readPruvBytes(file, options), invalid);
    }
    assert.throws(() => m.readPruvBytes({}), invalid);
    for (const signal of [{}, 5, Object.create(AbortSignal.prototype)]) {
      assert.throws(() => m.readPruvBytes(file, { signal }), invalid);
    }
    const fd = fs.openSync(file, 'r');
    if (process.platform === 'win32') {
      // A Node descriptor belongs to node.exe's C runtime: only paths are accepted.
      assert.throws(() => m.readPruvBytes(fd), invalid);
      fs.closeSync(fd);
    } else {
      // Positional reads keep the caller's file position.
      const two = Buffer.alloc(2);
      fs.readSync(fd, two);
      r = await m.readPruvBytes(fd, { head: 1, tail: 2, expectId: { dev: st.dev, ino: st.ino } });
      assert.equal(r.bytes.byteLength, 3);
      assert.equal((await m.digest(r.bytes)).toString('hex'), sha('089'));
      fs.readSync(fd, two);
      assert.equal(two.toString(), '23');
      fs.closeSync(fd);
      assert.throws(() => m.readPruvBytes(fd), invalid);
      assert.throws(() => m.readPruvBytes(2 ** 31), invalid);
      // A file truncated after the stat rejects with ShortRead and no buffer.
      const shrink = path.join(dir, 'shrink.bin');
      fs.writeFileSync(shrink, '0123456789');
      const seen = m.readGateArm();
      const short = m.readPruvBytes(shrink, { head: 2, tail: 4 });
      m.readGateWait(seen + 1);
      fs.truncateSync(shrink, 5);
      m.readGateRelease();
      await assert.rejects(short, { code: 'ShortRead' });
    }
    const pre = new AbortController();
    pre.abort();
    await assert.rejects(m.readPruvBytes(file, { signal: pre.signal }), abort);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

async function cooperative() {
  const any = AbortSignal.any;
  const derived = [];
  AbortSignal.any = function (signals) {
    const local = any.call(this, signals);
    derived.push(local);
    return local;
  };
  try {
    const pre = AbortSignal.abort();
    assert.equal(await m.chunks(pre, 8), 0);
    const live = new AbortController();
    const own = () => {};
    live.signal.onabort = own;
    const seen = m.readGateArm();
    const running = m.chunks(live.signal, 8);
    m.readGateWait(seen + 1);
    live.abort();
    m.readGateRelease();
    assert.equal(await running, 1);
    assert.equal(live.signal.onabort, own);
    const late = new AbortController();
    assert.equal(await m.chunks(late.signal, 7), 7);
    late.abort();
    assert.throws(() => m.chunks({}, 1), invalid);
    const fresh = new AbortController().signal;
    assert.throws(() => m.chunks(fresh, 1, {}), invalid);
    await assert.rejects(m.chunks(fresh, -1));
    await assert.rejects(m.chunks(pre, 8, pre), abort);
    const both = new AbortController();
    const n = m.readGateArm();
    const cancelled = m.chunks(both.signal, 8, both.signal);
    m.readGateWait(n + 1);
    both.abort();
    m.readGateRelease();
    await assert.rejects(cancelled, abort);

    for (const run of [m.runProgress]) {
      const a = m.startProgress(), b = m.startProgress(), c = m.startProgress();
      const next = started() + 1;
      m.gateArm();
      const first = run(a, fresh);
      m.gateWaitStarted(next);
      const stop = new AbortController();
      const queued = run(b, stop.signal);
      assert.throws(() => run(b, fresh), busy);
      const skip = new AbortController();
      const skipped = assert.rejects(run(c, fresh, skip.signal), abort);
      assert.throws(() => m.progressCount(b), busy);
      stop.abort();
      skip.abort();
      // A queued delivery abort rejects before the running call ends.
      await skipped;
      m.gateRelease();
      assert.equal(await first, 8);
      assert.equal(await queued, 0);
      assert.equal(m.progressCount(a), 8);
      assert.equal(m.progressCount(b), 0);
      assert.equal(m.progressCount(c), 0);
    }
    assert(derived.length >= 10);
    assert(derived.every(s => s.onabort == null));
    const { getEventListeners } = require('node:events');
    assert(derived.every(s => getEventListeners(s, 'abort').length === 0));
  } finally {
    m.gateRelease();
    m.readGateRelease();
    AbortSignal.any = any;
  }
}

async function streams() {
  const data = Buffer.from('abcdefg');
  const want = Buffer.from(sha(data), 'hex');
  const a = data.subarray(0, 3), b = data.subarray(3);
  assert.deepEqual(m.digestPair(a, b), want);
  assert.deepEqual(m.digestPair(b, a), Buffer.from(sha(Buffer.concat([b, a])), 'hex'));
  const out = Buffer.alloc(34, 7);
  m.digestInto(data, out);
  assert.deepEqual(out, Buffer.concat([want, Buffer.from([7, 7])]));
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-stream-'));
  try {
    const file = path.join(dir, 'sample');
    fs.writeFileSync(file, data);
    assert.deepEqual(await m.hashFile(file, 7, 3), want);
    assert.deepEqual(await m.hashFile(file, 0, 4), Buffer.from(sha(''), 'hex'));
    assert.equal(await m.hashFile(file, 8, 4), null);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }

  const hex = s => Buffer.from(s, 'hex');
  const der = raw => Buffer.concat([hex('302a300506032b6570032100'), raw]);
  const check = (key, sig, msg, expected) => {
    const publicKey = crypto.createPublicKey({ key, type: 'spki', format: 'der' });
    const answer = crypto.verify(null, msg, publicKey, sig);
    if (expected !== undefined) assert.equal(answer, expected);
    const mid = Math.ceil(msg.length / 2);
    assert.equal(m.verifyStream(key, sig, msg.subarray(0, mid), msg.subarray(mid)), answer);
  };
  // RFC 8032, section 7.1, tests 1 and 2.
  const k = der(hex('d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a'));
  const sig = hex('e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155' +
                  '5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b');
  const k2 = der(hex('3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c'));
  const empty = Buffer.alloc(0);
  check(k, sig, empty, true);
  const invalidPoint = Buffer.alloc(32);
  invalidPoint[0] = 2; // y = 2 does not decompress to an Edwards point.
  assert.equal(m.edBeginError(der(invalidPoint), sig), 1);
  assert.equal(m.edBeginError(k, sig), 0);
  check(k2, hex('92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da' +
                '085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00'), hex('72'), true);
  check(k2, sig, empty, false);
  check(k, sig.subarray(1), empty, false);
  check(k, Buffer.concat([sig, hex('00')]), empty, false);
  const largeS = Buffer.from(sig);
  largeS.fill(255, 32);
  check(k, largeS, empty, false);
  const malformed = Buffer.from(k);
  malformed[8] = 0x71;
  // The bridge requires exactly one DER object, even on Node versions
  // whose key decoder ignores bytes following it.
  assert.equal(m.verifyStream(Buffer.concat([k, hex('00')]), sig, empty, empty), false);
  for (const key of [k.subarray(1), malformed]) {
    assert.throws(() => crypto.createPublicKey({ key, type: 'spki', format: 'der' }));
    assert.equal(m.verifyStream(key, sig, empty, empty), false);
  }
  const id = Buffer.alloc(32);
  id[0] = 1;
  check(der(id), Buffer.concat([id, Buffer.alloc(32)]), empty);
  check(der(Buffer.alloc(32)), Buffer.alloc(64), empty);
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
  const key = publicKey.export({ format: 'der', type: 'spki' });
  for (const length of [7900, 1 << 20]) {
    const mid = length / 2;
    const msg = Buffer.alloc(length, 81);
    msg.fill(82, mid);
    const signature = crypto.sign(null, msg, privateKey);
    check(key, signature, msg, true);
    check(key, signature, Buffer.concat([msg.subarray(mid), msg.subarray(0, mid)]), false);
    msg[length - 1] ^= 1;
    check(key, signature, msg, false);
  }
}

// R-7-9h: the worker fills a JS-allocated buffer. Delivery shares its storage,
// and every refused, skipped or cancelled call drops its reference.
async function outputs() {
  const any = AbortSignal.any;
  const derived = [];
  AbortSignal.any = function (signals) {
    const local = any.call(this, signals);
    derived.push(local);
    return local;
  };
  try {
    const fresh = new AbortController().signal;
    const p = m.startProgress();
    const r = await m.fillProgress(p, fresh, 64);
    assert.equal(r.used, 32);
    assert(Buffer.isBuffer(r.out));
    assert.equal(r.out.length, 32);
    // No copy: the delivered view is a prefix of the 64-byte allocation.
    assert.equal(r.out.byteOffset, 0);
    assert.equal(r.out.buffer.byteLength, 64);
    assert.equal(r.out.toString('latin1'), 'abcdefghijklmnopqrstuvwxyzabcdef');
    // The allocation is zeroed before the worker writes: no stale byte past `used`.
    assert(new Uint8Array(r.out.buffer, r.out.byteOffset + 32, 32).every(b => b === 0));
    assert.equal(m.progressCount(p), 32);
    assert.equal((await m.fillProgress(p, fresh, 0)).out.length, 0);
    assert.throws(() => m.fillProgress(p, fresh, -1), invalid);
    assert.throws(() => m.fillProgress(p, fresh, 1.5), invalid);
    const pre = await m.fillProgress(p, AbortSignal.abort(), 64);
    assert.equal(pre.used, 0);
    assert.equal(pre.out.length, 0);
    const big = 16 * 1024 * 1024;
    const settle = async () => {
      for (let i = 0; i < 4; ++i) {
        await new Promise(resolve => setImmediate(resolve));
        global.gc();
      }
    };
    await settle();
    const base = process.memoryUsage().arrayBuffers;
    for (let i = 0; i < 16; ++i) {
      await assert.rejects(m.fillProgress(p, fresh, big, AbortSignal.abort()), abort);
      // A call cancelled after it borrowed its state leaves that state failed.
      const q = m.startProgress();
      const stop = new AbortController();
      const cancelled = m.fillProgress(q, fresh, big, stop.signal);
      assert.throws(() => m.fillProgress(q, fresh, big), busy);
      stop.abort();
      await assert.rejects(cancelled, abort);
    }
    await settle();
    assert(process.memoryUsage().arrayBuffers - base < big, 'output buffers leaked');
    assert(derived.every(s => s.onabort == null));
    const { getEventListeners } = require('node:events');
    assert(derived.every(s => getEventListeners(s, 'abort').length === 0));
  } finally {
    AbortSignal.any = any;
  }
}

// R-7-9e under UV_THREADPOOL_SIZE=2: fs-only state entries lease on the JS
// thread and do not queue behind each other. b starts while a is still held
// in the gate; the same state again is busy.
async function fsParallel() {
  const fresh = new AbortController().signal;
  const a = m.startProgress(), b = m.startProgress(), c = m.startProgress();
  const next = started() + 1;
  m.gateArm();
  try {
    const first = m.runFsProgress(a, fresh);
    m.gateWaitStarted(next);
    const stop = new AbortController();
    const second = m.runFsProgress(b, stop.signal);
    m.gateWaitStarted(next + 1);
    assert.throws(() => m.runFsProgress(b, fresh), busy);
    assert.throws(() => m.progressCount(b), busy);
    await assert.rejects(m.runFsProgress(c, fresh, AbortSignal.abort()), abort);
    stop.abort();
    m.gateRelease();
    assert.equal(await first, 8);
    assert.equal(await second, 0);
    assert.equal(m.progressCount(a), 8);
    assert.equal(m.progressCount(b), 0);
    assert.equal(m.progressCount(c), 0);
  } finally {
    m.gateRelease();
  }
}

// V8 is told what a large state holds, so allocating alone collects dropped
// ones. Without that the small class objects never bring on a collection.
async function largeStates() {
  // externalBytes reads V8's total, which also counts array buffers: collect the
  // earlier ones first. No finalizer runs between synchronous calls.
  global.gc();
  await new Promise(resolve => setImmediate(resolve));
  global.gc();
  const before = m.externalBytes();
  const told = () => m.externalBytes() - before;
  const s = m.bulkStart(1 << 20);
  const made = told();
  assert.ok(made >= 8 << 20 && made < 9 << 20, `told ${made}`);
  assert.equal(m.bulkPush(s, 1), (1 << 20) + 1);
  assert.ok(told() >= 16 << 20 && told() < 17 << 20, `told ${told()}`);
  assert.equal(m.bulkEnd(s), (1 << 20) + 1);
  assert.equal(told(), 0);
  const deep = m.deepStart(1000);
  assert.ok(told() >= 0 && told() < 1 << 20, `told ${told()}`);
  assert.equal(m.indexCount(deep), 0);
  assert.throws(() => m.bulkPush(s, 1), consumed);
  assert.equal(m.indexCount(await m.indexStart()), 0);
  let freed = 0;
  const registry = new FinalizationRegistry(() => ++freed);
  for (let i = 0; i < 40; ++i) {
    registry.register(m.bulkStart(1 << 20), i);
    await new Promise(resolve => setImmediate(resolve));
  }
  assert.ok(freed > 0, 'no large state was collected');
}

(async () => {
  if (parallel) { await fsParallel(); return; }
  if (process.argv[3] !== 'lease') {
    const reader = m.readerOpen(__filename);
    assert.equal(m.readerRead(reader), 1);
    assert.equal(m.readerFinish(reader), 1);
    assert.throws(() => m.readerRead(reader), consumed);
    const abandoned = new WeakRef(m.readerOpen(__filename));
    for (let i = 0; i < 10 && abandoned.deref(); ++i) {
      await new Promise(resolve => setImmediate(resolve));
      global.gc();
    }
    assert.equal(abandoned.deref(), undefined);
    await cooperative();
    await outputs();
    await streams();
  }
  const b = bytesApi();
  await results(b);
  await cancellation(b);
  await states();
  await procStates();
  await leases();
  await reader();
  await largeStates();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(unhandled, 0);
})().catch(e => { console.error(e); process.exitCode = 1; });
