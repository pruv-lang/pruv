const assert = require('node:assert/strict')
const api = require(process.argv[2])

async function checkCommandStrings() {
  const command = expr => [process.execPath, ['-e', `process.stdout.write(${expr})`]]
  const small = command('"ok"')
  assert.equal(await api.execSerial(api.newSession(), ...small), 'ok')
  assert.equal(await api.execCancel(new AbortController().signal, ...small), 'ok')
  assert.equal(await api.execMixed(...small), 'ok')
  assert.equal(await api.ordinary(7), 7)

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
  const failed = api.execFile('', [])
  const conversion = api.execFile(...command('"fail-conversion"'))
  const next = api.execFile(...small)
  await assert.rejects(failed, /requires violated/)
  await assert.rejects(conversion, /injected command conversion failure/)
  assert.equal(await next, 'ok')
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
  // The ASCII prefix forces a copy. The slot is available before the next GC.
  const copied = api.execSync(...command('"a" + "é".repeat(1048575) + "a"'))
  const before = api.spareTakes()
  assert.equal(api.execSync(...other), 'B'.repeat(cap))
  assert.equal(api.spareTakes(), before + 1)
  assert.equal(copied, 'a' + 'é'.repeat(1048575) + 'a')
}

async function check() {
  const item = { name: 'wanted', text: 'ok', skip: false }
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
  const stale = new Float64Array(1)
  const later = [1]
  Object.defineProperty(later, 0, { get() {
    structuredClone(stale.buffer, { transfer: [stale.buffer] })
    return 1
  } })
  assert.throws(() => api.sample(stale, later))
  assert.throws(() => api.writeFirst(new Uint8Array(f.buffer), f))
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
    '😀é'.repeat(12000), wide + '\0😀é', 'a\0' + 'é'.repeat(32768),
  ]) assert.equal(api.echo(s), s)
  await checkCommandStrings()
  const storage = new Float64Array([2.5])
  assert.equal(api.writeSnapshot(new Uint8Array(storage.buffer), storage), 2.5)
  assert.equal(new Uint8Array(storage.buffer)[0], 1)
  for (const label of ['plain', 'owned', 'external']) {
    const text = api[label + 'Text']
    const values = api[label + 'Values']([1.25])
    assert.equal(text('x', false), null)
    for (const s of ['한글', 'z'.repeat(65536)]) {
      assert.deepEqual(text(s, true), label === 'owned' ? Buffer.from(s) : s)
    }
    assert.deepEqual(values, label === 'owned' ? new Float64Array([1.25]) : [1.25])
  }
}

check().catch(e => { console.error(e); process.exitCode = 1 })
