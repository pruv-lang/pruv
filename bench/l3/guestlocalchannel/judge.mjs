import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const blob = readFileSync(process.argv[2], 'utf8');
const source = blob.match(/^export function guestLocalChannel\(channel: string\): boolean \{[\s\S]*?^\}/m)?.[0];
assert.ok(source, 'guestLocalChannel declaration missing');
const predicate = vm.runInNewContext(`(${source.replace('export ', '').replace('(channel: string): boolean', '(channel)')})`);

const fixed = [
  ['door:device.', true], ['door:device.pair', true], ['door:device.😀', true],
  ['remote:pick', true], ['door:device', false], ['door:devices.x', false],
  ['xdoor:device.x', false], ['Door:device.x', false], ['remote:pick.x', false],
  ['', false], [' remote:pick', false], ['remote:pick ', false],
  ['door:device.x ', true], ['door:device.\0\r\n', true], ['remote:pick\0', false],
  ['door:dev\0ce.x', false], ['door:device．x', false], ['remoté:pick', false],
  ['xoor:device.' + 'a'.repeat(65536), false],
  ['door:device!' + '😀'.repeat(16384), false],
  ['door:device.' + '😀'.repeat(16384), true], ['remote:picK', false],
];
for (const [text, want] of fixed) assert.equal(predicate(text), want, JSON.stringify(text));

const mutants = {
  noDot: s => s.startsWith('door:device') || s === 'remote:pick',
  foldCase: s => predicate(s.toLowerCase()),
  exactDevice: s => s === 'door:device.' || s === 'remote:pick',
  prefixPick: s => s.startsWith('door:device.') || s.startsWith('remote:pick'),
};
for (const [name, mutant] of Object.entries(mutants)) {
  const witness = fixed.find(([text, want]) => mutant(text) !== want);
  assert.ok(witness, `surviving mutant: ${name}`);
  console.error(`KILL ${name} ${JSON.stringify(witness[0])}`);
}

let seed = 0x41485801;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
function emit(text) {
  console.log(`${Buffer.from(text).toString('hex')}\t${predicate(text)}`);
}
const alphabet = ['d', '.', 'p', ':', 'A', 'e\u0301', '😀', ' ', '\0', '\n'];
const names = ['door:device.', 'remote:pick'];
for (const [text] of fixed) emit(text);
for (let i = 0; i < 20000; i++) {
  const base = names[next() % names.length];
  const position = next() % (base.length + 1);
  const ch = alphabet[next() % alphabet.length];
  let tail = '';
  const length = next() % 41;
  for (let j = 0; j < length; j++) tail += alphabet[next() % alphabet.length];
  switch (next() % 6) {
    case 0: emit(base); break;
    case 1: emit(base + tail); break;
    case 2: emit(base.slice(0, position) + ch + base.slice(position + 1)); break;
    case 3: emit(base.slice(0, position)); break;
    case 4: emit(ch + base + tail); break;
    case 5: emit(tail); break;
  }
}
console.error(`seed=0x41485801 fixed=${fixed.length} seeded=20000 mutants=4`);
