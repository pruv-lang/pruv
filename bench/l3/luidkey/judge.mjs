import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [mode, directory, seed, count, executable, lane] = process.argv.slice(2);
const path = 'src/backend/system-resources/gpu-windows.ts';
const blob = directory
  ? readFileSync(join(directory, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '../lair', 'show', `fc7754176:${path}`]);
assert.equal(createHash('sha256').update(blob).digest('hex'),
  '0abae61be02e015aebcfa83587162f547066d71ba5689fc8f9cc93f95d723a24', path);
const lines = blob.toString('utf8').split('\n');
const cut = (first, last) => lines.slice(first - 1, last).join('\n');
const source = cut(55, 61);
const parseSource = [cut(25, 25), cut(42, 52), cut(63, 117)].join('\n');
const compile = (body, result) => new Function(stripTypeScriptTypes(
  `${body.replace('export function parseWindowsGpu', 'function parseWindowsGpu')}`,
) + `\nreturn ${result};`)();
const oracle = compile(source, 'luidKey');
const parser = compile(`${source}\n${parseSource}`, 'parseWindowsGpu');
const injectedParser = compile(
  `function withLuidKey(luidKey: (value: string) => string | null) {
    ${parseSource}
    return parseWindowsGpu;
  }`,
  'withLuidKey',
);

const cases = [];
const add = (name, text, group = 'fixed') => cases.push({ name, text, group, expected: oracle(text) });
const whitespace = '\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff';
add('empty', '');
add('whitespace', whitespace);
add('unicode-trim', `${whitespace}-019${whitespace}`);
add('hex-junk', '0x1junk');
add('word-order', '0x123456789aBCdef0');
add('padding', '9');
add('outside-i64', '9223372036854775808');
for (const [i, text] of [
  '0', '+0', '-0', '+037', '-1', '077', ' 015 ', '0x0', '0XABcd', '0o777', '0O1', '0b101', '0B10',
  '-0x1', '+0x1', '-0O1', '+0B1', '+', '- ', '1 2', '0x 1', '1_2', '1.0', '1e4', '0x', '0o', '0b',
  '0xg', '0b2', '0o8', '00x1', '１２', '😀', '3\u0085', '3\u180e', '3\u200b', '3\0', '\ud800',
].entries()) add(`grammar-${i}`, text);
for (const bit of [32n, 63n, 64n]) {
  for (const delta of [-1n, 0n, 1n]) {
    const n = (1n << bit) + delta;
    add(`boundary-${bit}-${delta}`, n.toString());
    add(`boundary-negative-${bit}-${delta}`, (-n).toString());
  }
}
const wide = 10n ** 400n + 0x123456789abcdef0n;
add('wide-decimal', wide.toString());
add('wide-negative', (-wide).toString());
add('wide-hex', `0x${wide.toString(16)}`);
assert.equal(oracle(wide.toString()), '0x12345678_0x9abcdef0');
assert.equal(oracle((-wide).toString()), '0xedcba987_0x65432110');
assert.equal(oracle(''), '0x00000000_0x00000000');
assert.equal(oracle('0x'), null);

const integration = [
  { value: '-4294967294', key: '0xffffffff_0x00000002', vendor: 4318, name: 'Fixture; discrete' },
  { value: '1311768467463790320', key: '0x12345678_0x9abcdef0', vendor: 4098, name: 'Fixture integrated' },
  { value: '0x1junk', key: '0x00000000_0x00000001', vendor: 4318, name: 'Invalid row' },
];
for (const [i, item] of integration.entries()) {
  const { value, key, vendor, name } = item;
  item.input = `E;pid_17_luid_${key}_phys_0_eng_0_engtype_3D;23\r\nD; \t${value} ;${vendor};4096;${name}\r\n`;
  item.label = `joined-device-${i}`;
  add(item.label, value);
  const joined = i < 2;
  assert.deepEqual(parser(item.input), {
    adapters: [{ nvidia: joined && vendor === 4318, sample: {
      name: joined ? name : 'GPU', vendor: 'windows', busyPercent: 23, memoryUsed: null,
      memoryTotal: joined ? 4096 : null, unified: false,
    } }],
    apps: [{ pid: 17, busyPercent: 23, memory: null }],
  });
}

const fixedCount = cases.length;
let state = Number(seed) >>> 0;
function word() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
function pick(n) { return (word() >>> 8) % n; }
const padding = Array.from(whitespace);
// Captured from the integer AdapterLuid cells of the Windows registry collector.
const capturedCounters = ['0', '72861', '85761', '85820'];
for (let i = 0; i < Number(count); i++) {
  const label = `seed-${i}`;
  if (i < capturedCounters.length) {
    const index = (i + (Number(seed) >>> 0)) % capturedCounters.length;
    add(label, capturedCounters[index], 'captured-counter');
    continue;
  }
  if (i % 4 === 0) {
    // PowerShell emits these signed 64-bit counters as locale-independent decimal strings.
    const signed = BigInt.asIntN(64, (BigInt(word()) << 32n) | BigInt(word()));
    add(label, signed.toString(), 'counter-i64');
    continue;
  }
  const [radix, prefix] = [[10, ''], [16, '0x'], [8, '0o'], [2, '0b']][pick(4)];
  const alphabet = '0123456789abcdef'.slice(0, radix);
  const width = [1 + pick(36), 45 + pick(440), pick(7)][pick(3)];
  let digits = Array.from({ length: width }, () => alphabet[pick(radix)]).join('');
  if (pick(3) === 0) digits = digits.toUpperCase();
  const sign = radix === 10 || pick(7) === 0 ? ['', '+', '-'][pick(3)] : '';
  let text = sign + (pick(2) ? prefix.toUpperCase() : prefix) + digits;
  const group = i % 4 === 3 ? 'grammar-perturbation' : 'radix-words';
  if (group === 'grammar-perturbation') {
    const pos = pick(text.length + 1);
    text = text.slice(0, pos) + ['_', '+', '-', 'g', ' ', '\u200b', '\0', '😀', '.', 'e'][pick(10)] + text.slice(pos);
  }
  if (pick(3) === 0) text = padding[pick(padding.length)] + text + padding[pick(padding.length)];
  add(label, text, group);
}

const wire = text => Buffer.from(text, 'utf8').toString('hex');
const native = cases.filter(({ text }) => text.isWellFormed());
if (mode === 'cases') {
  const output = execFileSync(executable, [lane], {
    input: native.map(({ text }) => wire(text) + '\n').join(''),
    encoding: 'utf8', maxBuffer: 32 * 1024 * 1024,
  }).trimEnd().split('\n');
  assert.equal(output.length, native.length);
  for (const [i, { name, expected }] of native.entries()) {
    assert.equal(output[i], expected ?? '-', name);
  }
  for (const item of integration) {
    const row = native.findIndex(({ name }) => name === item.label);
    const joinWithLane = injectedParser(input => {
      assert.equal(input, item.value);
      return output[row] === '-' ? null : output[row];
    });
    assert.deepEqual(joinWithLane(item.input), parser(item.input), item.label);
  }
  const nativeFixed = native.filter(({ group }) => group === 'fixed').length;
  const populations = {};
  for (const { group } of cases.slice(fixedCount)) populations[group] = (populations[group] ?? 0) + 1;
  console.log(`oracle: ${fixedCount} fixed + ${count} seeded; ${JSON.stringify(populations)}`);
  console.log(`${lane}: ${nativeFixed} fixed + ${native.length - nativeFixed} seeded, 0 diffs, ${cases.length - native.length} UTF-16 exclusions, 3 D/E joins`);
} else if (mode === 'mutants') {
  const mutants = [
    ['bounded-signed-parser', 'outside-i64', 'const hex =', 'if (BigInt(signed) !== BigInt.asIntN(64, BigInt(signed))) return null; const hex ='],
    ['swapped-halves', 'word-order', '${hex(value >> 32n)}_${hex(value & 0xffffffffn)}', '${hex(value & 0xffffffffn)}_${hex(value >> 32n)}'],
    ['unpadded-hex', 'padding', ".padStart(8, '0')", ''],
    ['accept-prefix-junk', 'hex-junk', 'BigInt(signed)', "BigInt(signed.replace(/^(0x[0-9a-f]+).*$/i, '$1'))"],
    ['empty-is-null', 'empty', 'try {', "try { if (signed.trim() === '') return null;"],
  ];
  for (const [name, witness, from, to] of mutants) {
    assert.equal(source.split(from).length, 2, name);
    const { text, expected } = cases.find(item => item.name === witness);
    assert.notEqual(compile(source.replace(from, to), 'luidKey')(text), expected, name);
    console.log(`mutant killed: ${name} (${witness})`);
  }
} else if (mode === 'perf') {
  const populations = {
    counter: native.filter(({ group }) => group === 'counter-i64' || group === 'captured-counter').slice(0, 1024),
    wide: native.filter(({ text, expected }) => text.length >= 200 && expected !== null).slice(0, 1024),
    rejected: native.filter(({ text, expected }) => text.length >= 3 && expected === null).slice(0, 1024),
  };
  for (const [name, rows] of Object.entries(populations)) {
    assert(rows.length > 0, name);
    console.log(JSON.stringify({ name, rows: rows.map(({ text }) => wire(text)) }));
  }
} else {
  throw new Error(`unknown mode ${mode}`);
}
