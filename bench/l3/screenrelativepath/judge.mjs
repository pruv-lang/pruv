import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';

const text = readFileSync(process.argv[2], 'utf8');
const signature = 'export function relativePath(raw: string): string | null {';
if (!text.startsWith(signature + '\n') || !text.endsWith('\n}\n')) {
  throw new Error('pinned relativePath signature or cut changed');
}
const oracle = runInNewContext(
  text.replace(signature, 'function relativePath(raw) {') + '\nrelativePath;',
);

const fixed = [
  ['empty', ''], ['dot', '.'], ['dot-then-dot', './.'], ['dots-mixed', '.\\./.'],
  ['padded-dot', ' . '], ['padded-parent', 'a/ .. /b'], ['suffix-dot', 'name.'],
  ['three-dots', '...'], ['dotted-name', 'a..b'], ['drop-dot', 'dir/./file'],
  ['multiple-dots', './dir/./sub\\.\\file/.'], ['parent-after-dir', 'dir/../file'],
  ['parent-only', '..'], ['parent-at-end', 'dir/..'],
  ['upper-drive-relative', 'Z:foo'], ['lower-drive-absolute', 'c:\\foo'],
  ['upper-drive-only', 'A:'], ['leading-slash', '/foo'], ['leading-backslash', '\\foo'],
  ['unc', '\\\\host\\share\\file'], ['later-colon', 'images/a:b'],
  ['digit-colon', '1:foo'], ['non-ascii-colon', 'Å:foo'], ['long-colon', 'az:foo'],
  ['repeated', 'a//b'], ['mixed-repeat', 'a/\\b'], ['trailing', 'a/'],
  ['trailing-backslash', 'a\\'], ['mixed', 'a\\b/c\\d'],
  ['embedded-nul', 'a/ba\0r/z'], ['late-nul', 'dir/'.repeat(128) + 'leaf\0'],
  ['bom', '\ufeff'], ['bom-segment', 'x/\ufeff/y'], ['nel', '\u0085'],
  ['nel-segment', 'x/\u0085/y'], ['mongolian-separator', 'x/\u180e/y'],
  ['bom-edge-kept', '\ufeffa/\ufeffb\ufeff'], ['trim-output', '  name  '],
  ['whitespace-kept', '\tname \n/ sub\r'], ['line-separator-kept', 'a\u2028/b\u2029'],
  ['scalar-widths', 'a/é/한/🧪'], ['combining', 'A/e\u0301/é'],
  ['controls-kept', '\x01/\x1f\x7f/\u009f'], ['late-parent', 'dir/'.repeat(128) + '..'],
  ['late-empty', 'dir/'.repeat(128) + '/leaf'], ['late-blank', 'dir/'.repeat(128) + '\t\ufeff/leaf'],
];
const trimScalars = [
  9, 10, 11, 12, 13, 32, 0xa0, 0x1680,
  ...Array.from({length: 11}, (_, i) => 0x2000 + i),
  0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff,
];
for (const cp of trimScalars) {
  fixed.push([`blank-u${cp.toString(16)}`, `x/${String.fromCodePoint(cp)}/y`]);
}

const seed = 0x6e4d2005;
let state = seed;
function draw(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}
const pick = values => values[draw(values.length)];
const names = ['file.txt', 'a', '…', '...', ' . ', ' .. ', ' 😃 ', '한', 'É', 'e\u0301',
  ' x:y', ' a', '\ufeffa', 'a\t', '\u0085', '\u180e', '\x01'];
const others = [...names, '', '.', '..', ':', '\0', '\\', '/', '\u2004', '\ufeff'];
const early = ['/', '\\', 'C:', 'z:', '\\\\host\\', '\0'];
const late = ['/..', '//tail', '/\t\ufeff/leaf', '/leaf\0', '\\'];
function scalar() {
  let cp = draw(0x110000 - 0x800);
  if (cp >= 0xd800) cp += 0x800;
  return String.fromCodePoint(cp);
}
function seeded(group) {
  const depth = 1 + draw(20);
  let path = pick(names);
  for (let i = 1; i < depth; i++) {
    const next = pick(names);
    path += pick(['/', '\\']) + (draw(4) === 0 ? './' : '') + next;
  }
  if (group === 'valid') return path;
  if (group === 'early-invalid') return pick(early) + path;
  if (group === 'late-invalid') return path + pick(late);
  let arbitrary = '';
  for (let i = 0; i < depth; i++) arbitrary += draw(4) === 0 ? scalar() : pick(others);
  return arbitrary;
}

const witness = new Map([
  ['empty', null], ['drop-dot', 'dir/file'], ['parent-after-dir', null],
  ['padded-parent', 'a/ .. /b'], ['later-colon', 'images/a:b'],
  ['bom-segment', null], ['nel-segment', 'x/\u0085/y'],
  ['trim-output', '  name  '], ['scalar-widths', 'a/é/한/🧪'],
]);

function isScalarText(input) {
  for (const c of input) {
    const point = c.codePointAt(0);
    if (0xd800 <= point && point <= 0xdfff) return false;
  }
  return true;
}

function emit(group, label, input) {
  if (!isScalarText(input)) throw new Error(`out-of-domain string: ${label}`);
  const result = oracle(input);
  if ((witness.has(label) && witness.get(label) !== result)
      || (group === 'valid' && result === null)
      || (group.endsWith('-invalid') && result !== null)
      || (result !== null && typeof result !== 'string')) {
    throw new Error(`unexpected oracle result for ${label}: ${JSON.stringify(result)}`);
  }
  const expected = result === null ? 'null' : '+' + Buffer.from(result).toString('hex');
  const wire = Buffer.from(input).toString('hex');
  return `${group}\t${label}\t${wire}\t${expected}`;
}

const groups = ['valid', 'early-invalid', 'late-invalid', 'arbitrary'];
const rows = fixed.map(([label, input]) => emit('fixed', label, input));
for (let i = 0; i < 20_000; i++) {
  const group = groups[i % groups.length];
  rows.push(emit(group, `seeded-${i}`, seeded(group)));
}
console.error(`Seed 0x${seed.toString(16)}; ${fixed.length} fixed; 20,000 seeded`);
process.stdout.write(rows.join('\n') + '\n');
