import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { performance } from 'node:perf_hooks';
import { runInNewContext } from 'node:vm';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/server/host-log.ts';
const sha256 = '87ecead42ad816abe1f4420378a4398b46e18e7699170b0ef67b41cbcc116d9f';
const [mode, location, seed, count, ...runners] = process.argv.slice(2);
assert(['git', 'copy'].includes(mode));
const blob = mode === 'git'
  ? execFileSync('git', ['-C', location, 'show', `${pin}:${path}`])
  : readFileSync(join(location, path));
assert.equal(createHash('sha256').update(blob).digest('hex'), sha256);

const cap = 5 * 1024 * 1024;
const dir = '/fixture/logs';
const log = dir + '/host.log';
const instant = '2026-01-02T03:04:05.000Z';
const chargeLine = 'size += Buffer.byteLength(out);';
const source = blob.toString();
const program = source.replace(/^import .*\n/gm, '').replace('export function ', 'function ');
assert.equal(program.split(chargeLine).length, 2);

function compile(body) {
  const js = stripTypeScriptTypes(body);
  return runInNewContext(`(({fs, process, Date, charge}) => {
    const {appendFileSync, chmodSync, lstatSync, mkdirSync, renameSync, rmSync, statSync} = fs;
    const {join} = fs;
    ${js}
    return teeStderrToHostLog('/fixture');
  })`, { Buffer, Uint8Array });
}

function chargeNative(previous, bytes, add, width = (1n << 64n) - 1n) {
  const max = Math.min(Number.MAX_SAFE_INTEGER, Number(width));
  if (!Number.isSafeInteger(previous) || !Number.isSafeInteger(bytes) ||
      previous < 0 || bytes < 0 || bytes > max - previous) return previous + bytes;
  return add(previous, bytes);
}

const never = () => assert.fail('native call outside domain');
assert.equal(chargeNative(Number.MAX_SAFE_INTEGER, 2, never), Number.MAX_SAFE_INTEGER + 2);
assert.equal(chargeNative(0.5, 1, never), 1.5);
assert.equal(chargeNative(-1, 1, never), 0);
assert.equal(chargeNative(7, 2, never, 8n), 9);
assert.equal(chargeNative(7, 1, (a, b) => a + b, 8n), 8);

const original = compile(program);
const port = compile(program.replace(chargeLine, 'size = charge(size, Buffer.byteLength(out));'));

function fixture(size, writes, { generations = [1, 3], failChmodAt, badDirectory, missing } = {}) {
  const files = new Map(generations.map(n => [
    `${log}.${n}`, { size: n, mode: 0o640, chunks: [Buffer.alloc(n, n)] },
  ]));
  // A sparse zero-filled prefix models stat sizes without allocating seed bytes.
  if (!missing) files.set(log, { size, mode: 0o640, chunks: [], zeroPrefix: size });
  return { files, writes, failChmodAt, badDirectory };
}

function exercise(install, config, charge) {
  const calls = [];
  const files = new Map(Array.from(config.files, ([name, file]) => [
    name, { ...file, chunks: file.chunks.slice() },
  ]));
  const modes = new Map();
  let chmods = 0;
  const invoke = (name, effect) => (...args) => {
    calls.push([name, ...args.map(arg => typeof arg === 'object' ? { ...arg } : arg)]);
    return effect(...args);
  };
  const fileAt = name => {
    if (!files.has(name)) throw new Error('missing file');
    return files.get(name);
  };
  const fs = {
    join: posix.join,
    mkdirSync: invoke('mkdir', (name, options) => modes.set(name, options.mode)),
    lstatSync: invoke('lstat', () => ({
      isDirectory: () => !config.badDirectory,
      isSymbolicLink: () => Boolean(config.badDirectory),
    })),
    statSync: invoke('stat', name => ({ size: fileAt(name).size })),
    chmodSync: invoke('chmod', (name, mode) => {
      if (name === dir) modes.set(name, mode);
      else {
        if (++chmods === config.failChmodAt) throw new Error('synthetic chmod failure');
        fileAt(name).mode = mode;
      }
    }),
    appendFileSync: invoke('append', (name, text, { mode }) => {
      if (!files.has(name)) files.set(name, { size: 0, mode, chunks: [] });
      const file = fileAt(name);
      const bytes = Buffer.from(text);
      file.chunks.push(bytes);
      file.size += bytes.length;
    }),
    rmSync: invoke('rm', name => files.delete(name)),
    renameSync: invoke('rename', (from, to) => {
      files.set(to, fileAt(from));
      files.delete(from);
    }),
  };
  const forwarded = [];
  const receiver = {
    write(...args) {
      assert.equal(this, receiver);
      forwarded.push(args);
      return forwarded.length % 2 === 1;
    },
  };
  const restore = install({
    fs, process: { stderr: receiver }, Date: class extends Date { constructor() { super(instant); } },
    charge,
  });
  const returns = config.writes.map(args => {
    const result = receiver.write(...args);
    // Arguments must keep their identity, including Buffer, Uint8Array and callbacks.
    args.forEach((arg, index) => assert.equal(forwarded.at(-1)[index], arg));
    return result;
  });
  restore();
  const before = calls.length;
  returns.push(receiver.write('restored', 'utf8'));
  assert.equal(calls.length, before);
  return { calls, files, modes, forwarded, returns };
}

const done = () => {};
const large = 'x'.repeat(cap);
const fixed = [
  fixture(cap - 1, [['한🙂', 'utf8', done], [''], ['x'], ['\n둘\n셋\n']]),
  fixture(cap - 1, [['한🙂']]),
  fixture(cap, [[''], [Buffer.from([0xf0, 0x28, 0x8c, 0xbc])], [Uint8Array.of(65, 10)]]),
  fixture(cap + 1, [['first\n'], ['second']]),
  fixture(0, [['first\nmore'], [' tail\n'], [''], ['new']], { missing: true, generations: [] }),
  fixture(cap, [['first'], ['second\n'], ['third']], { failChmodAt: 1 }),
  fixture(0, [['first'], ['second']], { badDirectory: true }),
  fixture(cap - 1, [[large], [large], [large], [large], ['tail']]),
  // Prior size plus the exact UTF-8 count reaches the cap; JS code units stay below it.
  fixture(cap - Buffer.byteLength(instant + ' 한🙂'), [['한🙂'], [''], ['next']]),
];

let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
const chunks = ['abc', '한🙂', 'line\n', '\n\n', '', Buffer.from([0xc0, 0xaf, 0x0a]),
  Uint8Array.of(65, 10), 'a\nb', '끝'];
const cases = fixed.concat(Array.from({ length: Number(count) }, () => {
  const size = cap + (next() >>> 16) % 100 - 70;
  const writes = Array.from({ length: 1 + (next() >>> 16) % 7 },
    () => [chunks[(next() >>> 16) % chunks.length], 'utf8', done]);
  const flags = next() >>> 16;
  const generations = [1, 2, 3].filter(n => flags & (1 << n));
  return fixture(size, writes, { generations, failChmodAt: flags % 17 === 0 ? 2 : undefined });
}));

const start = performance.now();
const expected = cases.map(config => exercise(original, config));
console.log(`Original JS host: ${(performance.now() - start).toFixed(2)} ms with recording and snapshots`);

assert.equal(expected[1].files.get(log).size, cap - 1 + Buffer.byteLength(instant + ' 한🙂'));
assert.equal(expected[1].calls.filter(([name]) => name === 'rename').length, 0);
assert.equal(expected[2].files.get(log + '.1').size, cap);
assert.deepEqual(expected[2].files.get(log).chunks, [
  Buffer.from(instant + ' �(��'), Buffer.from('A\n'),
]);
assert.deepEqual([...expected[5].files.get(log).chunks], [Buffer.from(instant + ' first')]);
assert.equal(expected[5].calls.filter(([name]) => name === 'append').length, 1);
assert.equal(expected[5].forwarded.filter(([chunk]) => String(chunk).startsWith('[lair-host]')).length, 1);
assert.equal(expected[7].calls.filter(([name]) => name === 'rm').length, 4);

const pairs = [];
const traced = (a, b) => {
  pairs.push([a, b]);
  return a + b;
};
for (let i = 0; i < cases.length; i++) {
  assert.deepEqual(exercise(port, cases[i], (a, b) => chargeNative(a, b, traced)), expected[i]);
}

const nativeMax = (1n << 64n) - 1n;
const widthCases = [[nativeMax, 0n], [nativeMax - 1n, 1n], [1n, nativeMax - 1n], [0n, 0n]];
const payload = [...pairs, ...widthCases].map(args => args.join(' ') + '\n').join('');
for (const [index, runner] of runners.entries()) {
  const results = execFileSync(runner, { input: payload, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 })
    .trim().split('\n');
  assert.equal(results.length, pairs.length + widthCases.length);
  widthCases.forEach(([a, b], i) => assert.equal(BigInt(results[pairs.length + i]), a + b));
  let cursor = 0;
  const add = (a, b) => {
    assert.deepEqual([a, b], pairs[cursor], `scalar call ${cursor}`);
    const result = Number(results[cursor++]);
    assert.equal(result, a + b, `scalar result ${cursor}`);
    return result;
  };
  for (let i = 0; i < cases.length; i++) {
    assert.deepEqual(exercise(port, cases[i], (a, b) => chargeNative(a, b, add)), expected[i], `case ${i}`);
  }
  assert.equal(cursor, pairs.length);
  console.log(`${['hand', 'rust', 'llvm'][index]}: ${cases.length} full host traces, ${cursor} charges and ${widthCases.length} native-width cases matched`);
}

const reset = '    size = 0;';
assert.equal(program.split('\n' + reset + '\n').length, 2);
const mutants = [
  ['JS code units', program.replace(chargeLine, 'size += out.length;'), 8],
  ['projected rotation', program.replace('      if (size >= MAX_BYTES) rotate();\n', '')
    .replace('      appendFileSync(file, out,', '      if (size + Buffer.byteLength(out) >= MAX_BYTES) rotate();\n      appendFileSync(file, out,'), 1],
  ['lost rotation reset', program.replace('\n' + reset + '\n', '\n'), 2],
];
for (const [name, body, witness] of mutants) {
  assert.notDeepEqual(exercise(compile(body), cases[witness]), expected[witness], name);
  console.log(`Killed ${name} with fixed case ${witness}`);
}
console.log(`Verified full SHA-256 ${sha256} (${mode}); seed ${seed}; ${fixed.length} fixed + ${count} seeded`);
