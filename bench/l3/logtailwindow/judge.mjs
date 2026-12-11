import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/desktop/remote-pc.ts';
const digest = '3489caac450d45746d10c8818ef59c1b85732a4435cda88d82b3a58e6c6358fc';
const [mode, root, countText, seedText, ...runners] = process.argv.slice(2);
assert.ok(mode === 'git' || mode === 'copy');
const blob = mode === 'git'
  ? execFileSync('git', ['-C', root, 'show', `${revision}:${path}`])
  : readFileSync(join(root, path));
assert.equal(createHash('sha256').update(blob).digest('hex'), digest);
const source = blob.toString('utf8').split('\n').slice(295, 322).join('\n');
const wantLine = source.split('\n')[12];
const lengthLine = source.split('\n')[15];
const replace = (target, change) => {
  assert.ok(target && source.split(target).length === 2);
  return source.replace(target, change);
};
const resolveRequest = value => Number.isSafeInteger(value) ? value : 262144;
const bridged = replace(wantLine, '        const want = takeWant(resolveRequest(action.fromEnd));')
  .replace(lengthLine, '          const length = takeLength(size, want);');

function handler(body) {
  const js = stripTypeScriptTypes(`(${'{'}${body}\n})['remote:logs'].run`);
  return new Function('env', `const { deps, logDirectory, LOG_FILES, join, existsSync, statSync,
    openFile, Buffer, takeWant, takeLength, resolveRequest } = env; return ${js};`);
}

const original = handler(source);
const translated = handler(bridged);
const mutants = {
  'zero-default': handler(replace(wantLine,
    wantLine.replace('Number.isSafeInteger(action.fromEnd)', 'action.fromEnd !== 0 && Number.isSafeInteger(action.fromEnd)'))),
  'want-offset': handler(bridged.replace('size - length', 'want')),
  'exact-truncated': handler(bridged.replace('length < size', 'length <= size')),
};

const fixed = [
  { name: 'missing', size: 300000 },
  { name: 'string', request: '1', size: 12 },
  { name: 'fractional', request: 1.5, size: 12 },
  { name: 'unsafe', request: Number.MAX_SAFE_INTEGER + 1, size: 4 },
  { name: 'coercion', request: { valueOf() { throw Error('coerced'); } }, size: 4 },
  { name: 'nonfinite', request: Infinity, size: 12 },
  { name: 'zero', request: 0, size: 4 },
  { name: 'negative-zero', request: -0, size: 4 },
  { name: 'empty', request: 0, size: 0 },
  { name: 'below-lower', request: -1, size: 8 },
  { name: 'at-lower', request: 1, size: 8 },
  { name: 'above-lower', request: 2, size: 8 },
  { name: 'below-upper', request: 1048575, size: 1048577 },
  { name: 'at-upper', request: 1048576, size: 1048577 },
  { name: 'above-upper', request: 1048577, size: 1048577 },
  { name: 'exact', request: 4, size: 4 },
  { name: 'short', request: 4, size: 3 },
  { name: 'long', request: 3, size: 8 },
  { name: 'largest-safe-size', request: 3, size: Number.MAX_SAFE_INTEGER },
  { name: 'utf8-middle', request: 2, size: 4, bytes: Buffer.from('🦊') },
  { name: 'short-read', request: 4, size: 5, bytes: Buffer.from('abc') },
  { name: 'read-error', request: 4, size: 6, failure: 'read' },
  { name: 'decode-error', request: 2, size: 6, failure: 'decode' },
  { name: 'allocate-error', request: 2, size: 6, failure: 'alloc' },
  { name: 'close-error', request: 4, size: 6, failure: 'close' },
  { name: 'open-error', request: 4, size: 6, failure: 'open' },
  { name: 'stat-error', request: 4, size: 6, failure: 'stat' },
];

const seed = Number(seedText);
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const generated = Array.from({ length: Number(countText) }, (_, i) => {
  const request = [random() % 257, -(random() % 257), random() % 257 + 0.5,
    String(random() % 257), 1048576 + (random() % 5 - 2),
    262144 + (random() % 5 - 2), Number.MAX_SAFE_INTEGER + 1, undefined][i % 8];
  const bytes = Buffer.from(Array.from({ length: random() % 60 }, () => random() & 255));
  const size = i % 13 === 0 && i % 8 === 0 ? Number.MAX_SAFE_INTEGER - random() : random() % 80;
  return { name: `seed-${i}`, request, bytes, size, failure: i % 53 === 0 ? 'read' : undefined };
});
const cases = [...fixed, ...generated];
const requestOf = test => resolveRequest(test.request);
const defaultBytes = Buffer.from('abcé🦊0123456789');

async function drive(factory, test, counts) {
  const trace = [];
  const bytes = test.bytes ?? defaultBytes;
  function event(kind, ...args) {
    trace.push([kind, ...args]);
    if (test.failure === kind) throw Error(kind);
  }
  const run = factory({
    deps: { dataDirectory: 'fixture' }, logDirectory: folder => folder, LOG_FILES: ['test.log'],
    join: (...parts) => parts.join('/'), resolveRequest,
    existsSync: path => { event('exists', path); return true; },
    statSync: path => { event('stat', path); return { size: test.size }; },
    openFile: async (path, flags) => {
      event('open', path, flags);
      return {
        read: async (buffer, bufferOffset, length, position) => {
          event('read', bufferOffset, length, position);
          const available = Math.min(length, Math.max(0, bytes.length - position));
          if (available) bytes.copy(buffer, bufferOffset, position, position + available);
          return { bytesRead: available, buffer };
        },
        close: async () => event('close'),
      };
    },
    Buffer: {
      alloc(length) {
        event('alloc', length);
        const buffer = Buffer.alloc(length);
        const toString = buffer.toString.bind(buffer);
        buffer.toString = encoding => { event('decode', encoding); return toString(encoding); };
        return buffer;
      },
    },
    takeWant(request) {
      assert.equal(request, requestOf(test));
      return counts[0];
    },
    takeLength(size, want) {
      assert.equal(size, test.size);
      assert.equal(want, counts[0]);
      return counts[1];
    },
  });
  const action = { kind: 'read', name: 'test.log' };
  if ('request' in test) action.fromEnd = test.request;
  try {
    return { result: await run({ kind: 'local' }, [action]), trace };
  } catch (error) {
    if (error instanceof assert.AssertionError) throw error;
    return { error: error.message, trace };
  }
}

const expected = [];
for (const test of cases) expected.push(await drive(original, test));
const byName = new Map(fixed.map((test, i) => [test.name, expected[i]]));
assert.deepEqual(byName.get('short-read').result, { text: 'bc\0\0', size: 5, truncated: true });
assert.ok(byName.get('utf8-middle').result.text.includes('\ufffd'));
assert.equal(byName.get('exact').result.truncated, false);
assert.equal(byName.get('empty').result.text, '');
for (const name of ['read-error', 'decode-error', 'allocate-error', 'close-error']) {
  assert.deepEqual(byName.get(name).trace.at(-1), ['close']);
}
for (const name of ['open-error', 'stat-error']) {
  assert.equal(byName.get(name).trace.some(([kind]) => kind === 'close'), false);
}

const pairInput = cases.map(test => `${requestOf(test)} ${test.size}\n`).join('');
for (const runner of runners) {
  const rows = execFileSync(runner, { input: pairInput, encoding: 'utf8', maxBuffer: 8 << 20 })
    .trimEnd().split('\n');
  assert.equal(rows.length, cases.length);
  for (const [i, test] of cases.entries()) {
    const [handWant, handLength, portWant, portLength] = rows[i].split(' ').map(Number);
    const want = Math.min(1048576, Math.max(1, requestOf(test)));
    const length = Math.min(test.size, want);
    assert.deepEqual([handWant, handLength, portWant, portLength], [want, length, want, length], test.name);
    assert.deepEqual(await drive(translated, test, [handWant, handLength]), expected[i], `hand ${test.name}`);
    assert.deepEqual(await drive(translated, test, [portWant, portLength]), expected[i], `port ${test.name}`);
  }
}

for (const [mutation, name] of [['zero-default', 'zero'], ['want-offset', 'long'], ['exact-truncated', 'exact']]) {
  const test = fixed.find(entry => entry.name === name);
  const want = Math.min(1048576, Math.max(1, requestOf(test)));
  const counts = [want, Math.min(test.size, want)];
  assert.notDeepEqual(await drive(mutants[mutation], test, counts), byName.get(name), mutation);
  console.log(`killed ${mutation} at ${name}`);
}
console.log(`${mode} ${revision}:${path} SHA-256 ${digest}; seed 0x${seed.toString(16)}; ` +
  `${fixed.length} fixed + ${generated.length} generated; ${runners.length} compiled lanes`);
