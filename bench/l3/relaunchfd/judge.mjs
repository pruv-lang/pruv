import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [lair, runner, caseFile] = process.argv.slice(2);
const excerpt = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const [header, ...copied] = excerpt.split('\n');
const [, source, ranges] = /^\/\/ @source (\S+) ([\d,-]+)$/.exec(header);
const pinned = readFileSync(join(lair, source), 'utf8').split('\n');
const selected = ranges.split(',').flatMap(range => {
  const [first, last = first] = range.split('-').map(Number);
  return Array.from({ length: last - first + 1 }, (_, i) => [first + i, pinned[first + i - 1]]);
});
assert.equal(copied.length, selected.length + 1);
assert.equal(copied.at(-1), '');
selected.forEach(([line, text], i) => assert.equal(copied[i], text, source + ':' + line));

let fakeFs;
const oracle = runInNewContext(stripTypeScriptTypes(copied.join('\n').replace(/^export /gm, '')) +
  '\n({procStatOf, parseFdFlags, closeInheritedFds, collectInheritable, helperFailureText, CLOSABLE_TARGET})', {
  t: key => key,
  readdirSync: (...args) => fakeFs.readdirSync(...args),
  readlinkSync: (...args) => fakeFs.readlinkSync(...args),
  readFileSync: (...args) => fakeFs.readFileSync(...args),
});
const rows = [];
const spans = [];
const counts = { stat: 0, flags: 0, fd: 0, helper: 0, KD: 0 };
const hex = value => Buffer.from(value).toString('hex');
function add(expected, entry, ...args) {
  rows.push({ expected, input: [entry, ...args].join('\t') });
}

function stat(text, kd) {
  counts.stat++;
  const result = oracle.procStatOf(() => text, 42);
  const kind = { unknown: 0, alive: 1, gone: 2 }[result.result];
  if (kd === 1) {
    counts.KD++;
    assert.equal(kind, 1);
    add(0, 'stat', hex(text));
    add(-1, 'begin', hex(text));
    add(-1, 'len', hex(text));
    return;
  }
  add(kind, 'stat', hex(text));
  let begin = -1;
  let length = -1;
  if (kind === 1) {
    const tail = text.lastIndexOf(')') + 1;
    const field = [...text.slice(tail).matchAll(/\S+/g)][19];
    assert.equal(field[0], result.start);
    begin = Buffer.byteLength(text.slice(0, tail + field.index));
    length = Buffer.byteLength(result.start);
    if (kd === 2) {
      counts.KD++;
      assert.notEqual(begin, tail + field.index);
      assert.notEqual(length, result.start.length);
    }
    spans.push([rows.length, text, result.start]);
  }
  add(begin, 'begin', hex(text));
  add(length, 'len', hex(text));
}

function flags(text, kd) {
  counts.flags++;
  const parsed = oracle.parseFdFlags(text);
  if (kd !== undefined) {
    counts.KD++;
    if (kd === 3) {
      const digits = /^flags:\s*([0-7]+)\s*$/m.exec(text)[1];
      const exact = BigInt('0o' + digits);
      assert(exact >= 2n ** 53n);
      assert(parsed >= 2 ** 53);
      if (exact > 2n ** 53n && exact % 2n !== 0n) assert.notEqual(BigInt(parsed), exact);
    } else {
      assert.equal(parsed, 7);
    }
    add(-1, 'flags', hex(text));
    return;
  }
  add(parsed ?? -1, 'flags', hex(text));
}

const reasons = ['번호 이상', '중복', '대상 형식', '대상 다름', '플래그 해석 실패', 'O_CLOEXEC 있음'];
function fd(number, target, link, flag, seen) {
  counts.fd++;
  const info = flag === -1 ? 'flags: invalid' : 'flags: ' + flag.toString(8);
  const seed = seen ? [{ fd: number, target: '' }] : [];
  const calls = [];
  fakeFs = {
    readdirSync: () => [String(number)],
    readlinkSync: () => { calls.push('link'); return link; },
    readFileSync: () => { calls.push('info'); return info; },
    closeSync: () => calls.push('close'),
  };
  const { closed, skipped } = oracle.closeInheritedFds(fakeFs,
    [...seed, { fd: number, target }], oracle.parseFdFlags);
  const reason = closed.length ? 0 : 1 + reasons.indexOf(skipped.at(-1).split(':')[1]);
  assert(closed.length ? reason === 0 : reason > 0);
  assert.deepEqual(calls, reason === 0 ? ['link', 'info', 'close']
    : reason < 4 ? [] : reason === 4 ? ['link'] : ['link', 'info']);
  add(reason, 'close', number, hex(target), hex(link), flag, +seen);

  // The pinned function sees only the fake directory and never opens an actual descriptor.
  // A preceding copy of the name seeds its Set and provides the comparison for the duplicate.
  fakeFs.readlinkSync = () => target;
  const scan = oracle.collectInheritable();
  let kind = scan.scanned === 0 ? 0 : scan.failed ? 1
    : scan.list.length ? 3 : scan.other ? 4 : 2;
  if (seen && scan.scanned) {
    fakeFs.readdirSync = () => [String(number), String(number)];
    const repeated = oracle.collectInheritable();
    for (const key of ['scanned', 'failed', 'other']) assert.equal(repeated[key], scan[key]);
    assert.equal(repeated.list.length, scan.list.length);
    kind = 0;
  }
  add(kind, 'inherit', number, +seen, hex(target), flag);
  add(+oracle.CLOSABLE_TARGET.test(target), 'target', hex(target));
}

const helperKeys = ['Parent', 'Exec', 'Cwd', 'Log', 'Other'];
function helper(code) {
  counts.helper++;
  const kind = 1 + helperKeys.indexOf(oracle.helperFailureText(code, '')
    .replace(/^desktop\.restart\.helperCheck/, ''));
  assert(kind > 0);
  add(kind, 'helper', hex(typeof code === 'string' ? code : ''));
}

const statLine = (state, start = '123', sep = ' ') =>
  '7 (worker ) slot)' + sep + [state, ...Array(18).fill('0'), start].join(sep);
for (const sample of ['', ')', 'S 0', ') Z', ')S' + ' 0'.repeat(19),
  ')Z' + ' 0'.repeat(19), ')Z' + ' 0'.repeat(18), statLine('Z'), statLine('ZZ'),
  statLine('S') + ' 999', statLine('S', ''), statLine('S', '0', '\v'),
  statLine('S', '0', '\f'), statLine('S', '0') + '\r\n',
  ') ' + ' '.repeat(1048574)]) stat(sample);
stat(')' + '\u00a0' + ['S', ...Array(18).fill('0'), '123'].join('\u00a0'), 1);
stat(statLine('한', '시작'), 2);

for (const sample of ['', 'flags:', 'flags:0', 'flags:7', 'flags:0000000',
  'flags:\t02000000', 'flags:\v\f7', 'flags:\r\n 7\n', 'x\rflags:7\rzzz',
  ' flags:7', 'flags:8\nflags:7', 'flags:78\nflags:6', 'flags:7 junk\nflags:6',
  'flags:7 \nother', 'flags:7\nflags:6', 'flags:0o7',
  'flags: ' + '7'.repeat(17), 'flags: ' + (2 ** 53 - 1).toString(8),
  'flags:' + '0'.repeat(1048569) + '7']) flags(sample);
flags('flags:\u00a07', 1);
flags('x\u2028flags:7', 1);
flags('x\u2029flags:7', 1);
flags('flags:' + (2n ** 53n).toString(8) + '\nflags:7', 3);
flags('flags:' + (2n ** 53n + 1n).toString(8), 3);
flags('flags:' + '7'.repeat(400) + '8\nflags:6');

const targets = ['pipe:[0]', 'socket:[99]', 'pipe:[]', 'pipe:[1]\n', 'pipe:[1]\r',
  'pipe:[1]\u2028', 'pipe:[١]', 'pipe:[-1]', 'socket:[1]extra', '', 'Pipe:[4]', '/dev/null'];
const flagValues = [-1, 0, 524287, 524288, 524289, 1048576, 2 ** 40 + 524288, 2 ** 53 - 1];
for (const number of [-1, 3, 4, 5]) {
  for (const target of targets) {
    for (const value of flagValues) {
      for (const seen of [false, true]) fd(number, target, target, value, seen);
    }
  }
}
fd(4, 'pipe:[0]', 'socket:[0]', -1, false);
fd(4, 'pipe:[' + '0'.repeat(1048569) + ']', '', 0, false);
for (const code of ['parent', 'exec', 'cwd', 'log', 'other', '', null, 1, 'log\n']) helper(code);

let seed = 0x330f069f;
function random(limit) {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) % limit;
}
for (let i = 0; i < 1500; i++) {
  const sep = [' ', '\n', '\f', '\t', '\r\n'][random(5)];
  const state = ['Z', 'S', 'ZZ', 'R', 'π'][random(5)];
  const line = statLine(state, String(random(1_000_000)), sep);
  stat(random(3) ? line : line.slice(0, random(line.length)));
  const digits = random(2 ** 24).toString(8);
  flags(['flags:' + sep + digits, 'x' + sep + 'flags:' + digits,
    'flags:' + digits + '9\nflags:' + digits, 'flags:' + digits + sep + 'extra'][random(4)]);
  const target = random(2) ? targets[random(targets.length)] : 'socket:[' + random(100_000) + ']';
  fd(random(64), target, random(3) ? target : targets[random(targets.length)],
    flagValues[random(flagValues.length)], random(3) === 0);
  helper(random(3) ? random(100_000).toString(36) : ['parent', 'exec', 'cwd', 'log'][random(4)]);
}

writeFileSync(caseFile, rows.map(row => row.input).join('\n') + '\n');
const result = spawnSync(runner, ['cases', caseFile], { encoding: 'utf8', maxBuffer: 8_000_000 });
if (result.error) throw result.error;
assert.equal(result.status, 0, result.stderr);
const actual = result.stdout.trimEnd().split('\n');
assert.equal(actual.length, rows.length);
let differences = 0;
rows.forEach(({ input, expected }, index) => {
  if (actual[index] === String(expected)) return;
  if (differences++ < 8) console.error(input.slice(0, 160), { expected, actual: actual[index] });
});
for (const [index, text, expected] of spans) {
  const begin = Number(actual[index]);
  const length = Number(actual[index + 1]);
  if (begin >= 0 && length > 0 &&
      Buffer.from(text).subarray(begin, begin + length).toString() === expected) continue;
  if (differences++ < 8) console.error('start token mismatch', { begin, length, expected });
}
console.log(Object.entries(counts).map(([key, count]) => key + '=' + count).join(' ') +
  ' rows=' + rows.length + ' differences=' + differences);
process.exitCode = Number(differences !== 0);
