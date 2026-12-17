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

async function check() {
  const item = { name: 'wanted', text: 'ok', skip: false }
  checkStringLimit()
  for (const n of [19, 20, 23, 24]) {
    assert.equal(api.isInline('x'.repeat(n)), n === 19)
    assert.equal(api.isInline('x'.repeat(n - 4) + '😀'), n === 19)
  }
  for (let n = 0; n <= 25; n++) {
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
  await checkCommandStrings()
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

check().catch(e => { console.error(e); process.exitCode = 1 })
