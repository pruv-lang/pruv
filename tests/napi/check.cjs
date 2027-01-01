const assert = require('node:assert/strict');
const m = require(process.argv[2]);
const invalid = { code: 'InvalidArg' };
if (process.argv[3] === 'single') {
  const watchdog = setTimeout(() => { throw Error('single worker stalled'); }, 10000);
  const order = [];
  const run = (script, label) => m.runCommand(process.execPath, ['-e', script], 5000, 'C')
    .then(value => { order.push(label); return value; });
  Promise.all([
    run("setTimeout(() => process.stdout.write('first'), 100)", 1),
    run('process.exit(1)', 2),
    run("process.stdout.write('last')", 3),
  ]).then(values => {
    assert.deepEqual(values, ['first', null, 'last']);
    assert.deepEqual(order, [1, 2, 3]);
  }).catch(e => { console.error(e); process.exitCode = 1; }).finally(() => clearTimeout(watchdog));
  return;
}
if (process.argv[3] === 'compact') {
  const watchdog = setTimeout(() => { throw Error('direct wait stalled'); }, 10000);
  directLaunch().catch(e => { console.error(e); process.exitCode = 1; }).finally(() => clearTimeout(watchdog));
  return;
}

async function directLaunch() {
  assert.throws(() => m.launch('', ''), /Process spawn error: 1/);
  assert.throws(() => m.launch(process.execPath, 'a\0b'), /Process spawn error: 1/);
  assert.throws(() => m.launch(process.execPath + '.missing', ''), /Process spawn error: 2/);
  const child = m.launch(process.execPath, 'process.exit(23)');
  assert(child.pid() > 1);
  await eventually(() => child.poll(), 'direct child did not exit');
  const wait = child.wait();
  assert(wait instanceof Promise);
  assert.throws(() => child.close(), invalid);
  assert.equal(await wait, 23);
  const running = m.launch(process.execPath, 'setTimeout(() => {}, 15000)');
  const pid = running.pid();
  const close = running.close();
  assert.throws(() => running.wait(), invalid);
  assert.equal(await close, undefined);
  assert.throws(() => process.kill(pid, 0), { code: 'ESRCH' });
  const lost = m.launch(process.execPath, 'setTimeout(() => {}, 15000)').pid();
  await eventually(() => {
    global.gc();
    try { process.kill(lost, 0); return false; } catch (e) { return e.code === 'ESRCH'; }
  }, 'unclosed direct child survived finalization');
}

assert.equal(m.run(3), 12);
assert.equal(m.read({ n: 42 }), 42);
const point = { leftX: -2147483648, right: 4294967295, scale: 0.75, active: true };
assert.deepEqual(m.echoPoint(point), point);
// An input field takes null, undefined or no property for None.
const blank = { id: 1, used: null, ids: null, last: null };
for (const none of [{}, { used: undefined, ids: undefined, last: undefined }, { used: null, ids: null, last: null }]) {
  assert.deepStrictEqual(m.echoVisit({ id: 1, ...none }), blank);
}
const visit = { id: 2, used: 0, ids: [3], last: point };
assert.deepStrictEqual(m.echoVisit(visit), visit);
assert.throws(() => m.echoVisit({ id: 1, used: 'x' }), /PruvIn_Visit\.used/);
assert.deepStrictEqual(m.noTag(), { name: null });
assert.throws(() => m.echoPoint({ ...point, right: -1 }), invalid);
assert.throws(() => m.echoPoint({ ...point, leftX: 2147483648 }), invalid);
assert.equal(m.maybeValue(null), null);
assert.equal(m.maybeValue(undefined), null);
assert.equal(m.maybeValue(-42), -42);
assert.equal(m.maybeValue(Number.MIN_SAFE_INTEGER), Number.MIN_SAFE_INTEGER);
assert.equal(m.maybeValue(-0), 0);
for (const n of [NaN, -Infinity, -1.25, -Number.MIN_VALUE, Number.MIN_VALUE, -(2 ** 53)]) {
  assert.throws(() => m.maybeValue(n), invalid);
}
for (const f of [m.countValue, m.wideValue]) {
  assert.equal(f(Number.MAX_SAFE_INTEGER), Number.MAX_SAFE_INTEGER);
  for (const n of [-1, NaN, Infinity, 1.1, 2 ** 53]) assert.throws(() => f(n), invalid);
}
assert.throws(() => m.nextValue(Number.MAX_SAFE_INTEGER), invalid);
assert.throws(() => m.nextValue(-1), { ...invalid, message: /requires/ });
assert.equal(m.nextValue(1), 2);
assert.deepEqual(m.tryValues(true), [42]);
assert.throws(() => m.tryValues(false), { code: 'GenericFailure', message: /Pruv Err: 3/ });
assert.deepEqual(m.names(['한글', '🎶', '']), ['한글', '🎶', '']);
for (const b of [Buffer.from([0, 255]), new Uint8Array([0, 255])]) {
  assert.deepEqual(m.roundTrip(b), Buffer.from([0, 255]));
}
assert.equal(m.hidden, undefined);
assert.equal(m.totalBytes([]), 0);
assert.equal(m.totalBytes(['가', 'A\0', '', '🎶']), 9);
assert.equal(m.atText(['a', '🎶'], 1), 4);
assert.throws(() => m.totalBytes(['ok', 4]), invalid);
assert.throws(() => m.totalBytes(Array(1)), invalid);
const reads = [];
const words = [0, 1, 2];
for (const i of words.slice()) {
  Object.defineProperty(words, i, { get() { reads.push(i); return 'x'.repeat(i); } });
}
assert.equal(m.totalBytes(words), 3);
assert.deepEqual(reads, [0, 1, 2]);
reads.length = 0;
assert.equal(m.checkWords(['', 'a']), 2);
Object.defineProperty(words, 3, { get() { throw Error('read after return'); } });
assert.throws(() => m.checkWords(words), { code: 'GenericFailure', message: /Pruv Err: 2/ });
assert.deepEqual(reads, [0, 1, 2]);
assert.throws(() => m.checkWords(['a', 4, 'xx']), invalid);
const tooMany = Array(1000001);
Object.defineProperty(tooMany, 0, { get() { throw Error('read before requires'); } });
assert.throws(() => m.totalBytes(tooMany), { ...invalid, message: /requires/ });
const badGetter = Error('bad getter');
const throwing = ['ok', ''];
Object.defineProperty(throwing, 1, { get() { throw badGetter; } });
assert.throws(() => m.totalBytes(throwing), e => e === badGetter);
throwing[0] = 'x';
assert.throws(() => m.checkWords(throwing), e => e === badGetter);

for (const s of ['', 'a\0한👋e\u0301', '👨‍👩‍👦']) assert.equal(m.tally(s), [...s].length);
assert.equal(m.larger(-3, -8), -3);
assert.equal(m.unsignedMax(4294967295, 2), 4294967295);
for (const v of [Buffer.alloc(0), Buffer.from('abc'), new Uint8Array([255, 0, 42])]) {
  assert.deepEqual(m.digest(v), require('node:crypto').createHash('sha256').update(v).digest());
  m.borrow(v);
  if (v.length) assert.equal(v[0], 0);
}
const bytes = Buffer.from([2, 3, 4, 5]);
const dst = bytes.subarray(1, 2);
m.transfer(dst, bytes.subarray(2, 3), bytes.subarray(3));
assert.deepEqual([...bytes], [2, 4, 4, 1]);
assert.throws(() => m.transfer(dst, bytes, bytes.subarray(3)), invalid);
assert.throws(() => m.transfer(dst, bytes.subarray(3), dst), invalid);
assert.throws(() => m.transfer(dst, bytes.subarray(3), Buffer.alloc(0)), invalid);
assert.throws(() => m.borrow(new Uint16Array(1)), invalid);
assert.throws(() => m.borrow(new Uint8Array(new SharedArrayBuffer(4))), invalid);

// Read-only and owned bytes reject shared memory and other array kinds as inout does.
const shared = new Uint8Array(new SharedArrayBuffer(4));
for (const bad of [shared, new Uint8ClampedArray(4), [1, 2]]) {
  assert.throws(() => m.digest(bad), invalid);
  assert.throws(() => m.firstByte(bad, { x: 0 }), invalid);
  assert.throws(() => m.keptByte(bad, { x: 0 }), invalid);
  assert.throws(() => m.boxedByte({ data: bad }), invalid);
}
// A later argument's getter moves the bytes away before the entry runs. A borrowing
// entry then sees the detached, empty view; an owned argument keeps what it converted.
const moving = () => {
  const buffer = new ArrayBuffer(1 << 20);
  const bytes = new Uint8Array(buffer).fill(1);
  return [bytes, { get x() {
    new Uint8Array(structuredClone(buffer, { transfer: [buffer] })).fill(9);
    return 0;
  } }];
};
assert.equal(m.firstByte(...moving()), -1);
assert.equal(m.keptByte(...moving())[0], 1);
assert.deepEqual(m.keptByte(new Uint8Array([9, 5, 6]).subarray(1), { x: 0 }), Buffer.from([5, 6]));
assert.equal(m.boxedByte({ data: Buffer.from([7]) }), 7);
const gone = new Uint8Array(4);
structuredClone(gone.buffer, { transfer: [gone.buffer] });
assert.equal(m.firstByte(gone, { x: 0 }), -1);
assert.equal(m.keptByte(gone, { x: 0 }).length, 0);
const viewed = Buffer.from([9, 2, 3]);
const same = m.sameBytes(viewed.subarray(1));
assert.deepEqual(same, Buffer.from([2, 3]));
viewed.fill(0);
assert.deepEqual(same, Buffer.from([2, 3]));
assert.deepEqual(m.textBytes('한a'), Buffer.from('한a'));
assert.deepEqual(m.textBytes('x'.repeat(5000)), Buffer.from('x'.repeat(5000)));

assert.equal(m.lookup({}), 0);
assert.equal(m.lookup({ 한글: '🌳', '': '', 'a b': 'x' }), 3);
assert.throws(() => m.lookup({ bad: 3 }), /String/);

async function eventually(check, message, delay = 20) {
  const deadline = Date.now() + 3000;
  while (!await check()) {
    assert(Date.now() < deadline, message);
    await new Promise(resolve => setTimeout(resolve, delay));
  }
}

async function immediateTree() {
  assert.throws(() => m.launchNow('', ''), /Process spawn error/);
  assert.equal(m.rawSignal(0, true, 0), 3);
  assert.equal(m.startMarker(0), null);
  const first = m.launchNow(process.execPath, 'setTimeout(() => {}, 15000)');
  const pid = first.pid();
  const wait = first.wait();
  assert(wait instanceof Promise);
  try {
    assert.throws(() => first.wait());
    assert.throws(() => first.close());
    assert.equal(m.rawSignal(pid, false, 0), 0);
    assert.equal(m.rawSignal(pid, true, 0), 0);
    assert.equal(m.rawSignal(pid, true, -1), 3);
    const marker = m.startMarker(pid);
    assert.equal(typeof marker, 'string');
    if (process.platform === 'linux') {
      const stat = require('node:fs').readFileSync('/proc/' + pid + '/stat', 'utf8');
      assert.equal(marker, stat.slice(stat.lastIndexOf(')') + 1).trim().split(/ +/)[19]);
    }
    // The second launch bypasses both the per-entry FIFO and the worker pool.
    const second = m.launchNow(process.execPath, 'process.stdout.write("ignored"); process.exit(23)');
    assert(second.pid() > 1 && second.pid() !== pid);
    if (process.env.UV_THREADPOOL_SIZE === '1') {
      await eventually(() => second.poll(), 'independent launch stalled');
    }
    const done = second.wait();
    if (process.env.UV_THREADPOOL_SIZE !== '1') assert.equal(await done, 23);
    assert.equal(m.startMarker(pid), marker);
    assert.equal(m.rawSignal(pid, true, 9), 0);
    assert.equal(await done, 23);
  } finally {
    assert.notEqual(await wait, 0);
  }
}

async function interactive(dir) {
  const fs = require('node:fs');
  // The PTY has an explicit environment. Windows Node needs SystemRoot
  // to initialize its random number generator before running the script.
  const systemRoot = process.platform === 'win32' ? process.env.SystemRoot : '';
  if (process.platform === 'win32') assert(systemRoot, 'missing SystemRoot for Node PTY');
  const launch = (script, tty) => m.interactive(process.execPath, script, tty, systemRoot);
  const child = await launch(`
    process.stdin.pipe(process.stdout);
    process.stdin.on('end', () => process.stderr.write('end'));
  `, false);
  let consumed = false;
  try {
    assert.equal(child.tryRead(1, 65536), null);
    assert.throws(() => child.tryRead(0, 100), invalid);
    assert.throws(() => child.tryRead(1, 65537), invalid);
    assert.equal(child.resize(80, 24), false);
    assert.equal(child.tryWrite(Buffer.from([0, 255, 1])), 3);
    child.closeStdin();
    assert.throws(() => child.tryWrite(Buffer.from('x')));
    for (const [stream, expected] of [[1, Buffer.from([0, 255, 1])], [2, Buffer.from('end')]]) {
      const chunks = [];
      await eventually(() => {
        // A smaller request must not expose the high-water scratch buffer.
        const b = child.tryRead(stream, 2);
        if (b === null) return false;
        assert(Buffer.isBuffer(b) && b.length <= 2);
        if (!b.length) return true;
        chunks.push(b);
        return false;
      }, 'missing stream EOF');
      assert.deepEqual(Buffer.concat(chunks), expected);
    }
    const wait = child.wait();
    consumed = true;
    assert.throws(() => child.tryRead(1, 2), invalid);
    assert.equal(await wait, 0);
  } finally { if (!consumed) await child.close(); }

  // The child never reads stdin. Filling its pipe must eventually report
  // backpressure without blocking JS or preventing cancellation.
  const idle = await launch('setTimeout(() => {}, 15000)', false);
  try {
    const block = Buffer.alloc(65536);
    let written = 0;
    let blocked = false;
    for (let i = 0; i < 256; ++i) {
      const n = idle.tryWrite(block);
      assert(n >= 0 && n <= block.length);
      if (!n) { blocked = true; break; }
      written += n;
    }
    assert(written > 0 && blocked);
  } finally { await idle.close(); }

  if (process.platform === 'win32') {
    // The failed closer reservation leaves the console available for a retry.
    const retry = await launch('process.stdout.write("retry")', true);
    let waited = false;
    try {
      process.env.PRUV_TEST_NO_CLOSER = '1';
      await eventually(() => {
        try { retry.poll(); return false; }
        catch (e) { assert.match(e.message, /no closer/); return true; }
      }, 'no closer error');
      delete process.env.PRUV_TEST_NO_CLOSER;
      const chunks = [];
      await eventually(() => {
        const b = retry.tryRead(1, 4096);
        if (!b) return false;
        if (!b.length) return true;
        chunks.push(b);
        return false;
      }, 'retry did not drain');
      const wait = retry.wait();
      waited = true;
      const output = Buffer.concat(chunks).toString();
      assert.equal(await wait, 0, output);
      assert.match(output, /retry/);
    } finally {
      delete process.env.PRUV_TEST_NO_CLOSER;
      if (!waited) await retry.close();
    }

    // Leave output paused. Failing the Job request must not wait for a reader.
    const stuck = await launch(
      'process.stdout.write("z".repeat(2097152)); setTimeout(() => {}, 15000)', true);
    const pid = stuck.pid();
    process.env.PRUV_TEST_JOB_FAILURE = '1';
    try { await assert.rejects(stuck.close(), { message: 'Process close error: 6' }); }
    finally { delete process.env.PRUV_TEST_JOB_FAILURE; }
    assert.throws(() => stuck.wait(), invalid);
    await eventually(async () => !await m.isAlive(pid), 'leader survived fallback');

    // Submission succeeds even though the child no longer has a read end.
    // closeStdin can race the writer, but wait must not lose its error.
    const gone = await launch('process.exit(0)', false);
    let consumed = false;
    try {
      await eventually(() => gone.poll(), 'child did not exit');
      assert.equal(gone.tryWrite(Buffer.from('x')), 1);
      try { gone.closeStdin(); } catch (e) { assert(e instanceof Error); }
      const wait = gone.wait();
      consumed = true;
      await assert.rejects(wait, { message: 'Process wait error: 4' });
    } finally { if (!consumed) await gone.close(); }
  }

  // Only the consumer initiates OS reads. A second PTY must finish while
  // the first is full. Deliver the last bytes before consuming the handle.
  async function fastExit() {
    const size = require('node:path').join(dir, 'tty-size');
    const other = await launch(`
      const fs = require('node:fs');
      process.stdin.once('data', () => {
        process.stdin.pause();
        const check = setInterval(() => {
          const [cols, rows] = process.stdout.getWindowSize();
          if (cols !== 92 || rows !== 35) return;
          clearInterval(check);
          fs.writeFileSync(${JSON.stringify(size)}, cols + 'x' + rows);
          process.stdout.write('BEGIN' + 'z'.repeat(262144) + 'LAST', () => process.exit(23));
        }, 10);
      });
    `, true);
    let ended = false;
    try {
      assert(other.resize(92, 35));
      assert.equal(other.tryWrite(Buffer.from('go\r')), 3);
      if (process.platform === 'win32') {
        // The queued write must drain without disconnecting the console.
        other.closeStdin();
        assert.throws(() => other.tryWrite(Buffer.from('x')));
      }
      const pieces = [];
      await eventually(() => {
        for (let i = 0; i < 128; ++i) {
          const data = other.tryRead(1, 8192);
          if (data === null) return false;
          if (!data.length) return true;
          pieces.push(data);
        }
        return false;
      }, 'fast PTY did not reach EOF after resize', 1);
      assert.equal(fs.readFileSync(size, 'utf8'), '92x35');
      const output = Buffer.concat(pieces).toString();
      if (process.platform === 'win32') {
        // ConPTY may wrap lines and emit VT updates.
        assert(output.includes('BEGIN') && output.includes('LAST'));
      } else {
        assert(output.endsWith('BEGIN' + 'z'.repeat(262144) + 'LAST'));
      }
      const exit = other.wait();
      ended = true;
      assert.throws(() => other.wait(), invalid);
      assert.throws(() => other.tryRead(1, 1), invalid);
      assert.equal(await exit, 23);
    } finally { if (!ended) await other.close(); }
  }

  // A writer blocked in the terminal cannot reach the marker until the
  // host resumes. Submit one write at a time, including on nonblocking TTYs.
  const ready = require('node:path').join(dir, 'tty-ready');
  const done = require('node:path').join(dir, 'tty-done');
  const tty = await launch(`
    const fs = require('node:fs');
    if (!process.stdout.isTTY || process.env.TERM !== 'xterm-256color') process.exit(31);
    fs.writeFileSync(${JSON.stringify(ready)}, '1');
    const block = 'x'.repeat(16384);
    let count = 0;
    function flood() {
      if (count === 128) fs.writeFileSync(${JSON.stringify(done)}, '1');
      if (count++ < 256) process.stdout.write(block, flood);
      else setTimeout(() => {}, 15000);
    }
    flood();
  `, true);
  const pid = tty.pid();
  try {
    await eventually(() => fs.existsSync(ready), 'PTY was not a terminal');
    await fastExit();
    await new Promise(resolve => setTimeout(resolve, 100));
    assert(!fs.existsSync(done), 'PTY drained while paused');
    const start = performance.now();
    let total = 0, reads = 0, lastRead = 0, eof = false, marked = false;
    try {
      while (!marked) {
        const before = total;
        for (let i = 0; i < 128; ++i) {
          const buf = tty.tryRead(1, 65536);
          if (buf === null) break;
          if (!buf.length) { eof = true; break; }
          total += buf.length;
          reads++;
        }
        const elapsed = performance.now() - start;
        if (total !== before) lastRead = elapsed;
        assert(!eof, 'unexpected EOF while resuming PTY');
        // A 1 ms timer can cost a full Windows timer tick per ConPTY burst.
        // Yield to the event loop between bursts, backing off once idle.
        const active = process.platform === 'win32' && reads > 0 && elapsed - lastRead < 2;
        if (total !== before || !active) marked = fs.existsSync(done);
        if (marked) break;
        assert(elapsed < 3000, 'PTY did not resume');
        if (active) await new Promise(setImmediate);
        else await new Promise(resolve => setTimeout(resolve, 1));
      }
    } finally {
      if (process.platform === 'win32' || !marked) {
        console.log('PTY resume', JSON.stringify({ mode: process.argv[4], bytes: total, reads,
          lastReadMs: Math.round(lastRead), elapsedMs: Math.round(performance.now() - start), eof, marked }));
      }
    }
    assert(total > 0);
    if (process.platform !== 'win32') assert(total >= 1048576);
  } finally { await tty.close(); }
  assert.throws(() => tty.resize(90, 30), invalid);
  assert.throws(() => process.kill(pid, 0), { code: 'ESRCH' });

  // A hidden terminal keeps stdin across requests. The caller may stop
  // delivery on overflow or timeout, signal the owned group and still get
  // one exit result. Never signal a PID after reaping the leader.
  const leaf = require('node:path').join(dir, 'hidden-leaf');
  const hidden = await launch(`
    const fs = require('node:fs');
    const lines = require('node:readline').createInterface({ input: process.stdin, terminal: false });
    lines.on('line', line => {
      if (line === 'one') process.stdout.write('ACK1');
      if (line !== 'two') return;
      const child = require('node:child_process').spawn(process.execPath,
        ['-e', 'setTimeout(() => {}, 15000)'], { stdio: 'ignore' });
      child.once('spawn', () => {
        fs.writeFileSync(${JSON.stringify(leaf)}, String(child.pid));
        process.stdout.write('ACK2' + 'y'.repeat(2097152));
      });
    });
  `, true);
  let stopped = false;
  try {
    for (const [line, ack] of [['one', 'ACK1'], ['two', 'ACK2']]) {
      assert.equal(hidden.tryWrite(Buffer.from(line + '\r')), 4);
      let seen = '';
      await eventually(() => {
        const data = hidden.tryRead(1, 256);
        if (data) seen += data.toString();
        return seen.includes(ack);
      }, 'hidden PTY input stalled');
    }
    const leafPid = Number(fs.readFileSync(leaf, 'utf8'));
    assert(leafPid > 1 && await m.isAlive(leafPid));
    const root = hidden.pid();
    assert.equal(m.rawSignal(root, true, 9), 0);
    const exit = hidden.wait();
    stopped = true;
    assert.throws(() => hidden.close(), invalid);
    assert.equal(await exit, process.platform === 'win32' ? 1 : -9);
    await eventually(async () => !await m.isAlive(leafPid), 'hidden PTY descendant survived');
    if (process.platform !== 'win32') {
      await eventually(() => m.rawSignal(root, true, 0) === 1, 'hidden PTY group remained');
    }
  } finally { if (!stopped) await hidden.close(); }
}

async function detachedTree(dir) {
  const fs = require('node:fs');
  await assert.rejects(m.spawnDetached('', ''), /Process spawn error/);
  if (global.gc) {
    // Let the wrapper and the Promise that delivered it leave scope together.
    const lost = async () => (await m.spawnDetached(process.execPath, 'setTimeout(() => {}, 15000)')).pid();
    const id = await lost();
    await eventually(async () => {
      global.gc();
      return !await m.isAlive(id);
    }, 'unclosed Process survived finalization');
  }
  const finished = require('node:path').join(dir, 'piped');
  const piped = await m.spawnPiped(process.execPath, `
    process.stdin.resume().on('end', () => {
      const data = Buffer.alloc(4 * 1024 * 1024);
      process.stdout.write(data, () => process.stderr.write(data, () =>
        require('node:fs').writeFileSync(${JSON.stringify(finished)}, 'done')));
    });`);
  try {
    await eventually(() => piped.poll(), 'piped Process stalled');
    assert.equal(fs.readFileSync(finished, 'utf8'), 'done');
  } finally {
    await piped.close();
  }
  const ready = require('node:path').join(dir, 'ready');
  const term = require('node:path').join(dir, 'term');
  const leaf = `require('node:fs').writeFileSync(${JSON.stringify(ready)}, String(process.pid));
    setTimeout(() => {}, 15000)`;
  // Ignore TERM in the leader. The leaf takes TERM and is reaped by Node.
  const script = `process.on('SIGTERM', () => require('node:fs').writeFileSync(${JSON.stringify(term)}, 'term'));
    require('node:child_process').spawn(process.execPath, ['-e', ${JSON.stringify(leaf)}],
      { stdio: 'ignore', windowsHide: true });
    setTimeout(() => {}, 15000)`;
  const child = await m.spawnDetached(process.execPath, script);
  let poll;
  try {
    const pid = child.pid();
    assert(pid > 1);
    await eventually(() => fs.existsSync(ready) && fs.statSync(ready).size > 0, 'tree not ready');
    const leafPid = Number(fs.readFileSync(ready, 'utf8'));
    assert(leafPid > 1 && leafPid !== pid);
    assert.equal(child.poll(), false);
    assert.equal(await m.isAlive(leafPid), true);
    const id = await m.captureStartId(pid);
    assert.equal(typeof id, 'string');
    assert(id.length > 0);
    assert.equal(await m.captureStartId(pid), id);
    assert.equal(await m.terminateProcessTree(pid, id + '-stale', 0), null);
    assert.equal(await m.terminateProcessTree(pid, null, 0), null);
    assert.equal(await m.isAlive(pid), true);
    assert.equal(await m.waitGroupGone(pid, 0), false);
    assert.equal(fs.existsSync(term), false);
    // Reap the direct child on the event loop, even with only one libuv worker.
    let pollError;
    poll = setInterval(() => {
      try {
        if (child.poll()) clearInterval(poll);
      } catch (error) {
        pollError = error;
        clearInterval(poll);
      }
    }, 10);
    assert.equal(await m.terminateProcessTree(pid, id, 300), true);
    assert.ifError(pollError);
    if (process.platform !== 'win32') assert.equal(fs.readFileSync(term, 'utf8'), 'term');
    assert.equal(await m.waitGroupGone(pid, 0), true);
    // Windows drops the Job's active count before the leader's process handle is signaled.
    await eventually(() => child.poll(), 'leader not reaped after its group emptied');
    assert.equal(await m.isAlive(pid), false);
    assert.equal(await m.isAlive(leafPid), false);
    assert.equal(await m.captureStartId(pid), null);
  } finally {
    clearInterval(poll);
    await child.close();
  }
  assert.throws(() => child.pid());
  assert.throws(() => child.poll());
  assert.throws(() => child.close());

  const live = await m.spawnDetached(process.execPath, 'setTimeout(() => {}, 15000)');
  let pid;
  try {
    pid = live.pid();
    assert(pid > 1);
  } finally {
    const closing = live.close();
    assert.throws(() => live.pid());
    await closing;
  }
  assert.equal(await m.isAlive(pid), false);
}

async function storage(dir) {
  const fs = require('node:fs');
  const file = require('node:path').join(dir, 'bytes');
  const bytes = Buffer.from([0, 255, 128, 1]);
  const write = m.writeBytes(file, bytes);
  assert(write instanceof Promise);
  assert.equal(await write, bytes.length);
  assert.deepEqual(fs.readFileSync(file), bytes);
  fs.unlinkSync(file);
  assert.equal(m.writeNow(file, bytes), bytes.length);
  assert.deepEqual(fs.readFileSync(file), bytes);
  const failure = { code: 'GenericFailure', message: 'Pruv Err: 1' };
  await assert.rejects(m.writeBytes(dir, bytes), failure);
  assert.throws(() => m.writeNow(dir, bytes), failure);

  const db = process.argv[3];
  const args = ['sid', '[0,1,2]', '777', false, 3];
  if (process.argv[4] === 'direct') {
    const handle = m.openStore(db);
    const detail = fs.readFileSync(db + '.detail');
    assert.deepEqual(m.request(db, ...args), detail);
    assert.deepEqual(m.heldRequest(handle, ...args), detail);
    assert.equal(m.closeStore(handle), true);
    return;
  }
  const missing = { code: 'GenericFailure', message: 'handle creation failed' };
  await assert.rejects(m.asyncOpenStore(db + '.missing'), missing);
  assert.throws(() => m.openStore(db + '.missing'), missing);
  const handle = m.openStore(db);
  assert(!(handle instanceof Promise));
  const bad = [...args.slice(0, -1), -1];
  const requires = { ...invalid, message: /requires/ };
  await assert.rejects(m.asyncHeldRequest(handle, ...bad), requires);
  assert.throws(() => m.heldRequest(handle, ...bad), requires);
  for (const search of [false, true]) {
    args[3] = search;
    const request = m.asyncRequest(db, ...args);
    assert(request instanceof Promise);
    const response = await request;
    assert.deepEqual(response, fs.readFileSync(db + (search ? '.search' : '.detail')));
    assert.deepEqual(m.request(db, ...args), response);
    assert.deepEqual(m.heldRequest(handle, ...args), response);
  }
  // The second read is still queued until the first task's JS completion callback.
  const reads = [m.asyncHeldRequest(handle, ...args), m.asyncHeldRequest(handle, ...args)];
  assert.throws(() => m.heldRequest(handle, ...args), /handle busy/);
  assert.throws(() => m.closeStore(handle), /handle busy/);
  const other = await m.asyncOpenStore(db);
  for (const response of await Promise.all(reads)) {
    assert.deepEqual(response, m.heldRequest(other, ...args));
  }
  assert.equal(m.closeStore(handle), true);
  const closed = { code: 'GenericFailure', message: 'handle closed' };
  assert.throws(() => m.heldRequest(handle, ...args), closed);
  assert.throws(() => m.closeStore(handle), closed);
  await assert.rejects(m.asyncCloseStore(handle), closed);
  const beforeClose = m.asyncHeldRequest(other, ...args);
  const closing = m.asyncCloseStore(other);
  assert.throws(() => m.heldRequest(other, ...args), /handle busy/);
  await beforeClose;
  assert.equal(await closing, true);
  assert.throws(() => m.heldRequest(other, ...args), closed);
  const taken = m.openStore(db);
  // Conversion fails before the take. The checked call owns the value on failure.
  assert.throws(() => m.checkedClose(taken, 1.5), invalid);
  assert.throws(() => m.checkedClose(taken, 0), requires);
  assert.throws(() => m.closeStore(taken), closed);
}

async function commands() {
  const fs = require('node:fs');
  const path = require('node:path');
  const dir = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'pruv-queue-'));
  const log = path.join(dir, 'order');
  const run = (script, ...opts) => m.runCommand(process.execPath, ['-e', script], ...opts);
  try {
    await storage(dir);
    assert.equal(m.queueProbe(), true);
    assert.deepEqual(await m.asyncPoint(point), point);
    const unit = m.asyncUnit();
    assert(unit instanceof Promise);
    assert.equal(await unit, undefined);
    const values = await Promise.allSettled([m.serialValue(-1), m.serialValue(-2), m.serialValue(7)]);
    assert.deepEqual(values.map(v => v.status), ['rejected', 'rejected', 'fulfilled']);
    assert.match(values[0].reason.message, /Pruv Err/);
    assert.equal(values[1].reason.code, 'InvalidArg');
    assert.equal(values[2].value, 7);
    const data = Buffer.from('hello');
    const digest = m.snapshot(data);
    assert(digest instanceof Promise);
    data.fill(0);
    assert.deepEqual(await digest, m.digest(Buffer.from('hello')));
    assert.equal(await m.queuedByte(...moving()), 1);
    assert.throws(() => m.queuedByte(shared, { x: 0 }), invalid);

    const jobs = Array.from({ length: 6 }, (_, i) => {
      const p = run(`const mark = s => require("node:fs").appendFileSync(${JSON.stringify(log)}, s);
        mark("+${i}"); setTimeout(()=>{mark("-${i}"); process.stdout.write(process.env.LC_ALL)}, ${i ? 0 : 200})`,
        undefined, i ? 'C.UTF-8' : undefined);
      assert(p instanceof Promise);
      return p;
    });
    let finished = false;
    jobs.at(-1).then(() => { finished = true; });
    const independent = m.serialValue(8);
    await new Promise(resolve => setTimeout(resolve, 20));
    assert(!fs.existsSync(log) || !fs.readFileSync(log, 'utf8').includes('-0'));
    assert.equal(await independent, 8);
    assert.equal(finished, false);
    assert.deepEqual(await Promise.all(jobs), ['C', ...Array(5).fill('C.UTF-8')]);
    assert.equal(fs.readFileSync(log, 'utf8'), '+0-0+1-1+2-2+3-3+4-4+5-5');
    assert.equal(await m.runCommand(path.join(dir, 'missing'), []), null);
    assert.equal(await run('process.exit(3)'), null);
    assert.equal(await run('process.stdout.write("ok")', 0), null);
    assert.equal(await run('process.stdout.write("ok")'), 'ok');
    assert.equal((await run('process.stderr.write(Buffer.alloc(1048576)); process.stdout.write(Buffer.alloc(2097152))')).length, 2097152);
    assert.equal(await run('process.stderr.write(Buffer.alloc(2097152, 255))'), null);
    assert.equal(await run('process.stderr.write(Buffer.alloc(2097153, 255))'), null);
    await immediateTree();
    await interactive(dir);
    await detachedTree(dir);
    const pidfile = path.join(dir, 'pid');
    // unref lets the leader exit. On Windows, detach the leaf from libuv's
    // kill-on-close Job so it can still write through the inherited pipe.
    const inherited = `const leaf = require('node:child_process').spawn(process.execPath,
      ['-e', 'setTimeout(()=>process.stdout.write("B"), 200)'],
      {stdio: ['ignore', 'inherit', 'inherit'], windowsHide: true, detached: process.platform === 'win32'});
      require('node:fs').writeFileSync(${JSON.stringify(pidfile)}, String(leaf.pid));
      leaf.unref();
      process.stdout.write('A');`;
    // The deadline only bounds a hang: a timeout after the leader exits returns the
    // prefix 'A', and a slow Windows runner can spend seconds starting the leaf.
    assert.equal(await run(inherited, 20000), 'AB');
    const holder = Number(fs.readFileSync(pidfile, 'utf8'));
    assert(holder > 1);
    await eventually(async () => !await m.isAlive(holder), 'short-lived leaf did not exit');
    fs.unlinkSync(pidfile);
    const hold = `require("node:fs").writeFileSync(${JSON.stringify(pidfile)}, String(process.pid));
      setTimeout(()=>{}, 20000);`;
    for (const flood of [false, true]) {
      const start = Date.now();
      const code = hold + (flood ? 'process.stdout.write(Buffer.alloc(2097153));' : '');
      const result = flood ? run(code, 12000) : run(code);
      assert.equal(await result, null);
      const ms = Date.now() - start;
      assert(flood ? ms < 10000 : ms >= 2900 && ms < 9000, String(ms));
      const pid = Number(fs.readFileSync(pidfile, 'utf8'));
      assert.throws(() => process.kill(pid, 0), { code: 'ESRCH' });
      fs.unlinkSync(pidfile);

      // The leader remains alive while the leaf holds or floods the pipe.
      // Killing only the direct child would leave the leaf running.
      const leaf = hold + (flood ? 'process.stdout.write(Buffer.alloc(2097153));' : '');
      const orphan = `require('node:child_process').spawn(process.execPath,
        ['-e', ${JSON.stringify(leaf)}], {cwd: require('node:os').tmpdir(),
        stdio: ['ignore', 'inherit', 'inherit'], windowsHide: true})`;
      const started = Date.now();
      assert.equal(await run(orphan, flood ? 10000 : 1500), null);
      assert(Date.now() - started < (flood ? 9000 : 6000));
      const leafPid = Number(fs.readFileSync(pidfile, 'utf8'));
      assert(leafPid > 1);
      await eventually(async () => !await m.isAlive(leafPid), 'pipe holder survived proc_run');
      fs.unlinkSync(pidfile);
    }
    assert.equal(await run('process.stdout.write("after")'), 'after');
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
// A pending Promise alone cannot keep Node alive when the queue stalls.
const watchdog = setTimeout(() => { throw Error('command queue stalled'); }, 45000);
commands().catch(e => { console.error(e); process.exitCode = 1; }).finally(() => clearTimeout(watchdog));
