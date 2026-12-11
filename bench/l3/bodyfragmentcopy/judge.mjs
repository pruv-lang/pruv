import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const SEED = 0x6a01b3f9;
const lines = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const bodyCopy = lines.slice(219, 223).join('\n');
assert.match(bodyCopy, /chunk\.copy\(this\.body, this\.bodyFill, at, at \+ take\)/);
const feedSource = lines.slice(202, 230).join('\n').replace('private feed(', 'function feed(');
assert.ok(feedSource.includes(bodyCopy));

function pure(source) {
  return new Function('chunk', 'at', source + '\nreturn [take, this.bodyFill, at];');
}
const reference = pure(bodyCopy);

function transfer(fn, test) {
  const host = { body: Buffer.from(test.body, 'hex'), bodyFill: test.fill };
  return [...fn.call(host, Buffer.from(test.chunk, 'hex'), test.read), host.body.toString('hex')].join('|');
}

const test = (name, body, fill, chunk, read, expected) => ({ name, body, fill, chunk, read, expected });
const fixed = [
  test('body shorter with offsets', '11223344', 2, 'a1b2c3d4ef', 1, '2|4|3|1122b2c3'),
  test('chunk shorter with offsets', '112233445566', 2, 'a1b2c3', 1, '2|4|3|1122b2c35566'),
  test('exact completion', '113355', 1, 'a1b2c3', 1, '2|3|3|11b2c3'),
  test('exhausted body', '1133', 2, 'a1b2c3', 1, '0|2|1|1133'),
  test('exhausted chunk', '1133', 1, 'ab', 1, '0|1|1|1133'),
  test('both empty', '', 0, '', 0, '0|0|0|'),
  test('one byte', '113355', 1, 'a1f5', 1, '1|2|2|11f555'),
];
for (const row of fixed) assert.equal(transfer(reference, row), row.expected, row.name);

for (const [name, from, to] of [
  ['wrong destination origin', 'this.body, this.bodyFill,', 'this.body, 0,'],
  ['wrong source origin', 'this.bodyFill, at, at + take', 'this.bodyFill, 0, take'],
  ['one-byte-short transfer', 'at + take);', 'at + Math.max(0, take - 1));'],
]) {
  assert.ok(bodyCopy.includes(from), name);
  const mutant = pure(bodyCopy.replace(from, to));
  const witness = fixed.find(row => transfer(mutant, row) !== row.expected);
  assert.ok(witness, name);
  console.log(`MUTANT ${name} killed by ${witness.name}`);
}

let state = SEED;
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}
const bytes = length => Buffer.from(Array.from({ length }, () => random(256))).toString('hex');
const seeded = Array.from({ length: 20_000 }, (_, i) => {
  const size = random(97);
  const chunkSize = random(97);
  return test(i, bytes(size), random(size + 1), bytes(chunkSize), random(chunkSize + 1));
});

const tests = [...fixed, ...seeded];
const packet = ({ body, fill, chunk, read }) => [body, fill, chunk, read].join('|');
const input = tests.map(packet).join('\n') + '\n';
const expected = tests.map(row => transfer(reference, row));

function run(runner, stdin) {
  const result = spawnSync(runner, { input: stdin, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trimEnd().split('\n');
}

function makeFeed(copy) {
  const source = copy ? feedSource.replace(bodyCopy, `
    const take = copy(this.body, this.bodyFill, chunk, at);
    this.bodyFill += take;
    at += take;
  `) : feedSource;
  return new Function('HEADER', 'copy', stripTypeScriptTypes(source) + '\nreturn feed;')(8, copy);
}

function frame(kind, bytes) {
  const header = Buffer.alloc(8);
  header.writeUInt32LE(kind);
  header.writeUInt32LE(bytes.length, 4);
  return Buffer.concat([header, Buffer.from(bytes)]);
}

function checkFeed(feed) {
  const dispatched = [];
  const host = {
    socket: {},
    header: Buffer.alloc(8),
    headerFill: 0,
    body: null,
    bodyFill: 0,
    accept: () => true,
    dispatch(kind, body) {
      dispatched.push([kind, ...body]);
      return true;
    },
    fail() { assert.fail('valid synthetic frame rejected'); },
  };
  const first = frame(11, [31, 128, 233, 85]);
  const second = frame(22, [54, 173]);
  feed.call(host, first.subarray(0, 9));
  assert.equal(host.bodyFill, 1);
  assert.deepEqual(dispatched, []);
  feed.call(host, first.subarray(9, 10));
  assert.equal(host.bodyFill, 2);
  assert.deepEqual(dispatched, []);
  feed.call(host, Buffer.concat([first.subarray(10), second.subarray(0, 3)]));
  assert.deepEqual(dispatched, [[11, 31, 128, 233, 85]]);
  assert.equal(host.headerFill, 3);
  assert.ok(host.header.subarray(0, 3).equals(second.subarray(0, 3)));
  feed.call(host, second.subarray(3));
  assert.deepEqual(dispatched, [[11, 31, 128, 233, 85], [22, 54, 173]]);
  feed.call(host, Buffer.concat([first, second]));
  assert.deepEqual(dispatched, [
    [11, 31, 128, 233, 85], [22, 54, 173], [11, 31, 128, 233, 85], [22, 54, 173],
  ]);
  assert.equal(host.body, null);
  assert.equal(host.headerFill, 0);
}

checkFeed(makeFeed());
console.log('PASS original feed: partial body, saved next-header bytes, two complete frames');
for (const runner of process.argv.slice(3)) {
  const actual = run(runner, input);
  assert.equal(actual.length, expected.length, runner);
  for (let i = 0; i < expected.length; i++) assert.equal(actual[i], expected[i], tests[i].name);
  checkFeed(makeFeed((body, fill, chunk, read) => {
    const [count, , , output] = run(runner, packet({
      body: body.toString('hex'), fill, chunk: chunk.toString('hex'), read,
    }) + '\n')[0].split('|');
    Buffer.from(output, 'hex').copy(body);
    return Number(count);
  }));
  console.log(`PASS ${runner}: ${fixed.length} fixed + ${seeded.length} seeded, seed 0x${SEED.toString(16)}, feed adapter`);
}
