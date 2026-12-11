import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const blob = readFileSync(process.argv[2], 'utf8');
function extract(pattern) {
  const source = blob.match(pattern)?.[0];
  assert.ok(source, `missing pinned declaration: ${pattern}`);
  return source;
}
const send = extract(/^const send = .*$/m);
const ack = extract(/^function ack\([^\n]+\n[\s\S]*?^}/m);
const release = extract(/^function releasePending\([^\n]+\n[\s\S]*?^}/m);

function oracle(releaseSource = release, ackSource = ack) {
  return vm.runInNewContext(stripTypeScriptTypes(`
    (function(input) {
      let {held: heldAcked} = input;
      let pending = input.entries;
      const attempts = [];
      const payloads = [];
      const port = input.port ? {
        postMessage(value) {
          payloads.push(value);
          const ok = !input.fail[attempts.length];
          attempts.push([value.t, value.gen, value.bytes, Number(value.frame), value.ts,
                         Number(value.drawn), Number(ok)].join(','));
          if (!ok) throw new Error('port closed on this attempt');
        },
      } : undefined;
      ${send}
      ${ackSource}
      ${releaseSource}
      releasePending();
      const first = [pending.length, heldAcked, attempts.length].join(',');
      releasePending();
      const second = [pending.length, heldAcked, attempts.length].join(',');
      for (const value of payloads) {
        assert.equal(Object.keys(value).sort().join(','), 'bytes,drawn,frame,gen,t,ts');
        assert.equal(typeof value.frame, 'boolean');
        assert.equal(typeof value.drawn, 'boolean');
        for (const numeric of [value.gen, value.bytes, value.ts]) assert.equal(typeof numeric, 'number');
      }
      return [first, second, attempts.join(';')].join('|');
    })
  `), {assert});
}

function make(held, port, records) {
  return {
    held, port, entries: records.map(([gen, bytes, ts, at]) => ({gen, bytes, ts, at})),
    fail: records.map(record => Boolean(record[4])),
  };
}
const fixed = [
  [make(9, true, []), '0,0,0|0,0,0|'],
  [make(2, true, [[1, 8, 99, 1.25], [2, 9, 99, 2.5]]),
    '0,0,2|0,0,2|ack,1,8,1,99,0,1;ack,2,9,1,99,0,1'],
  [make(1, true, [[5, 0, -3, 0], [6, 2, 2, 4, 1], [7, 5, 1, 5]]),
    '0,0,3|0,0,3|ack,5,0,1,-3,0,1;ack,6,2,1,2,0,0;ack,7,5,1,1,0,1'],
  [make(12, false, [[3, 24, 89, 8, 1]]), '0,0,0|0,0,0|'],
  [make(0, true, [[4294967295, 16777216, 9007199254740991, 1000, 1]]),
    '0,0,1|0,0,1|ack,4294967295,16777216,1,9007199254740991,0,0'],
];
const evaluate = oracle();
for (const [input, expected] of fixed) assert.equal(evaluate(input), expected);

const mutants = {
  frame: oracle(release, ack.replace('frame: true', 'frame: false')),
  drawn: oracle(release.replace('true, false', 'true, true')),
  reverse: oracle(release.replace('of pending)', 'of [...pending].reverse())')),
  skip: oracle(release.replace('of pending)', 'of pending.slice(1))')),
  noQueueReset: oracle(release.replace('pending = [];', '')),
  noHeldReset: oracle(release.replace('heldAcked = 0;', '')),
};
for (const [name, mutant] of Object.entries(mutants)) {
  const witness = fixed.findIndex(([input, expected]) => mutant(input) !== expected);
  assert.ok(witness >= 0, `surviving mutant: ${name}`);
  console.error(`KILL ${name} fixed[${witness}]`);
}

function emit(input) {
  const packet = [input.held, Number(input.port), input.entries.length];
  for (const [i, {gen, bytes, ts, at}] of input.entries.entries()) {
    packet.push(gen, bytes, ts, at, Number(input.fail[i]));
  }
  console.log(`${packet.join(' ')}\t${evaluate(input)}`);
}
let seed = 0x41494101;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
for (const [input] of fixed) emit(input);
for (let i = 0; i < 20000; i++) {
  const held = next() % 32;
  const port = next() % 5 !== 0;
  const length = next() % 49;
  const entries = Array.from({length}, () => [
    next(), next() % 16777217, next() % 256 - 128, next() / 128, next() % 7 === 0,
  ]);
  emit(make(held, port, entries));
}
console.error(`seed=0x41494101 fixed=${fixed.length} seeded=20000 mutants=6`);
