import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import { StringDecoder } from 'node:string_decoder';
import { stripTypeScriptTypes } from 'node:module';

const [sourcePath, ...binaries] = process.argv.slice(2);
const source = readFileSync(sourcePath, 'utf8');
const CAP = 1_048_576;
const MAX_WORD = 2n ** 64n - 1n;
const WORK_ID = 'synthetic';
const SEED = 0x414c4101;

function replaceOnce(text, from, to) {
  assert.equal(text.split(from).length, 2, from);
  return text.replace(from, () => to);
}

function declaration(name) {
  const match = source.match(new RegExp(`^function ${name}\\(.*?^}$`, 'ms'));
  assert.ok(match, name);
  return match[0];
}

function makeRunner(kind, variant) {
  const windows = kind === 'helper';
  const name = windows ? 'runWindowsHelper' : 'runPosixOwned';
  const charge = windows ? 'chunkBytes' : 'item.chunk.length';
  let body = declaration(name);
  body = replaceOnce(body, '  return {\n    write(chunk)', `  return {
    snapshot: () => ({
      used: stdinBytes, queue: stdinQueue.slice(), ended: stdinEnded,
      processing: stdinProcessing, spawned, cleanupError, cleanupI18n
    }),
    write(chunk)`);
  if (windows) {
    // The pinned ACK waiter only resolves. Script rejection at its consumer
    // to exercise the queue's existing catch edge without changing commit order.
    body = replaceOnce(body, 'const ackPromise = waitStdinAck();',
      'const ackPromise = adaptAck(waitStdinAck());');
  }
  const admission = `if (stdinBytes + ${charge} > STDIN_BYTE_LIMIT)`;
  const observed = `observe(stdinBytes, ${charge});`;
  if (variant === 'oracle') {
    body = replaceOnce(body, admission, `${observed}\n        ${admission}`);
  } else {
    const operand = (variant === 'base64' && windows)
      ? "Buffer.from(item.chunk, 'utf8').toString('base64').length"
      : (variant === 'utf16' && windows) ? 'item.chunk.length' : charge;
    const comparison = variant === 'strict' ? '>=' : '>';
    body = replaceOnce(body, admission, `${windows ? 'const usedAtAdmission = stdinBytes;\n        ' : ''}const projected = project(stdinBytes, ${operand});
        if (projected ${comparison} STDIN_BYTE_LIMIT)`);
    const commit = windows && variant !== 'stale'
      ? 'stdinBytes = stdinBytes === usedAtAdmission ? projected : stdinBytes + chunkBytes;'
      : 'stdinBytes = projected;';
    body = replaceOnce(body, `stdinBytes += ${charge};`, commit);
    if (variant === 'early' && windows) {
      const write = 'await writeHelperLine(helper.child, `I\\t${data}`);';
      body = replaceOnce(body, `${write}\n          ${commit}`, `${commit}\n          ${write}`);
    }
  }
  const constants = source.match(/^const (?:KILL_AFTER_MS|STREAM_END_WAIT_MS|WATCHER_READY_MS|SETTLE_CAP_MS|WINDOWS_CLEANUP_CAP_MS|WINDOWS_STDIN_WRITE_READY_MS|STDIN_BYTE_LIMIT) = .*;$/gm);
  assert.equal(constants.length, 7);
  const code = stripTypeScriptTypes([
    ...constants, ...['createDeferredDone', 'createCloseHandlerGate',
      'writeHelperLine', 'sendIpc'].map(declaration), body,
  ].join('\n'), { mode: 'strip' });
  return new Function('spawnWindowsHelper', 'spawnWatcher', 'StringDecoder', 'Buffer',
    'monoMs', 'wire', 'setTimeout', 'clearTimeout', 'delay', 'observe', 'project', 'adaptAck',
    `${code}\nreturn ${name}({ command: 'synthetic', args: [], cwd: '/', env: {} });`);
}

function deferred() {
  return Promise.withResolvers();
}

async function flush() {
  // Drain all promise continuations from one scripted child event.
  for (let i = 0; i < 8; i++) await Promise.resolve();
}

function projectThrough(native, used, charge) {
  if (Number.isSafeInteger(used) && used >= 0 && used <= CAP &&
      Number.isSafeInteger(charge) && charge >= 0 && BigInt(used) + BigInt(charge) <= MAX_WORD) {
    return native(used, charge);
  }
  return used + charge;
}

async function runCase(start, kind, steps, observe, native) {
  const ready = deferred();
  const stdout = new EventEmitter();
  stdout.setEncoding = () => {};
  const child = new EventEmitter();
  child.connected = true;
  child.stdout = stdout;
  const trace = [];
  const pending = [];
  let rejectAck;
  let rejectIpc = false;
  const adaptAck = (original) => {
    const injected = deferred();
    rejectAck = injected.reject;
    return Promise.race([original, injected.promise]);
  };

  const send = (event, value, callback, queue = true) => {
    trace.push([event, value, runner.snapshot()]);
    if (queue) pending.push(callback);
    else callback();
  };
  child.stdin = { writable: true, write(line, callback) {
    send('helper-wire', line, callback, !line.startsWith('@'));
  } };
  child.send = (message, _handle, _options, callback) => {
    if (rejectIpc && message.type === 'stdin') {
      trace.push(['ipc-reject', message, runner.snapshot()]);
      rejectIpc = false;
      throw new Error('scripted IPC throw');
    }
    send('ipc-wire', message, callback, message.type.startsWith('stdin'));
  };
  // Cleanup delays and timers stay inert. All queue progress is driven by steps.
  const fake = () => ({ child, ready: ready.promise, workId: WORK_ID, resolveReady: ready.resolve });
  const runner = start(fake, fake, StringDecoder, Buffer, () => 0, key => key,
    () => ({}), () => {}, () => new Promise(() => {}), observe,
    (used, charge) => projectThrough(native, used, charge), adaptAck);

  const control = (type) => {
    const message = { type, workId: WORK_ID };
    if (kind === 'helper') stdout.emit('data', `@${JSON.stringify(message)}\n`);
    else child.emit('message', message);
  };
  for (const [step, arg] of steps) {
    switch (step) {
      case 'ready': ready.resolve(); break;
      case 'spawned': control('spawned'); break;
      case 'write': runner.write(arg); break;
      case 'end': runner.endStdin(); break;
      case 'sent': pending.shift()?.(); break;
      case 'reject-write': pending.shift()?.(new Error('scripted write rejection')); break;
      case 'fail-ipc': rejectIpc = true; break;
      case 'ack': control('stdin-ack'); break;
      case 'reject-ack': rejectAck(new Error('scripted ACK rejection')); break;
      default: assert.fail(step);
    }
    await flush();
    trace.push([step, runner.snapshot()]);
  }
  return trace;
}

const ascii = 'a'.repeat(CAP - 2);
const started = [['ready'], ['spawned']];
const fixed = [
  ['helper', [...started, ['write', ''], ['sent'], ['ack'], ['end'], ['sent'], ['write', 'ignored']]],
  ['watcher', [...started, ['write', ''], ['sent'], ['end'], ['sent'], ['write', 'ignored']]],
  ['helper', [...started, ['write', ascii + 'aa'], ['sent'], ['ack']]],
  ['helper', [...started, ['write', ascii + 'aaa']]],
  ['watcher', [...started, ['write', ascii + 'aa'], ['sent']]],
  ['watcher', [...started, ['write', ascii + 'aaa']]],
  // ACK before the callback is distinct from ACK after it in the pinned queue.
  ['helper', [...started, ['write', ascii], ['ack'], ['sent'], ['write', '😀']]],
  ['watcher', [...started, ['write', ascii], ['sent'], ['write', '😀'], ['sent'], ['write', 'x']]],
  ['helper', [...started, ['write', ascii], ['ack'], ['sent'], ['write', '\ud800']]],
  ['watcher', [...started, ['write', ascii], ['sent'], ['write', '\ud800'], ['sent']]],
  ['helper', [['write', 'é'], ['write', 'x'], ['end'], ...started, ['sent'], ['ack'], ['sent'], ['ack'], ['sent']]],
  ['watcher', [['write', 'é'], ['write', 'x'], ...started, ['sent'], ['sent'], ['end'], ['sent']]],
  ['helper', [...started, ['write', 'miss'], ['reject-write']]],
  ['helper', [...started, ['write', 'charged'], ['sent'], ['reject-ack']]],
  ['watcher', [...started, ['fail-ipc'], ['write', 'charged']]],
  ['helper', [...started, ['write', ascii], ['sent'], ['ack'], ['write', '😀'], ['sent'], ['ack']]],
  ['helper', [...started, ['write', '\ud800'], ['sent'], ['ack']]],
  ['helper', [...started, ['write', 'abc'], ['ack'], ['sent'], ['write', 'd'], ['ack'], ['sent']]],
];

let state = SEED;
function random(bound) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % bound;
}
const tokens = ['', 'a', 'é', '漢', '😀', '\ud800', '\u0000', 'x\ny'];
const randomCases = Array.from({ length: 20_000 }, (_, index) => {
  const kind = index % 2 ? 'helper' : 'watcher';
  const steps = [];
  const enqueue = () => {
    const text = tokens[random(tokens.length)].repeat(random(21));
    steps.push(['write', text]);
  };
  if (random(2)) enqueue();
  steps.push(...started);
  const count = 1 + random(5);
  for (let i = 0; i < count; i++) {
    enqueue();
    if (kind === 'helper' && random(3) === 0) steps.push(['ack']);
    steps.push(['sent']);
    if (kind === 'helper') steps.push(['ack']);
  }
  steps.push(['end'], ['sent'], ['write', 'after-end']);
  return [kind, steps];
});

const kinds = ['helper', 'watcher'];
const compile = variant => Object.fromEntries(kinds.map(kind => [kind, makeRunner(kind, variant)]));
const oracle = compile('oracle');
const inputs = new Set();
const observe = (used, charge) => inputs.add(`${used} ${charge}`);
const cases = fixed.concat(randomCases);
const expected = [];
for (const [kind, steps] of cases) expected.push(await runCase(oracle[kind], kind, steps, observe));

const usedAfter = (index, key) => expected[index].findLast(entry => entry[0] === key)[1].used;
assert.equal(usedAfter(10, 'ready'), 0);
assert.equal(usedAfter(12, 'reject-write'), 0);
assert.equal(usedAfter(13, 'reject-ack'), 7);
assert.equal(usedAfter(14, 'write'), 7);
assert.equal(usedAfter(15, 'ack'), 0);
assert.equal(usedAfter(17, 'sent'), 3);
assert.equal(usedAfter(7, 'sent'), CAP);
assert.match(expected[6].at(-1)[1].cleanupI18n, /stdinTooLarge$/);
assert.equal(expected[10].filter(e => e[0] === 'helper-wire' && e[1].startsWith('I\t')).length, 2);

const domainEdges = ['0 0', `0 ${MAX_WORD}`, `${CAP} ${MAX_WORD - BigInt(CAP)}`];
for (const pair of domainEdges) inputs.add(pair);
const pairs = [...inputs];
const payload = pairs.join('\n') + '\n';
const nativeRunner = compile('native');
for (const binary of binaries) {
  const result = spawnSync(binary, { input: payload, encoding: 'utf8' });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  const output = result.stdout.trim().split('\n');
  assert.equal(output.length, pairs.length);
  const totals = new Map();
  for (const [i, pair] of pairs.entries()) {
    const [used, charge] = pair.split(' ').map(BigInt);
    assert.equal(BigInt(output[i]), used + charge, pair);
    totals.set(pair, Number(output[i]));
  }
  const native = (used, charge) => {
    const key = `${used} ${charge}`;
    assert.ok(totals.has(key), `missing native projection: ${key}`);
    return totals.get(key);
  };
  for (const [i, [kind, steps]] of cases.entries()) {
    assert.deepEqual(await runCase(nativeRunner[kind], kind, steps, () => {}, native),
      expected[i], `${binary} ${kind} case ${i}`);
  }
}

for (const mutant of ['base64', 'utf16', 'strict', 'early', 'stale']) {
  const runner = compile(mutant);
  let witness = -1;
  const witnesses = { early: [12], stale: [17] }[mutant] ?? fixed.map((_, index) => index);
  for (const i of witnesses) {
    const [kind, steps] = fixed[i];
    const actual = await runCase(runner[kind], kind, steps, () => {}, (used, charge) => used + charge);
    if (JSON.stringify(actual) !== JSON.stringify(expected[i])) {
      witness = i;
      break;
    }
  }
  assert.notEqual(witness, -1, mutant);
  console.log(`killed ${mutant}: fixed case ${witness}`);
}

const noNative = () => assert.fail('out-of-domain value went to native');
for (const [used, charge] of [[CAP + 1, 0], [-1, 2], [0, Number.MAX_SAFE_INTEGER + 1], [0, 0.5], [0, Infinity]]) {
  assert.equal(projectThrough(noNative, used, charge), used + charge);
}
console.log(`ALA: ${fixed.length} fixed + ${randomCases.length} generated (seed 0x${SEED.toString(16)}), ${pairs.length} scalar pairs, ${binaries.length} lanes`);
