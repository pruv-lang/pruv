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
const tooMany = Array(1000001);
Object.defineProperty(tooMany, 0, { get() { throw Error('read before requires'); } });
assert.throws(() => m.totalBytes(tooMany), { ...invalid, message: /requires/ });
const badGetter = Error('bad getter');
const throwing = ['ok', ''];
Object.defineProperty(throwing, 1, { get() { throw badGetter; } });
assert.throws(() => m.totalBytes(throwing), e => e === badGetter);
