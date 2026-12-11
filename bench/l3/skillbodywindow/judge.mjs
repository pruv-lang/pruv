import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { posix as path } from 'node:path';

const [oraclePath, ...lanes] = process.argv.slice(2);
const source = readFileSync(oraclePath, 'utf8');
const limit = /^const MAX_BODY = .*;$/m.exec(source)[0];
const [body] = /^export async function readSkillBody\([\s\S]*?^\}/m.exec(source);
const max = 262144;
const seed = 0x414b5501;
const file = '/fixtures/skill/SKILL.md';
const requested = '/fixtures/alias';

function replace(text, before, after) {
  assert.equal(text.split(before).length, 2, before);
  return text.replace(before, after);
}

class WireError extends Error {
  constructor(key, message) {
    super(message);
    this.key = key;
  }
}

function compile(bodySource) {
  return new Function('realpath', 'lstat', 'basename', 'dirname', 'WireError', 'wire', 'open',
    'readLeft', 'visible', stripTypeScriptTypes(`${limit}\n${bodySource.replace(/^export /, '')}`)
    + '\nreturn readSkillBody;');
}

const original = compile(body);
const adapted = compile(replace(replace(body, 'buffer.length - total',
  'readLeft(buffer.length, total)'), 'Math.min(total, MAX_BODY)', 'visible(total)'));
const mutants = {
  noProbe: compile(replace(body, 'Buffer.alloc(MAX_BODY + 1)', 'Buffer.alloc(MAX_BODY)')),
  advanceRequested: compile(replace(body, 'total += bytesRead', 'total += buffer.length - total')),
  decodeProbe: compile(replace(body, 'Math.min(total, MAX_BODY)', 'total')),
};

async function replay(factory, test, invoke) {
  const trace = [];
  let readIndex = 0;
  const name = test.real ?? file;
  const readSkillBody = factory(
    async input => {
      trace.push(['realpath', input]);
      if (test.resolveError) throw new Error('resolve failed');
      return name;
    },
    async input => {
      trace.push(['lstat', input]);
      return { isFile: () => !test.directory };
    },
    path.basename, path.dirname, WireError, key => key,
    async (input, mode) => {
      trace.push(['open', input, mode]);
      if (test.openError) throw new Error('open failed');
      return {
        async read(buffer, offset, length, position) {
          trace.push(['read', buffer.length, offset, length, position]);
          assert.ok(length > 0 && offset >= 0 && length <= buffer.length - offset);
          assert.ok(position >= 0);
          const quota = test.script?.[readIndex++] ?? length;
          if (quota === 'fail') throw new Error('read failed');
          const bytesRead = Math.min(quota, length, Math.max(0, test.size - position));
          if (test.contents) test.contents.copy(buffer, offset, position, position + bytesRead);
          // Virtual files contain zero bytes, already supplied by Buffer.alloc.
          return { bytesRead };
        },
        async close() {
          trace.push(['close']);
          if (test.closeError) throw new Error('close failed');
        },
      };
    },
    (capacity, total) => invoke('R', [capacity, total], capacity - total),
    total => invoke('V', [total], Math.min(total, max)),
  );
  try {
    return { trace, result: await readSkillBody(requested) };
  } catch (error) {
    // Assertions and harness errors must never masquerade as simulated I/O.
    if (!(error instanceof WireError) && !/^(open|read) failed$/.test(error.message)) throw error;
    return { trace, error: { name: error.constructor.name, key: error.key, message: error.message } };
  }
}

const bytesAtCut = Buffer.alloc(max + 2, 97);
Buffer.from('€').copy(bytesAtCut, max - 2);
const fixed = [
  { name: 'empty', size: 0 }, { name: 'one', size: 1, contents: Buffer.from('q') },
  { name: 'below', size: max - 1 }, { name: 'exact-probe', size: max, script: [1, 23] },
  { name: 'probe-full', size: max + 1, script: [max, 1] }, { name: 'longer', size: 2 * max },
  { name: 'short-reads', size: 17, script: [2, 3, 4] },
  { name: 'early-zero', size: 17, script: [2, 0, 3] },
  { name: 'read-reject', size: 17, script: [2, 'fail'], closeError: true },
  { name: 'utf8-cut', size: bytesAtCut.length, contents: bytesAtCut },
  { name: 'bad-utf8', size: 2, contents: Buffer.from([0xff, 97]), closeError: true },
  { name: 'bad-name', real: '/fixtures/skill/README.md' },
  { name: 'directory', directory: true }, { name: 'bad-path', resolveError: true },
  { name: 'open-reject', openError: true },
];

const witnesses = { noProbe: 'exact-probe', advanceRequested: 'short-reads', decodeProbe: 'utf8-cut' };
const kills = {};
for (const test of fixed) {
  const expected = await replay(original, test);
  const reads = expected.trace.filter(([op]) => op === 'read');
  const closes = expected.trace.filter(([op]) => op === 'close');
  assert.equal(closes.length, Number(reads.length > 0), test.name);
  if (test.name === 'exact-probe' || test.name === 'probe-full') {
    assert.deepEqual(reads.at(-1), ['read', max + 1, max, 1, max]);
    assert.equal(expected.result.truncated, test.name === 'probe-full');
  }
  if (test.name === 'early-zero') assert.equal(reads.length, 2);
  if (test.name === 'read-reject') assert.equal(expected.error.message, 'read failed');
  if (test.name === 'utf8-cut') assert.equal(expected.result.text, 'a'.repeat(max - 2) + '\ufffd');
  if (test.name === 'bad-utf8') assert.equal(expected.result.text, '\ufffda');
  for (const [name, factory] of Object.entries(mutants)) {
    if (test.name === witnesses[name] && JSON.stringify(await replay(factory, test)) !== JSON.stringify(expected)) {
      kills[name] = test.name;
    }
  }
}
assert.equal(Object.keys(kills).length, Object.keys(mutants).length);
console.log('Mutants killed:', JSON.stringify(kills));

let random = seed;
function draw(modulus) {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return (random >>> 0) % modulus;
}

const seeded = 20_000;
const cases = fixed.concat(Array.from({ length: seeded }, (_, index) => ({
  name: `seed-${index}`,
  size: index % 97 === 0 ? max + draw(129) - 64 : draw(2048),
  script: Array.from({ length: 1 + draw(6) }, () => draw(211)),
})));

let calls = 0;
for (let start = 0; start < cases.length; start += 100) {
  const expected = [];
  const inputs = [];
  const batch = cases.slice(start, start + 100);
  for (const test of batch) {
    const originalResult = await replay(original, test);
    const result = await replay(adapted, test, (op, args, value) => {
      inputs.push({ line: [op, ...args].join(' '), value });
      return value;
    });
    assert.deepEqual(result, originalResult, test.name);
    expected.push(originalResult);
  }
  calls += inputs.length;
  for (const lane of lanes) {
    const input = inputs.map(row => row.line).join('\n') + '\n';
    const { status, stdout, stderr, error } = spawnSync(lane, { input, encoding: 'utf8' });
    assert.equal(status, 0, error ?? stderr);
    const values = stdout.trimEnd().split('\n').map(Number);
    assert.equal(values.length, inputs.length, lane);
    let index = 0;
    for (const [i, test] of batch.entries()) {
      const result = await replay(adapted, test, (op, args, value) => {
        assert.deepEqual(inputs[index], { line: [op, ...args].join(' '), value });
        assert.equal(values[index], value, test.name);
        return values[index++];
      });
      assert.deepEqual(result, expected[i], `${lane}: ${test.name}`);
    }
    assert.equal(index, inputs.length);
  }
}
console.log(`0x${seed.toString(16)}: ${fixed.length} fixed + ${seeded} seeded full traces, ${calls} calls per lane`);
