import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(process.argv[2], 'utf8');
const seed = 0xafbfc775;
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const bits = n => {
  const buffer = Buffer.alloc(8);
  buffer.writeDoubleBE(n);
  return buffer.toString('hex');
};
const fields = values => values.map(bits).join(' ');
const [helpers, previewLine, releaseLine, ratioLine] = source.split('\n// --- judge cut ---\n');

function evaluate(text, preview = previewLine, release = releaseLine) {
  return new Function(`
    let scroll;
    ${stripTypeScriptTypes(text)}
    function drag(left, top, g) {
      scroll = { scrollLeft: left, scrollTop: top };
      return dragDelta(g);
    }
    function storedRatio(g, view) {
      ${ratioLine}
      return g.ratio;
    }
    function preview(g, view, base, dx, dy) {
      ${preview}
      return next;
    }
    function release(g, view, base, dx, dy, shift) {
      ${release}
      return raw;
    }
    return { drag, resizedRect, storedRatio, preview, release };
  `)();
}

const api = evaluate(helpers);
const dragFields = ['scrollX', 'scrollY', 'clientX', 'clientY', 'startX', 'startY', 'l', 'r', 't', 'b', 'viewW', 'viewH'];
function dragCase({ name, scroll = [0, 0], values, expected }, candidate = api) {
  const { l, r, t, b, ...g } = Object.fromEntries(dragFields.map((key, i) => [key, values[i]]));
  g.group = { l, r, t, b };
  const { dx, dy } = candidate.drag(...scroll, g);
  return [name, 'drag ' + fields([...scroll, ...values]), [dx, dy], expected];
}

const corners = ['nw', 'ne', 'sw', 'se'];
function resizeCase({ name, base, dir, delta, ratio, stage, shift, kind, starting, expected }, candidate = api) {
  const [x, y, w, h] = base;
  const rect = { x, y, w, h };
  let out;
  if (stage) {
    const [storedW, storedH] = starting;
    const view = { card: { kind, w: storedW, h: storedH } };
    const g = { dir, shift: stage === 'preview' ? shift : !shift };
    const stored = api.storedRatio(g, view);
    assert.equal(stored, storedW / Math.max(1, storedH));
    ratio = shift && kind === 'image' ? stored : 0;
    out = stage === 'preview'
      ? candidate.preview(g, view, rect, ...delta)
      : candidate.release(g, view, rect, ...delta, shift);
  } else {
    out = candidate.resizedRect(rect, dir, ...delta, ratio);
  }
  return [name, 'resize ' + dir + ' ' + fields([...base, ...delta, ratio]), [out.x, out.y, out.w, out.h], expected];
}

function emit([name, input, output, expected]) {
  if (expected) assert.deepEqual(output, expected, name);
  assert.ok(output.every(Number.isFinite), name);
  console.log([name, input, fields(output)].join('\t'));
}

const drag = [
  { name: 'required-independent-clips', values: [0, 0, 100, -100, 0, 0, 10, 90, 8, 108, 100, 100], expected: [10, -8] },
  { name: 'both-equal-strict-fit', values: [0, 0, 35, 50, 0, 0, 10, 110, 10, 110, 100, 100], expected: [35, 50] },
  { name: 'y-fit-only', values: [0, 0, 35, 50, 0, 0, 10, 111, 10, 90, 100, 100], expected: [35, 10] },
  { name: 'both-larger-origin', values: [0, 0, -35, -50, 0, 0, 10, 130, 6, 120, 100, 100], expected: [-10, -6] },
  { name: 'stationary-scroll-overhang', scroll: [65.5, 80.25], values: [60, 90, 7, 8, 7, 8, 45, 80, 120, 180, 100, 70], expected: [5.5, -9.75] },
  { name: 'zero-origin', values: [0, 0, -1, -2, 0, 0, 0, 90, 0, 90, 100, 100], expected: [0, 0] },
  { name: 'negative-zero-origin', scroll: [-0, -0], values: [0, 0, -0, -0, 0, 0, 0, 101, 0, 102, 100, 100], expected: [-0, -0] },
];

const base = [30, 40, 100, 80];
const resize = [
  { name: 'width-first-tie', base, dir: 'nw', delta: [-25, 20], ratio: 2, expected: [5, 57.5, 125, 62.5] },
  { name: 'height-first', base, dir: 'se', delta: [4, 40], ratio: 2, expected: [30, 40, 240, 120] },
  { name: 'signed-zero-anchors', base: [-0, -0, 100, 80], dir: 'se', delta: [0, 0], ratio: 0, expected: [-0, -0, 100, 80] },
];
for (const dir of corners) {
  resize.push(
    { name: `free-${dir}`, base, dir, delta: [21.25, -17.5], ratio: 0 },
    { name: `minimum-${dir}`, base, dir, delta: [dir.endsWith('w') ? 1000 : -1000, dir.startsWith('n') ? 1000 : -1000], ratio: 0 },
    { name: `production-ratio-${dir}`, base, dir, delta: [-19.5, 21.25], ratio: base[2] / base[3] },
  );
}
for (const stage of ['preview', 'release']) {
  for (const kind of ['image', 'note']) {
    for (const shift of [false, true]) {
      resize.push({
        name: `${stage}-${kind}-${shift}`,
        base, dir: 'nw', delta: [-25, 20], stage, shift, kind, starting: [160, 80],
        expected: shift && kind === 'image' ? [5, 57.5, 125, 62.5] : [5, 60, 125, 60],
      });
    }
  }
}
drag.forEach(witness => emit(dragCase(witness)));
resize.forEach(witness => emit(resizeCase(witness)));

const mutants = [
  ['strict-to-inclusive-fit', /(< g\.view[WH])/g, text => text.replace('<', '<='), 2, dragCase, drag],
  ['missing-stay-bound', /Math\.(?:max|min)\((scroll(?:Left|Top)[^,]*), stay[XY]\)/g, '$1', 4, dragCase, drag],
  ['missing-origin-clamp', /^  d[xy] = Math\.max\(d[xy], -g\.group\.[lt]\);$/gm, '', 2, dragCase, drag],
  ['tie-switched-to-height', 'base.w >= Math.abs', 'base.w > Math.abs', 1, resizeCase, resize],
  ['wrong-opposite-edge-anchor', 'base.x + base.w - w', 'base.x - w', 1, resizeCase, resize],
];
for (const [name, pattern, replacement, count, makeCase, witnesses] of mutants) {
  assert.equal(typeof pattern === 'string' ? helpers.split(pattern).length - 1 : [...helpers.matchAll(pattern)].length, count);
  const changed = evaluate(helpers.replace(pattern, replacement));
  const witness = witnesses.find(input => fields(makeCase(input)[2]) !== fields(makeCase(input, changed)[2]));
  assert.ok(witness, name);
  console.error(`mutant ${name}: killed by ${witness.name}`);
}

const frac = () => (random() % 40001 - 20000) / 100;
const positive = () => (1 + random() % 40000) / 100;
for (let i = 0; i < 10_000; i++) {
  const w = positive(), h = positive();
  const l = positive(), t = positive();
  const scroll = [positive(), positive()];
  const values = [positive(), positive(), frac(), frac(), frac(), frac(), l, l + w, t, t + h,
    i % 3 === 0 ? w : positive(), i % 5 === 0 ? h : positive()];
  emit(dragCase({ name: 'seeded', scroll, values }));
  const bw = positive(), bh = positive();
  const ratio = i % 3 === 0 ? 0 : i % 3 === 1 ? bw / Math.max(1, bh) : positive();
  emit(resizeCase({
    name: 'seeded', base: [positive(), positive(), bw, bh],
    dir: corners[i % 4], delta: [frac(), frac()], ratio,
  }));
}
console.error(`seed=0x${seed.toString(16)} fixed=${drag.length + resize.length} seeded=20000`);
