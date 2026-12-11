import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(process.argv[2], 'utf8');
const first = source.indexOf('function isAssignment(token: string): boolean {');
const last = source.indexOf('\n}\n', first);
if (first < 0 || last < 0) throw new Error('Pinned isAssignment declaration is missing');
const declaration = source.slice(first, last + 2);

function oracle(method) {
  return new Function(`${stripTypeScriptTypes(method)}\nreturn isAssignment;`)();
}

const fixed = [
  ['', false], ['=', false], ['=A', false], ['A', false], ['A=', true], ['A==', true],
  ['A=\u{1F600}\u0000\uD800', true], ['A\u{1F600}=', false], ['A\uD800=', false],
  ['a0=', true], ['Z9=', true], ['9a=', false], ['_=', true], ['__=v', true],
  ['A_=', true], ['@=', false], ['[=', false], ['`=', false], ['{=', false],
  ['A/=', false], ['A:=', false], ['A\u0000=', false], ['\u0000A=', false],
  ['A\n=', false], ['é=', false], ['Ａ=', false], ['A =', false], ['A==z', true],
  ['z'.repeat(4096) + '=', true], ['z'.repeat(4096), false],
  ['!' + 'z'.repeat(4096) + '=', false], ['z'.repeat(4096) + '!=', false],
  ['A=' + '\uDFFF='.repeat(2048), true],
];
const seed = 0xaf7526d1;
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const letter = () => 'AZaz_'[random() % 5];
const nameUnit = () => 'AZaz_09'[random() % 7];
const arbitrary = () => String.fromCharCode(random() & 0xffff);
const sample = (length, unit) => Array.from({length}, unit).join('');

const cases = fixed.map(([token]) => token);
for (let index = 0; index < 20_000; index++) {
  const length = random() % 67;
  const name = letter() + sample(length, nameUnit);
  const value = sample(random() % 67, arbitrary);
  const at = random() % name.length;
  switch (index % 8) {
    case 0: cases.push(name + '=' + value); break;
    case 1: cases.push(sample(length, arbitrary)); break;
    case 2: cases.push(name.slice(0, at) + '!' + name.slice(at) + '=' + value); break;
    case 3: cases.push(name); break;
    case 4: cases.push('0' + name + '=' + value); break;
    case 5: cases.push('=' + value); break;
    case 6: cases.push(name + '='); break;
    default: cases.push(sample(length, arbitrary) + '=' + value);
  }
}
const recognize = oracle(declaration);
const results = cases.map((token, index) => {
  const result = recognize(token);
  const witness = index < fixed.length ? fixed[index][1] : /^[A-Za-z_][A-Za-z_0-9]*=/.test(token);
  if (result !== witness) throw new Error(`Unexpected original at row ${index}`);
  return result;
});
const mutations = [
  ['first-digit', 'index > 0 && code >= 48', 'code >= 48'],
  ['underscore', ' || code === 95', ''],
  ['upper-Z', 'code <= 90', 'code < 90'],
  ['upper-z', 'code <= 122', 'code < 122'],
  ['upper-9', 'code <= 57', 'code < 57'],
  ['empty-value', 'if (equal <= 0)', 'if (equal <= 0 || equal === token.length - 1)'],
];
const killed = mutations.map(([name, from, to]) => {
  if (declaration.split(from).length !== 2) throw new Error(`Mutation anchor changed: ${name}`);
  const mutant = oracle(declaration.replace(from, to));
  const witness = cases.findIndex((token, index) => mutant(token) !== results[index]);
  if (witness < 0) throw new Error(`Surviving mutant: ${name}`);
  return [name, witness];
});
const hex = token => Array.from({length: token.length},
  (_, i) => token.charCodeAt(i).toString(16).padStart(4, '0')).join('');
console.log(JSON.stringify({seed, killed, cases: cases.map(hex), results}));
