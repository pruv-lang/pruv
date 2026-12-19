// Run in a fresh process so the first recyclable result owns the alarm.
const assert = require('node:assert/strict')
const { once } = require('node:events')
const { setTimeout: wait } = require('node:timers/promises')
const { Worker, isMainThread, parentPort, workerData } = require('node:worker_threads')
const api = require(process.argv[2])
const cap = 256 * 1024
const command = expression => [process.execPath, ['-e', 'process.stdout.write(' + expression + ')'], cap]
const copied = command('"é".repeat(131072)')
const wide = command('"a😀".repeat(52428) + "abcd"')

function state(armed, present) {
  assert.equal(api.spareArmed(), armed, 'alarm ownership')
  assert.equal(api.sparePresent(), present, 'raw spare slot')
}

async function worker() {
  // The UTF-16 expansion returns its original UTF-8 allocation early.
  assert.equal(await api.execCapped(...wide), 'a😀'.repeat(52428) + 'abcd')
  state(true, true)
  if (workerData) parentPort.on('message', () => {})
  parentPort.postMessage('ready')
}

async function withOwner(keepAlive, check) {
  const w = new Worker(__filename, { argv: [process.argv[2]], workerData: keepAlive, execArgv: [] })
  const exited = once(w, 'exit')
  try {
    assert.deepEqual(await Promise.race([once(w, 'message'), exited]), ['ready'])
    if (keepAlive) {
      state(true, true)
      await check()
      await w.terminate()
    } else {
      // An unreferenced timer cannot keep an otherwise idle worker alive.
      const timeout = setTimeout(() => { throw Error('worker held open by alarm') }, 3000)
      try { assert.deepEqual(await exited, [0]) } finally { clearTimeout(timeout) }
    }
    state(false, false)
  } finally {
    if (w.threadId !== -1) await w.terminate()
  }
}

async function cancelWide(duringRead) {
  // Before the first claim the shared slot would accept an early return.
  // Hold the writer open until cancellation, optionally with half still to send.
  const server = require('node:net').createServer()
  try {
    server.listen(0, '127.0.0.1')
    await once(server, 'listening')
    const delivery = new AbortController()
    const pending = api.execCancel(new AbortController().signal, process.execPath, ['-e', `
      const half = "a😀".repeat(209715) + "a"
      process.stdout.write(${duringRead ? 'half' : 'half + half'}, () => {
        require('node:net').connect(${server.address().port}, '127.0.0.1').on('end', () => {
          if (${duringRead}) process.stdout.write(half)
        })
      })
    `], delivery.signal)
    const [socket] = await Promise.race([once(server, 'connection'),
      pending.then(() => assert.fail('command completed before cancellation'))])
    delivery.abort()
    socket.end()
    await assert.rejects(pending, { name: 'AbortError' })
    assert.equal(api.expandedOutput(), true)
    state(false, false)
  } finally {
    server.close()
  }
}

async function main() {
  state(false, false)
  await cancelWide(true)
  await cancelWide(false)
  assert.equal(api.loopStarts(), 0, 'cooperative commands retain the cancellable task')
  api.failNextTimer()
  assert.equal(api.execCappedSync(...copied), 'é'.repeat(cap / 2))
  state(false, false)
  await withOwner(false)
  await withOwner(true, async () => {
    // Terminating the owner must also clear the shared slot refreshed by a peer.
    assert.equal(api.execCappedSync(...copied), 'é'.repeat(cap / 2))
    state(true, true)
  })
  await withOwner(true, async () => {
    await wait(2000)
    assert.equal(await api.execCapped(...copied), 'é'.repeat(cap / 2))
    await wait(3500)
    state(true, true) // The original deadline passed, but the refreshed slot is live.
    await wait(3000)
    state(false, false)
  })
  // A new owner on the main thread must expire a spare with no addon activity.
  assert.equal(api.execCappedSync(...copied), 'é'.repeat(cap / 2))
  state(true, true)
  await wait(6500)
  state(false, false)

  // A live external string cannot be recycled. Its late finalizer must
  // not refill an unowned slot. A copying host releases it immediately.
  // Block for more than one TTL to leave libuv's cached loop time stale.
  // The first tick after delivery must still leave a full wait for GC.
  const releases = api.spareReleases()
  let held = api.execCappedSync(process.execPath, ['-e',
    'setTimeout(() => process.stdout.write("x".repeat(262144)), 5100)'], cap)
  await wait(100)
  state(true, api.lastCopied())
  await wait(6500)
  state(false, false)
  assert.equal(held, 'x'.repeat(cap))
  held = null
  await new Promise(resolve => setImmediate(resolve))
  global.gc()
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(api.spareReleases(), releases + 1)
  state(false, false)
  console.log('PASS idle')
}

;(isMainThread ? main() : worker()).catch(error => { console.error(error); process.exitCode = 1 })
