import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [viewPath, sharedPath, countText] = process.argv.slice(2);
const shared = readFileSync(sharedPath, 'utf8').split('\n');
assert.equal(shared[56], 'export const CHROME_TEXT_MAX = 4000;');
const limit = Number(shared[56].match(/= (\d+);$/)[1]);
const view = readFileSync(viewPath, 'utf8').split('\n').slice(424, 434).join('\n');
const compile = (source) => vm.runInNewContext(stripTypeScriptTypes(
  '(CHROME_TEXT_MAX, currentId, streamId, chrome) => {\n' + source + '\nreturn sendText;\n}',
));
const original = compile(view);
const textOf = (length, changes = []) => {
  const units = new Uint16Array(length).fill(0x0061);
  for (const [index, unit] of changes) units[index] = unit;
  return String.fromCharCode(...units);
};

function record(factory, text, currentId = 'tab', streamId = 'stream') {
  const chunks = [];
  factory(limit, currentId, streamId, { input(message) {
    assert.equal(message.id, currentId);
    assert.equal(message.streamId, streamId);
    assert.equal(message.kind, 'text');
    assert(message.params.text.length > 0 && message.params.text.length <= limit, 'invalid chunk length');
    chunks.push(message.params.text);
  } })(text);
  if (currentId && streamId) assert.equal(chunks.join(''), text);
  else assert.equal(chunks.length, 0);
  return chunks;
}

const fixed = [
  ['empty', '', []],
  ['below-limit', textOf(3999), [3999]],
  ['exact-limit-final-high', textOf(4000, [[3999, 0xd800]]), [4000]],
  ['below-high-range', textOf(4001, [[3999, 0xd7ff]]), [4000, 1]],
  ['high-followed-by-ordinary', textOf(4001, [[3999, 0xd800]]), [3999, 2]],
  ['pair-at-limit', textOf(4001, [[3999, 0xdbff], [4000, 0xdfff]]), [3999, 2]],
  ['low-at-limit', textOf(4001, [[3999, 0xdc00]]), [4000, 1]],
  ['two-full-chunks', textOf(8000), [4000, 4000]],
  ['second-boundary', textOf(8001, [[7999, 0xd800]]), [4000, 3999, 2]],
  ['two-adjustments', textOf(8001, [[3999, 0xd800], [7998, 0xdbff]]), [3999, 3999, 3]],
  ['final-lone-high', textOf(8001, [[8000, 0xdbff]]), [4000, 4000, 1]],
  ['missing-tab', 'hello', [], '', 'stream'],
  ['missing-stream', 'hello', [], 'tab', ''],
  ['missing-both', 'hello', [], '', ''],
];
for (const [name, text, lengths, tab, stream] of fixed) {
  assert.deepEqual(record(original, text, tab, stream).map((chunk) => chunk.length), lengths, name);
}
const condition = 'to < text.length && last >= 0xd800 && last <= 0xdbff';
const mutants = [
  ['retreat-final-chunk', 'last >= 0xd800 && last <= 0xdbff', 'exact-limit-final-high'],
  ['retreat-low-surrogate', 'to < text.length && last >= 0xd800 && last <= 0xdfff', 'low-at-limit'],
  ['require-following-low', condition + ' && text.charCodeAt(to) >= 0xdc00 && text.charCodeAt(to) <= 0xdfff',
    'high-followed-by-ordinary'],
];
assert(view.includes(condition));
for (const [name, predicate, witness] of mutants) {
  const [, text, lengths] = fixed.find(([name]) => name === witness);
  const mutant = compile(view.replace(condition, predicate));
  if (name === 'retreat-final-chunk') {
    assert.throws(() => record(mutant, text), /invalid chunk length/);
  } else {
    assert.notDeepEqual(record(mutant, text).map((chunk) => chunk.length), lengths, name);
  }
  console.error(`KILLED ${name}: ${witness}`);
}

function emit(text, tab = 'tab', stream = 'stream') {
  const expected = record(original, text, tab, stream)
    .map((chunk) => Buffer.from(chunk, 'utf16le').toString('hex') + ';').join('');
  process.stdout.write(`${+Boolean(tab)}${+Boolean(stream)} ${Buffer.from(text, 'utf16le').toString('hex')}\t${expected}\n`);
}

let state = 0xa73457e1;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
for (const [, text, , tab, stream] of fixed) emit(text, tab, stream);
for (let i = 0; i < Number(countText); i++) {
  const size = i % 16 === 0 ? 3990 + random() % 8020 : random() % 129;
  const units = new Uint16Array(size);
  for (let at = 0; at < size; at++) units[at] = random() & 0xffff;
  emit(String.fromCharCode(...units));
}
console.error(`CASES fixed=${fixed.length} random=${countText} seed=0xa73457e1`);
