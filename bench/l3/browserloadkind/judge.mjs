import { readFileSync } from 'node:fs';

const cut = readFileSync(process.argv[2], 'utf8')
  .replace('export function loadErrorKind(code: number): LoadErrorKind', 'function loadErrorKind(code)');
const loadErrorKind = new Function(cut + '\nreturn loadErrorKind;')();

const special = new Map([
  ['+zero', 0],
  ['-zero', -0],
  ['nan', NaN],
  ['+inf', Infinity],
  ['-inf', -Infinity],
]);
const named = new Map([
  [-105, 'dns'], [-137, 'dns'], [-106, 'offline'],
  [-102, 'refused'], [-101, 'refused'], [-100, 'refused'], [-104, 'refused'], [-109, 'refused'],
  [-118, 'timeout'], [-7, 'timeout'],
]);
const fractional = new Map([
  [-299.5, 'generic'], [-299.00000000000006, 'generic'],
  [-298.99999999999994, 'cert'], [-298.5, 'cert'], [-250.25, 'cert'],
  [-200.5, 'cert'], [-200.00000000000003, 'cert'],
  [-199.99999999999997, 'generic'], [-199.5, 'generic'],
  [-105.5, 'generic'], [-7.125, 'generic'],
]);
const bits = new DataView(new ArrayBuffer(8));
const lines = [];

function emit(label, input, expected) {
  const code = typeof input === 'string' ? special.get(input) : input;
  const actual = loadErrorKind(code);
  if (expected !== undefined && actual !== expected) {
    throw new Error(`${label}: fixed expectation ${expected}, oracle returned ${actual}`);
  }
  bits.setFloat64(0, code);
  const wire = typeof input === 'string' ? input : bits.getBigUint64(0).toString(16).padStart(16, '0');
  lines.push(`${label}\t${wire}\t${actual}`);
}

for (let code = -350; code <= 10; code++) {
  const expected = named.get(code) ?? (code >= -299 && code <= -200 ? 'cert' : 'generic');
  emit(`integer-${code}`, code, expected);
}
for (const [code, expected] of fractional) emit(`fraction-${code}`, code, expected);
for (const tag of special.keys()) emit(`special-${tag}`, tag, 'generic');

const seed = 0xafcf2f76;
let state = seed;

function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const aliases = [...named.keys()];
const edges = [-300, -299, -200, -199];
const specialTags = [...special.keys()];
for (let i = 0; i < 20000; i++) {
  const index = next();
  const offset = next();
  let code;
  switch (i % 6) {
    case 0: code = aliases[index % aliases.length]; break;
    case 1: code = edges[index % edges.length] + (offset % 5) - 2; break;
    case 2: code = edges[index % edges.length] + ((offset % 2047) - 1023) / 1024; break;
    case 3: code = aliases[index % aliases.length] + ((offset % 2047) - 1023) / 1024; break;
    case 4: code = (index | 0) / (1 + offset % 1024); break;
    case 5: code = specialTags[index % specialTags.length]; break;
  }
  emit('seeded', code);
}

process.stderr.write(`seed=0x${seed.toString(16)}\n`);
process.stdout.write(lines.join('\n') + '\n');
