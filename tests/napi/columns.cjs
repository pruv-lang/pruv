const assert = require('node:assert/strict')
const api = require(process.argv[2])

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
  for (const s of ['hi', 'a'.repeat(65536), '한'.repeat(65536)]) assert.equal(api.echo(s), s)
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
