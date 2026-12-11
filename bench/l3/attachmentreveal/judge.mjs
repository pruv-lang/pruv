import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { compileFunction } from "node:vm";

const [path, seed, mode] = process.argv.slice(2);
const blob = readFileSync(path);
assert.equal(createHash("sha256").update(blob).digest("hex"),
  "b32e4fe3e6918cebf037124812f74a8792e0f026435b60239511828a6a0b3ab5");
const source = blob.toString();
const reveal = source.match(/^function revealInScroller\([\s\S]+?^}/m)[0];
const delta = reveal.match(/const delta = (.+);/)[1];
const threshold = reveal.match(/if \((.+)\) scroller\.scrollLeft/)[1];
const [rightTest, rightDiff, leftTest, leftDiff] = delta.split(/ \? | : /);
const [rightClipped] = rightTest.split(" || ");
const pin = source.match(/^    const pinned = pinLastAttachment .+;\n    if \(pinned\) revealInScroller.+;/m)[0];
const schedule = source.match(/^  const schedule = \(\) => \{ if \(!frame\) frame = requestAnimationFrame\(update\); \};$/m)[0];

function load(revealCode) {
  return compileFunction(stripTypeScriptTypes(`
    ${revealCode}
    let pinLastAttachment = true;
    let frame = 0;
    const update = () => {
      frame = 0;
      ${pin}
    };
    ${schedule}
  `) + "\nreturn schedule;", ["scroller", "requestAnimationFrame", "displacement", "shouldScroll"]);
}

const box = (left, right, width = right - left) => ({ left, right, width });
const normalBox = box(0, 100);
const frame = (item, viewport = normalBox, options = {}) => ({ item, viewport, ...options });
const upper = 1 + Number.EPSILON;
const lower = 1 - Number.EPSILON / 2;
const fixed = [
  ["visible", [frame(box(15, 70))]],
  ["left clipping", [frame(box(-7, 83)), frame(box(-7, 83))]],
  ["right clipping", [frame(box(25, 108)), frame(box(25, 108))]],
  ["equal widths", [frame(box(4, 104))]],
  ["left boundary", [frame(box(-lower, 70)), frame(box(-1, 70)), frame(box(-upper, 70))]],
  ["right boundary", [frame(box(-100, lower, 120), box(-100, 0)),
    frame(box(-100, 1, 120), box(-100, 0)), frame(box(-100, upper, 120), box(-100, 0))]],
  ["oversized item behind right edge", [frame(box(-40, 90)), frame(box(-40, 90))]],
  ["oversized already aligned", [frame(box(-50, 100)), frame(box(-50, 100)), frame(box(-50, 100))]],
  ["oversized beyond right edge", [frame(box(-40, 120)), frame(box(-40, 120))]],
  ["width changes after pinning", [frame(box(10, 90)), frame(box(10, 116)), frame(box(10, 116), box(0, 82)),
    frame(box(-34, 116), box(0, 82)), frame(box(-34, 116), box(0, 82))]],
  ["toggle before last chip", [frame(box(15, 70), normalBox, { toggle: box(-100, 110) })]],
  ["no pinned item resets pin", [frame(null), frame(box(0, 120))]],
];

const initialScroll = 37.5;
function simulate(factory, frames, displacement, shouldScroll) {
  let offset = initialScroll;
  let current;
  let pending;
  let trace;
  const item = (name, snapshot) => ({
    getBoundingClientRect() {
      const { left, right, width } = current[snapshot];
      const shift = offset - initialScroll;
      const rect = box(left - shift, right - shift, width);
      trace.push([name, rect]);
      return rect;
    },
  });
  const chip = item("chip", "item");
  const toggle = item("toggle", "toggle");
  const scroller = {
    getBoundingClientRect() {
      trace.push(["box", current.viewport]);
      return current.viewport;
    },
    get scrollLeft() {
      trace.push(["read", offset]);
      return offset;
    },
    set scrollLeft(value) {
      trace.push(["write", value]);
      offset = value;
    },
    querySelector(selector) {
      assert.equal(selector, ".att-fold-toggle");
      trace.push(["query", selector]);
      return current.toggle ? toggle : null;
    },
    querySelectorAll(selector) {
      assert.equal(selector, "#file-preview .file-preview-item:not(.hidden)");
      trace.push(["query", selector]);
      return current.item ? [{ getBoundingClientRect: () => assert.fail("picked earlier chip") }, chip] : [];
    },
  };
  const enqueue = factory(scroller, callback => {
    assert.equal(pending, undefined);
    pending = callback;
    return 1;
  }, displacement, shouldScroll);
  const traces = [];
  for (const fixture of frames) {
    current = fixture;
    trace = [];
    enqueue();
    enqueue();
    const run = pending;
    pending = undefined;
    run();
    traces.push(trace);
  }
  return { traces, offset };
}

const original = load(reveal);
const splice = load(reveal.replace(delta,
  "displacement(rect.left, rect.right, rect.width, box.left, box.right, box.width)")
  .replace(threshold, "shouldScroll(delta)"));
const directDelta = compileFunction("return " + delta, ["rect", "box"]);
const directThreshold = compileFunction("return " + threshold, ["delta"]);
const numericDelta = (il, ir, iw, bl, br, bw) => directDelta(box(il, ir, iw), box(bl, br, bw));

const view = new DataView(new ArrayBuffer(8));
function bits(value) {
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16);
}
function fromBits(word) {
  view.setBigUint64(0, BigInt("0x" + word));
  return view.getFloat64(0);
}

const checked = new Map();
const replay = mode === "replay" ? JSON.parse(readFileSync(0, "utf8")) : null;
function check(entry, args, oracle, encode, decode) {
  const key = [entry, ...args.map(bits)].join(" ");
  if (replay) {
    assert.ok(Object.hasOwn(replay, key), key);
    return decode(replay[key]);
  }
  const value = oracle(...args);
  checked.set(key, encode(value));
  return value;
}

const geometry = (...args) => check("displacement", args, numericDelta,
  value => Number.isNaN(value) ? "nan" : bits(value), word => word === "nan" ? NaN : fromBits(word));
const scroll = value => check("should_scroll", [value], directThreshold, Number, word => word === "1");
const scrollLog = trace => trace.filter(([event]) => event === "read" || event === "write");
const fixedTraces = fixed.map(([, frames]) => simulate(original, frames));
const expectedOffsets = [37.5, 30.5, 45.5, 41.5, 37.5 - upper, 37.5 + upper, 27.5, 37.5, 57.5, 71.5, 47.5, 37.5];
for (const [index, [name, frames]] of fixed.entries()) {
  const trace = fixedTraces[index];
  assert.equal(trace.offset, expectedOffsets[index], name);
  assert.deepEqual(simulate(splice, frames, geometry, scroll), trace, name);
}
for (const index of [0, 7, 11]) {
  for (const trace of fixedTraces[index].traces) assert.deepEqual(scrollLog(trace), [], fixed[index][0]);
}
for (const index of [4, 5]) {
  assert.deepEqual(fixedTraces[index].traces.map(trace => scrollLog(trace).map(([event]) => event)),
    [[], [], ["read", "write"]], fixed[index][0]);
}

let state = Number(seed) >>> 0;
const next = () => state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
for (let index = 0; index < 20_000; index++) {
  const left = (next() - 2 ** 31) / 2 ** 15;
  const width = 20 + next() / 2 ** 24;
  const itemLeft = left + (next() - 2 ** 31) / 2 ** 24;
  const itemWidth = 20 + next() / 2 ** 24;
  const change = (next() - 2 ** 31) / 2 ** 27;
  const fixtures = [
    frame(box(itemLeft, itemLeft + itemWidth, itemWidth), box(left, left + width, width)),
    frame(box(itemLeft, itemLeft + itemWidth + change, itemWidth + change), box(left, left + width, width)),
  ];
  assert.deepEqual(simulate(splice, fixtures, geometry, scroll), simulate(original, fixtures), `seeded case ${index}`);
}

if (replay) {
  console.error(`ALF: replayed ${fixed.length} fixed and 20000 seeded scroll sequences`);
} else {
  const mutants = [
    ["left first", reveal.replace(delta, `${leftTest} ? ${leftDiff} : ${rightTest} ? ${rightDiff} : 0`)],
    ["missing oversized case", reveal.replace(rightTest, rightClipped)],
    ["inclusive write threshold", reveal.replace(threshold, threshold.replace(" > ", " >= "))],
    ["assign instead of adding", reveal.replace("+= delta", "= delta")],
  ];
  for (const [name, code] of mutants) {
    assert.notEqual(code, reveal, name);
    const mutated = load(code);
    assert.notDeepEqual(fixed.map(([, frames]) => simulate(mutated, frames)), fixedTraces, name);
    console.error(`killed ${name}`);
  }
  console.log(checked.size);
  for (const value of [NaN, Infinity, -Infinity, 0, -0, Number.MIN_VALUE, Number.MAX_VALUE]) {
    geometry(-5, value, 2, 0, value, 1);
    geometry(value, 0, 1, value, 0, 1);
    scroll(value);
  }
  geometry(0, -0, 2, 0, 0, 1); // Oversized branch returns negative zero.
  geometry(0, 2 ** 53 + 4, 2, 0, 2 ** 53 + 2, 2); // Compare after rounded addition.
  for (const [row, result] of checked) console.log(row, result);
}
