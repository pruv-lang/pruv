const assert = require('node:assert/strict');
const m = require(process.argv[2]);
const invalid = { code: 'InvalidArg' };
assert.equal(m.run(3), 12);
assert.equal(m.read({ n: 42 }), 42);
const point = { leftX: -2147483648, right: 4294967295, scale: 0.75, active: true };
assert.deepEqual(m.echoPoint(point), point);
assert.throws(() => m.echoPoint({ ...point, right: -1 }), invalid);
assert.throws(() => m.echoPoint({ ...point, leftX: 2147483648 }), invalid);
assert.equal(m.maybeValue(null), null);
assert.equal(m.maybeValue(undefined), null);
assert.equal(m.maybeValue(-42), -42);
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

assert.equal(m.lookup({}), 0);
assert.equal(m.lookup({ 한글: '🌳', '': '', 'a b': 'x' }), 3);
assert.throws(() => m.lookup({ bad: 3 }), /String/);
