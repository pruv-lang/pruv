const assert = require('node:assert/strict')
const { once } = require('node:events')
const { Worker, isMainThread, workerData } = require('node:worker_threads')
const api = require(process.argv[2])

async function checkSpawnFailure() {
  const before = api.releasedDeferred()
  const mode = isMainThread ? 'deferred' : 'worker'
  const exec = () => api.execCapped(process.execPath, ['-e', 'process.stdout.write("ok")'], 512)
  api.failNextSubmit()
  assert.throws(exec, { code: 'GenericFailure', message: `injected ${mode} spawn failure` })
  assert.equal(api.releasedDeferred(), before + Number(isMainThread))
  assert.equal(await exec(), 'ok', 'failed submission must release the lane')
}

async function checkBlockedDeadline() {
  // A sealed 4097-byte pipe always needs a second read after the 4 KiB frame.
  const before = api.loopReads()
  const pending = api.execShort(process.execPath, ['-e', 'process.stdout.write("x".repeat(4097))'])
  const blocked = process.platform === 'win32' ? 3250 : 600 // Longer than the execShort deadline (check.py).
  await new Promise(resolve => setTimeout(() => {
    const end = performance.now() + blocked
    while (performance.now() < end) {} // Deliberately delay the timer and poll phases.
    resolve()
  }, 1))
  assert.equal(await pending, 'x'.repeat(4097), 'a completed child must survive a blocked event loop')
  if (api.loopStarts()) {
    assert.ok(api.loopReads() >= before + 2)
    assert.equal(api.repeatedRead(), false, 'read at most once per pipe per drive')
  }
}

async function checkInheritedPipe() {
  if (process.platform !== 'darwin' && process.platform !== 'linux') return
  const starts = api.loopStarts()
  const run = delay => api.execShort('/bin/sh', ['-c', 'printf prefix; sleep 2 & ' + delay])
  assert.equal(await run('exit 0'), 'prefix')
  const late = run('sleep 0.45')
  await new Promise(resolve => setTimeout(() => {
    const end = performance.now() + 600
    while (performance.now() < end) {}
    resolve()
  }, 1))
  assert.equal(await late, null)
  assert.equal(api.captureError(), 7)
  assert.equal(api.loopStarts(), starts + (starts ? 2 : 0))
}

async function checkFlood() {
  if (process.platform === 'win32') return
  let ticks = 0
  const timer = setInterval(() => { ticks++ }, 5)
  try {
    // Discard stderr so a fast producer cannot exhaust the test host's heap.
    const starts = api.loopStarts()
    const reads = api.loopReads()
    assert.equal(await api.execFlood('/bin/sh', ['-c', 'exec yes >&2']), null)
    assert.equal(api.captureError(), 7)
    assert.equal(api.loopStarts(), starts + Number(isMainThread && starts > 0))
    if (starts) {
      assert.ok(api.loopReads() > reads)
      assert.equal(api.repeatedRead(), false, 'a busy pipe must yield between reads')
    }
    assert.ok(ticks > 0, 'continuous output must yield to JS timers')
  } finally {
    clearInterval(timer)
  }
}

async function workerCommands() {
  await checkFlood()
  await checkInheritedPipe()
  await checkBlockedDeadline()
  await checkSpawnFailure()
  await checkCommandCaps()
  const exec = code => api.execFile(process.execPath, ['-e', code])
  assert.equal(await exec('process.stdout.write("ok")'), 'ok')
  assert.equal(await exec('process.exit(1)'), null)
  assert.equal(api.loopStarts(), 0)
  // Worker results settle through the task's own promise. Failed
  // conversions must not stall the commands queued behind them.
  const settled = await Promise.allSettled([
    exec('process.stdout.write("fail-conversion")'),
    exec('process.stdout.write("throw-conversion")'),
    exec('process.stdout.write("ok")'),
  ])
  assert.match(settled[0].reason.message, /injected command conversion failure/)
  assert.match(settled[1].reason.message, /pending command exception/)
  assert.equal(settled[2].value, 'ok')
  await assert.rejects(api.execFile('', []), { code: 'InvalidArg', message: /requires violated/ })
  try {
    await exec(`
      require('node:net').connect(${workerData.port}, '127.0.0.1')
      setTimeout(() => process.exit(1), 5000).unref()
    `)
  } finally {
    // Termination can discard the queued error even when the command settled.
    Atomics.store(workerData.settled, 0, 1)
  }
  assert.fail('command completed before worker termination')
}

async function checkWorkerCommands() {
  const server = require('node:net').createServer()
  let worker
  try {
    server.listen(0, '127.0.0.1')
    await once(server, 'listening')
    const settled = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT))
    worker = new Worker(__filename, {
      argv: [process.argv[2]], execArgv: [], workerData: { port: server.address().port, settled },
    })
    // The connection proves that the child is running. Release it on EOF
    // only after requesting teardown of the worker's N-API environment.
    const exited = once(worker, 'exit')
    const [socket] = await Promise.race([
      once(server, 'connection'),
      exited.then(([code]) => assert.fail(`early worker exit ${code}`)),
    ])
    const stopped = worker.terminate()
    socket.end()
    const [[code]] = await Promise.all([exited, stopped])
    assert.equal(Atomics.load(settled, 0), 0, 'worker command settled before termination')
    assert.equal(code, 1)
  } finally {
    server.close()
    if (worker && worker.threadId !== -1) await worker.terminate()
  }
}

async function checkCommandCaps() {
  const threshold = 128 * 1024
  const max = 2 ** 21
  // Compact Latin-1 is copied on both hosts, so each eligible result
  // returns its allocation before the next call, independent of GC timing.
  const args = (n, cap) => [process.execPath, ['-e',
    `process.stdout.write("é".repeat(${n >> 1}) + "x".repeat(${n % 2}))`], cap]
  const expected = n => 'é'.repeat(n >> 1) + 'x'.repeat(n % 2)
  for (const cap of [threshold - 1, threshold, threshold + 1, 384 * 1024, max + 1]) {
    const eligible = cap > threshold && cap <= max
    const before = api.spareTakes()
    const held = api.execCappedSync(...args(cap, cap))
    assert.equal(api.lastRecyclable(), eligible, `sync cap ${cap}`)
    assert.equal(api.spareTakes(), before, 'different caps cannot share storage')
    const pending = api.execCapped(...args(cap, cap))
    assert.ok(pending instanceof Promise)
    assert.equal(await pending, expected(cap))
    assert.equal(api.lastRecyclable(), eligible, `async cap ${cap}`)
    assert.equal(api.spareTakes(), before + Number(eligible))
    assert.equal(api.execCappedSync(...args(cap, cap)), expected(cap))
    assert.equal(api.spareTakes(), before + 2 * Number(eligible))
    assert.equal(held, expected(cap))
  }
  // Neither a short result nor an error should supply a spare.
  const cap = 512 * 1024
  const before = api.spareTakes()
  assert.equal(await api.execCapped(...args(threshold + 1, cap)), expected(threshold + 1))
  assert.equal(api.lastRecyclable(), false)
  const overflow = { code: 'GenericFailure', message: /Pruv Err: 8/ }
  assert.throws(() => api.execCappedSync(...args(cap + 1, cap)), overflow)
  await assert.rejects(api.execCapped(...args(cap + 1, cap)), overflow)
  assert.equal(await api.execCapped(...args(cap, cap)), expected(cap))
  assert.equal(api.spareTakes(), before)
}

function checkRunningTeardown() {
  // Only the grandchild owns this connection. Its first stdout byte wakes the
  // reactor, where the fixture invokes cleanup while both processes are live.
  const grandchild = `
    const socket = require('node:net').connect(Number(process.argv[1]), '127.0.0.1',
      () => process.stdout.write('ready'))
    setTimeout(() => process.exit(2), 10000)
  `
  const launcher = `
    require('node:child_process').spawn(process.execPath, ['-e', ${JSON.stringify(grandchild)}, process.argv[1]],
      { stdio: ['ignore', 1, 2] })
    setTimeout(() => process.exit(2), 10000)
  `
  const host = `
    const api = require(process.argv[1])
    process.exitCode = 1
    const server = require('node:net').createServer(socket => {
      server.close()
      socket.on('close', () => { process.exitCode = 0 })
      socket.resume()
    })
    server.listen(0, '127.0.0.1', () => {
      api.stopRunning()
      api.execFile(process.execPath, ['-e', ${JSON.stringify(launcher)}, String(server.address().port)])
    })
  `
  const child = require('node:child_process').spawnSync(process.execPath,
    ['-e', host, process.argv[2]], { timeout: 5000 })
  assert.equal(child.status, 0, String(child.stderr))
}

async function checkReadiness() {
  const exec = code => api.execShort(process.execPath, ['-e', code])
  const abort = new AbortController()
  abort.abort()
  await assert.rejects(api.execCancel(new AbortController().signal, process.execPath,
    ['-e', 'process.exit(1)'], abort.signal), { name: 'AbortError' })
  assert.equal(api.loopStarts(), 0)
  const order = []
  const values = await Promise.all([
    exec('setTimeout(() => process.stdout.write(Buffer.from([97,0,255])), 20)').then(v => { order.push(1); return v }),
    exec('process.stdout.write("ok")').then(v => { order.push(2); return v }),
  ])
  assert.deepEqual(values, ['a\0�', 'ok'])
  assert.deepEqual(order, [1, 2])
  for (const stream of ['stdout', 'stderr']) {
    assert.equal(await exec('process.' + stream + '.write("x".repeat(8193))'), null)
  }
  assert.equal(await exec('setTimeout(() => {}, 5000)'), null)
  assert.equal(await exec('process.stdout.write("ok")'), 'ok')
  if (process.platform === 'darwin' || api.pidfdAvailable()) assert.equal(api.loopStarts(), 6)
  await checkBlockedDeadline()
  if (api.loopStarts()) {
    assert.equal(api.loopStarts(), 7)
    api.failPoll()
    assert.equal(await exec('setTimeout(() => {}, 5000)'), null)
    assert.equal(api.captureError(), 5)
    const starts = api.loopStarts()
    api.failScope()
    const pending = Promise.allSettled([
      exec('process.stdout.write("ok")'), exec('process.stdout.write("next")'),
    ])
    assert.equal(api.loopStarts(), starts + 1, 'the second call must still be queued')
    const [failed, next] = await pending
    assert.equal(api.loopStarts(), starts + 2)
    assert.equal(failed.status, 'rejected')
    assert.equal(next.value, 'next', 'settle failure must advance the command lane')
    api.failHandles()
    const [rejected, following] = await Promise.allSettled([
      exec('process.stdout.write("ok")'), exec('process.stdout.write("after")'),
    ])
    assert.equal(rejected.status, 'rejected')
    assert.equal(following.value, 'after')
    await checkFlood()
    await checkInheritedPipe()
    const before = api.loopStarts()
    const boundary = '"x".repeat(4095) + "😀" + "x".repeat(65532) + "😀"'
    assert.equal(await api.execForward(process.execPath, ['-e', 'process.stdout.write(' + boundary + ')']),
      'x'.repeat(4095) + '😀' + 'x'.repeat(65532) + '😀')
    assert.equal(api.loopStarts(), before + 1)
    if (process.platform === 'linux' || process.platform === 'darwin') {
      const count = api.checkedHandles()
      const expected = 'x'.repeat(1 << 20)
      for (let i = 0; i < 4; i++) {
        const [a, b] = await Promise.all([
          exec('process.stdout.write("x".repeat(8193)); setTimeout(() => {}, 5000)'),
          api.execFile(process.execPath, ['-e', 'process.stdout.write("x".repeat(1 << 20))']),
        ])
        assert.equal(a, null)
        assert.equal(b, expected)
      }
      assert.ok(api.checkedHandles() > count)
      assert.equal(api.staleCount(), 0, 'poll handles must close before their fds')
    }
    checkRunningTeardown()
    const child = require('node:child_process').spawnSync(process.execPath, ['-e', `
      const api = require(process.argv[1])
      api.stopEarly()
      api.execShort(process.execPath, ['-e', 'process.exit(1)'])
      process.on('beforeExit', () => {
        if (api.loopStarts() !== 1 || api.loopPolled()) process.exitCode = 1
      })
    `, process.argv[2]], { timeout: 5000 })
    assert.equal(child.status, 0, String(child.stderr))
  }
}

async function checkCommandStrings() {
  const command = expr => [process.execPath, ['-e', `process.stdout.write(${expr})`]]
  const small = command('"ok"')
  assert.equal(await api.execSerial(api.newSession(), ...small), 'ok')
  assert.equal(await api.execCancel(new AbortController().signal, ...small), 'ok')
  assert.equal(await api.execMixed(...small), 'ok')
  assert.equal(api.mixedStarted(), api.loopStarts() > 0)
  assert.equal(await api.ordinary(7), 7)
  assert.equal(await api.execFile(process.execPath, ['-e', 'process.exit(1)']), null)

  const cap = 2 ** 21
  const other = command('"B".repeat(2097152)')
  // The first result must be collectible without another event-loop turn.
  // Keep the await in a separate function so its local is no longer live.
  const first = async () => {
    const text = await api.execFile(...command('"x\\0".repeat(786432)'))
    assert.equal(text, 'x\0'.repeat(786432))
  }
  await first()
  global.gc()
  const takes = api.spareTakes()
  assert.equal(await api.execFile(...other), 'B'.repeat(cap))
  assert.equal(api.spareTakes(), takes + 1)
  const rejects = (promise, code, message) => assert.rejects(promise, error => {
    assert.ok(error instanceof Error)
    assert.equal(error.code, code)
    assert.match(error.message, message)
    return true
  })
  const failed = rejects(api.execFile('', []), 'InvalidArg', /requires violated/)
  const conversion = rejects(api.execFile(...command('"fail-conversion"')),
    'GenericFailure', /injected command conversion failure/)
  const pending = rejects(api.execFile(...command('"throw-conversion"')),
    'InjectedException', /pending command exception/)
  const next = api.execFile(...small)
  const results = await Promise.all([failed, conversion, pending, next])
  assert.equal(results[3], 'ok')
  // Both commands fill the 2 MiB slot. The expanding one must release
  // its original bytes immediately. The next one can keep them in JS.
  const wide = api.execSync(...command('"a😀".repeat(419430) + "aa"'))
  const afterWide = api.spareTakes()
  const mixed = api.execSync(...command('"a한".repeat(524288)'))
  assert.equal(api.spareTakes(), afterWide + 1)
  const afterMixed = api.spareTakes()
  const copiedMixed = api.lastCopied()
  assert.equal(api.execSync(...other), 'B'.repeat(cap))
  assert.equal(api.spareTakes(), afterMixed + Number(copiedMixed))
  assert.equal(wide, 'a😀'.repeat(419430) + 'aa')
  assert.equal(mixed, 'a한'.repeat(524288))
  for (const [expr, expected] of [
    ['"A".repeat(2097152)', 'A'.repeat(cap)],
    ['"한".repeat(699050) + "é"', '한'.repeat(699050) + 'é'],
  ]) {
    let held = api.execSync(...command(expr))
    assert.equal(held, expected)
    for (let i = 0; i < 3; i++) {
      assert.equal(await api.execFile(...other), 'B'.repeat(cap))
      assert.equal(held, expected)
    }
    held = null
    await new Promise(resolve => setImmediate(resolve))
    global.gc()
    const before = api.spareTakes()
    assert.equal(await api.execFile(...other), 'B'.repeat(cap))
    assert.equal(api.spareTakes(), before + 1)
  }
  // Compact Latin-1 uses the copying path. The slot is available before the next GC.
  const copied = api.execSync(...command('"a" + "é".repeat(1048575) + "a"'))
  const before = api.spareTakes()
  assert.equal(api.execSync(...other), 'B'.repeat(cap))
  assert.equal(api.spareTakes(), before + 1)
  assert.equal(copied, 'a' + 'é'.repeat(1048575) + 'a')
}

function checkStringLimit() {
  assert.equal(api.maxStringUnits(), require('node:buffer').constants.MAX_STRING_LENGTH)
  assert.throws(() => api.oversized(2 ** 31 - 1), { code: 'GenericFailure' })
  assert.throws(() => api.oversized(2 ** 31), { code: 'InvalidArg' })
  // Only externalText has a reduced limit. Cover Latin-1, in-place UTF-16
  // and expanding UTF-16, counting surrogate pairs as two code units.
  for (const s of ['a'.repeat(65536), 'a한'.repeat(32768), 'a😀'.repeat(21845) + 'a']) {
    assert.equal(s.length, 65536)
    assert.equal(api.externalText(s, true), s)
    assert.throws(() => api.externalText(s + 'a', true), {
      code: 'GenericFailure',
      message: 'Failed to convert rust `&str` into napi `string`',
    })
    assert.equal(api.externalText(s + 'a', false), null)
  }
}

// R-7-9k: strings cross as their UTF-16 code units, unchanged.
function digest(units) {
  let h = 0n
  for (const u of units) h = (h * 65537n + BigInt(u)) % 1000000007n
  return Number(h)
}
const codes = s => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i))

function feed(s, k) {
  const f = api.feedBegin()
  for (let i = 0; i < s.length; i += k) assert.equal(api.feedPush(f, s.slice(i, i + k)), true)
  return f
}

function checkUnits() {
  const big = 'ab\n한'.repeat(1 << 18) // 2^20 units
  const cons = ['x', '😀', '\n'].reduce((a, b) => a + b.repeat(3000), '')
  const samples = ['', 'ascii', '한글\n', '\ud800', 'a\udc00b', '😀\n😀', big.slice(7, 70000), cons, big]
  for (const s of samples) {
    assert.equal(api.unitsDigest(s), digest(codes(s)), `digest of ${s.length} units`)
    assert.equal(api.unitsDigest(new Uint16Array(codes(s))), digest(codes(s)))
  }
  assert.equal(api.unitAt('\ud83d', 0), 0xd83d)
  assert.equal(api.unitAt('😀', 1), 0xde00)
  assert.equal(api.unitsDigest([65, 0xd800]), digest([65, 0xd800]))
  assert.throws(() => api.unitsDigest([65536]))
  assert.throws(() => api.unitsDigest({}), { code: 'InvalidArg' })
  assert.throws(() => api.unitsDigest(new Uint8Array(2)), { code: 'InvalidArg' })
  // A Uint16Array stays borrowed in place, including its byte offset.
  const backing = new Uint16Array([9, 8, 7])
  assert.equal(api.unitAt(backing.subarray(1), 0), 8)
  assert.equal(api.unitsPair('a', 'xyz'), 97 * 65536 + 122)
  assert.equal(api.unitsPair('a', [1, 2]), 97 * 65536 + 2)
  // A later argument's getter may re-enter a Units entry: each string keeps its own copy.
  const reentrant = [1, 2]
  Object.defineProperty(reentrant, 1, { get: () => { assert.equal(api.unitsDigest('zz'), digest(codes('zz'))); return 2 } })
  assert.equal(api.unitsPair('ab', reentrant), 97 * 65536 + 2)
  // A failed later conversion still releases the string copy; boxed strings are not strings.
  assert.throws(() => api.unitsPair('a', {}), { code: 'InvalidArg' })
  assert.throws(() => api.unitsDigest(new String('x')), { code: 'InvalidArg' })
  assert.equal(api.unitsPair('a', 'b'), 97 * 65536 + 98)
  // The scratch buffer is kept up to 1 MiB; a larger copy is freed on return.
  api.unitsDigest('k'.repeat(1000))
  assert.ok(api.unitsKept() >= 1001 && api.unitsKept() <= 1 << 19)
  api.unitsDigest(big)
  assert.ok(api.unitsKept() <= 1 << 19)
  // Pushing pieces (cutting surrogate pairs too) matches the one-shot digest.
  for (const s of [cons, big.slice(3, 9000), '😀'.repeat(50)]) {
    for (const k of [1, 2, 13, 4096, 1 + Math.floor(Math.random() * 97)]) {
      const f = feed(s, k)
      assert.equal(api.feedLines(f), codes(s).filter(u => u === 10).length)
      assert.equal(api.feedFinish(f), api.unitsDigest(s), `feed k=${k}`)
      assert.throws(() => api.feedPush(f, 'x'), /state consumed/)
    }
  }
}

async function check() {
  const item = { name: 'wanted', text: 'ok', skip: false }
  checkStringLimit()
  for (const n of [59, 60, 63, 64]) {
    assert.equal(api.isInline('x'.repeat(n)), n === 59)
    assert.equal(api.isInline('x'.repeat(n - 4) + '😀'), n === 59)
  }
  for (let n = 0; n <= 65; n++) {
    for (const suffix of ['', '\0', 'é', '한', '😀', '\ud800', '\udc00']) {
      const text = 'x'.repeat(n) + suffix
      const expected = Buffer.from(text).toString()
      assert.equal(api.echo(text), expected)
      let names = 0, texts = 0
      assert.equal(api.choose([{
        get name() { names++; return text },
        get text() { texts++; return text },
        skip: false,
      }]), expected)
      assert.equal(names, 1)
      assert.equal(texts, 1)
    }
  }
  assert.throws(() => api.echo({ toString() { return 'wrong' } }))
  const unused = new Proxy({}, { get() { throw new Error('unused row') } })
  assert.equal(api.choose([item, unused]), 'ok')
  assert.equal(api.itemCount([unused]), 1)
  assert.equal(api.choose([]), '')
  assert.equal(api.choose([{ ...item, name: 'default' }]), 'ok')
  assert.equal(api.choose([{ ...item, skip: true, get text() { throw Error() } }]), '')
  assert.equal(api.choose([{ ...item, name: 'other', get text() { throw Error() } }, item]), 'ok')
  let reads = 0
  const list = [item]
  Object.defineProperty(list, 0, { get() { reads++; return item } })
  assert.equal(api.choose(list), 'ok')
  assert.equal(reads, 1)
  const other = { ...item, name: 'other', get text() { throw Error() } }
  const longer = [other, other, other]
  Object.defineProperty(longer, 3, { get() { reads++; return item } })
  assert.equal(api.choose(longer), 'ok')
  assert.equal(reads, 2)
  let fields = 0
  assert.ok(api.repeatRead([{ ...item, get text() { fields++; return 'ok' } }]))
  assert.equal(fields, 1)
  assert.equal(api.compareText([item]), true)
  assert.equal(api.compareText([{ ...item, text: 'okay' }]), false)
  let names = 0
  const changing = [{ ...item, get name() { return ++names === 1 ? 'first' : '한'.repeat(8) } }]
  assert.equal(api.repeatName(changing), 'first')
  assert.equal(names, 1)
  assert.equal(api.repeatName(changing), '한'.repeat(8))
  assert.equal(names, 2)
  for (const call of [api.checkedCount, api.calledCount, api.forwardCount, api.wholeRow]) assert.throws(() => call([{}]))
  assert.throws(() => api.choose([{ ...item, text: 1 }]))
  assert.deepEqual(api.keepItems([item]), [item])
  assert.throws(() => api.queuedCount([{}]))
  assert.equal(await api.queuedCount([item]), 1)

  const f = new Float64Array([3, 5]).subarray(1)
  const i = new BigInt64Array([7n, -2n]).subarray(1)
  assert.equal(api.readColumn(f), 5)
  assert.equal(api.sample(f, i), -2)
  assert.equal(api.sample([5], [-2]), -2)
  assert.equal(api.sample(f, new BigInt64Array()), -1)
  assert.throws(() => api.sample(f, [1.5]))
  assert.throws(() => api.sample(f, new BigInt64Array([2n ** 53n])))
  assert.throws(() => api.sample(f, new Int32Array([1])))
  assert.throws(() => api.readColumn(new Float64Array(new SharedArrayBuffer(8))))
  const readsInOrder = []
  const numbers = [1, 2, 3]
  for (let i = 0; i < 3; i++) Object.defineProperty(numbers, i, { get() {
    readsInOrder.push(i)
    return i === 1 ? 0.5 : i
  } })
  assert.throws(() => api.sample([], numbers))
  assert.deepEqual(readsInOrder, [0, 1])
  for (const n of [NaN, Infinity, -Infinity, 2 ** 53, -(2 ** 53), '1', null, undefined]) {
    assert.throws(() => api.sample([], [n]))
  }
  const stale = new Float64Array(1)
  const later = [1]
  Object.defineProperty(later, 0, { get() {
    structuredClone(stale.buffer, { transfer: [stale.buffer] })
    return 1
  } })
  assert.throws(() => api.sample(stale, later))
  assert.throws(() => api.writeFirst(new Uint8Array(f.buffer), f))
  const filled = new Float64Array(3)
  assert.equal(api.fillColumn(filled, [1, 2]), 2)
  assert.deepEqual([...filled], [2, 4, 0])
  assert.throws(() => api.fillColumn([0, 0], [1]))
  assert.throws(() => api.fillColumn(filled, filled.subarray(1)))
  const u = new Uint32Array([0xffffffff])
  assert.equal(api.widths(u, new Int32Array([-1]), new BigUint64Array([1n]), new BigUint64Array()), u[0])
  assert.throws(() => api.widths([-1], [], [], []))
  assert.throws(() => api.widths(u, [], new BigUint64Array([2n ** 53n]), []))
  const batch = api.batch(f, true)
  assert.ok(batch.values instanceof Float64Array)
  assert.equal(api.batch([], false), null)
  const promise = api.queued(f)
  f[0] = 99
  assert.equal(batch.values[0], 5)
  assert.equal(await promise, 5)
  await assert.rejects(api.queued(f, AbortSignal.abort()), { name: 'AbortError' })
  const wide = '한'.repeat(21845) // 65535 bytes, one spare byte per scalar
  for (const s of [
    'hi', 'a'.repeat(65536), '한'.repeat(65536), 'a' + wide,
    wide, wide + 'a', wide + 'aa', wide + 'a'.repeat(21845), wide + 'a'.repeat(21846),
    'a한'.repeat(16384), 'a😀é한'.repeat(6554), '한xy😀한'.repeat(6000),
    'a'.repeat(21845) + wide, 'x'.repeat(65536) + '한',
    'a😀'.repeat(14000), 'a😀한b'.repeat(8192), '한a'.repeat(16384) + 'x',
    '😀é'.repeat(12000), wide + '\0😀é', 'a\0' + 'é'.repeat(32768),
  ]) assert.equal(api.echo(s), s)
  for (const [s, spare, expected] of [
    [wide, 0, 'copy'], ['a'.repeat(65536), 0, 'latin1'],
    ['é'.repeat(32768), 0, 'copy'], ['a'.repeat(65536) + '한', 0, 'copy'],
    ['a' + wide, 0, 'shorter'], ['!' + wide, 0, 'wide'], ['a😀é한'.repeat(6554), 0, 'in-place'],
    ['a😀'.repeat(14000), 0, 'wide'], ['a😀'.repeat(14000), 14000, 'in-place'],
    ['a한'.repeat(16384), 0, 'in-place'], ['한a'.repeat(16384) + 'x', 1, 'in-place'],
  ]) assert.equal(api.checkEncoding(s, spare, expected), s)
  await checkWorkerCommands()
  await checkSpawnFailure()
  await checkCommandCaps()
  await checkReadiness()
  await checkCommandStrings()
  checkUnits()
  const storage = new Float64Array([2.5])
  assert.equal(api.writeSnapshot(new Uint8Array(storage.buffer), storage), 2.5)
  assert.equal(new Uint8Array(storage.buffer)[0], 1)
  for (const label of ['plain', 'owned', 'external']) {
    const text = api[label + 'Text']
    const values = api[label + 'Values']([1.25])
    assert.equal(text('x', false), null)
    for (const s of ['한글', 'z'.repeat(65536), 'a한'.repeat(16384), 'a😀'.repeat(14000)]) {
      assert.deepEqual(text(s, true), label === 'owned' ? Buffer.from(s) : s)
    }
    assert.deepEqual(values, label === 'owned' ? new Float64Array([1.25]) : [1.25])
  }
}

if (!isMainThread) {
  workerCommands().catch(error => { setImmediate(() => { throw error }) })
  return
}
const watchdog = setTimeout(() => { throw Error('columns check stalled') }, 45000)
check().then(() => console.log('PASS columns'))
  .catch(e => { console.error(e); process.exitCode = 1 })
  .finally(() => clearTimeout(watchdog))
