import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const blob = readFileSync(process.argv[2], 'utf8');
const source = blob.match(/^function countLines\(text: string\): number \{[\s\S]*?^\}/m)?.[0];
assert.ok(source, 'countLines declaration missing');
const countLines = vm.runInNewContext(`(${source.replace('(text: string): number', '(text)')})`);

const fixed = [
  ['', 0], ['\r', 1], ['\n', 1], ['\r\n', 1], ['\r\r', 1],
  ['\n\n', 2], ['a\n\nb\n\n', 4], ['a\nb', 2], ['a\n\n\n', 3],
  ['e\u0301😀\n𐐷', 2], ['a\u2028b\u2029c', 1], ['\0\r😀', 1],
  ['😀'.repeat(32768), 1], ['\n'.repeat(65536), 65536],
];
for (const [text, expected] of fixed) assert.equal(countLines(text), expected);

const mutants = {
  wrongEmpty: text => text === '' ? 1 : countLines(text),
  unconditionalFinal: text => text === '' ? 0 : text.split('\n').length,
  crTerminator: text => countLines(text.replaceAll('\r', '\n')),
  distinctLfRuns: text => countLines(text.replace(/\n+/g, '\n')),
};
for (const [name, mutant] of Object.entries(mutants)) {
  const witness = fixed.find(([text, expected]) => mutant(text) !== expected);
  assert.ok(witness, `surviving mutant: ${name}`);
  console.error(`KILL ${name} ${JSON.stringify(witness[0])}`);
}

let seed = 0x41484b01;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const alphabet = ['a', '\n', '\n', '\r', 'é', '\u0301', '😀', '\u2028', '\u2029', '\0'];
function emit(text) {
  console.log(`${Buffer.from(text).toString('hex')}\t${countLines(text)}`);
}
for (const [text] of fixed) emit(text);
for (let i = 0; i < 20000; i++) {
  let text = '';
  const length = next() % 97;
  for (let j = 0; j < length; j++) text += alphabet[next() % alphabet.length];
  emit(text);
}
console.error(`seed=0x41484b01 fixed=${fixed.length} seeded=20000 mutants=4`);
