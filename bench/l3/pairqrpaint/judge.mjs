import assert from 'node:assert/strict';
import { readFileSync, writeSync } from 'node:fs';
import vm from 'node:vm';

const blob = readFileSync(process.argv[2], 'utf8');
const source = blob.match(/^function pairingQr\(link: string, target = 176\): HTMLCanvasElement \| null \{[\s\S]*?^\}/m)?.[0];
assert.ok(source, 'pairingQr declaration missing');
const js = source.replace('link: string', 'link').replace(': HTMLCanvasElement | null', '');

const tags = { start: 1, end: 2, scale: 3, color: 4, rect: 5, read: 6 };
let current;
let emit;
function fixtureModule(row, col) {
  const { count, kind, seed } = current;
  assert.ok(row >= 0 && row < count && col >= 0 && col < count);
  switch (kind) {
    case 'single': return row === 1 && col === 3;
    case 'light': return false;
    case 'dark': return true;
    case 'corners': return (row === 0 || row === count - 1) && (col === 0 || col === count - 1);
    case 'asymmetric': return row === 2 || col === count - 3;
    default: {
      const value = Math.imul(row + 1, 0x85ebca6b) ^ Math.imul(col + 1, 0xc2b2ae35) ^ seed;
      return ((value ^ (value >>> 15)) >>> 0) % 13 < 4;
    }
  }
}
const context = {
  scale(x, y) { emit(tags.scale, x, y); },
  set fillStyle(color) {
    assert.ok(color === '#ffffff' || color === '#000000');
    emit(tags.color, color === '#ffffff' ? 0 : 1);
  },
  fillRect(x, y, width, height) { emit(tags.rect, x, y, width, height); },
};
const canvas = {
  style: {},
  setAttribute() {},
  getContext(type) {
    assert.equal(type, '2d');
    emit(tags.start, current.count, Number.parseInt(this.style.width, 10),
         Math.max(3, Math.floor(current.target / (current.count + 8))), current.scale);
    return context;
  },
};
const qr = {
  addData() {},
  make() {},
  getModuleCount() { return current.count; },
  isDark(row, col) {
    const dark = fixtureModule(row, col);
    emit(tags.read, row, col, Number(dark));
    return dark;
  },
};
const sandbox = vm.createContext({
  qrcode: () => qr,
  window: { get devicePixelRatio() { return current.scale; } },
  document: { createElement: () => canvas },
  t: key => key,
});
const compile = code => vm.runInContext(`(${code})`, sandbox);
const original = compile(js);

const fixed = [
  { count: 21, target: 176, scale: 2, kind: 'single' },
  { count: 21, target: 176, scale: 1, kind: 'light' },
  { count: 21, target: 240, scale: 3, kind: 'dark' },
  { count: 25, target: 176, scale: 2, kind: 'corners' },
  { count: 29, target: 240, scale: 3, kind: 'asymmetric' },
  { count: 177, target: 176, scale: 2, kind: 'light' },
  { count: 177, target: 240, scale: 4, kind: 'dark' },
  { count: 177, target: 240, scale: 1, kind: 'asymmetric' },
];
function paint(fn, fixture) {
  current = fixture;
  assert.equal(fn('synthetic', fixture.target), canvas);
  emit(tags.end);
}

function capture(fn, fixture) {
  const events = [];
  emit = (...fields) => events.push(fields);
  paint(fn, fixture);
  return events;
}
const witness = capture(original, fixed[0]);
assert.deepEqual(witness.slice(0, 5), [
  [tags.start, 21, 174, 6, 2], [tags.scale, 2, 2], [tags.color, 0],
  [tags.rect, 0, 0, 174, 174], [tags.color, 1],
]);
assert.deepEqual(witness.filter(([tag]) => tag === tags.rect).slice(1), [[tags.rect, 42, 30, 6, 6]]);
const light = capture(original, fixed[1]);
assert.deepEqual(light.filter(([tag]) => tag === tags.color), [[tags.color, 0], [tags.color, 1]]);
assert.equal(light.filter(([tag]) => tag === tags.rect).length, 1);

const mutants = {
  transpose: ['(x + 4) * cell, (y + 4) * cell', '(y + 4) * cell, (x + 4) * cell'],
  noQuietZone: ['(x + 4) * cell, (y + 4) * cell', 'x * cell, y * cell'],
  doubleScale: ['(x + 4) * cell, (y + 4) * cell, cell, cell',
                '(x + 4) * cell * scale, (y + 4) * cell * scale, cell * scale, cell * scale'],
  noBackground: ['context.fillRect(0, 0, size, size);', ''],
};
for (const [name, [needle, replacement]] of Object.entries(mutants)) {
  assert.equal(js.split(needle).length, 2, name);
  assert.notDeepEqual(capture(compile(js.replace(needle, replacement)), fixed[0]), witness, name);
  console.error(`KILL ${name} fixture=0`);
}

const chunk = Buffer.alloc(65536);
let used = 0;
function flush() {
  let offset = 0;
  while (offset < used) offset += writeSync(1, chunk, offset, used - offset);
  used = 0;
}
emit = (...words) => {
  for (const word of words) {
    if (used === chunk.length) flush();
    chunk.writeUInt16LE(word, used);
    used += 2;
  }
};

let seed = 0x41485701;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
for (const fixture of fixed) paint(original, fixture);
for (let i = 0; i < 20000; i++) {
  const count = 21 + 4 * (next() % (i % 64 === 0 ? 40 : 4));
  const target = next() % 2 === 0 ? 176 : 240;
  const scale = 1 + (next() % 8);
  paint(original, { count, target, scale, seed: next(), kind: 'seeded' });
}
emit(0);
flush();
console.error(`seed=0x41485701 fixed=${fixed.length} seeded=20000 mutants=4`);
