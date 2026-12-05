import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

const [copy, seed, random] = process.argv.slice(2);
const source = readFileSync(join(copy, "src/desktop/work-window-state.ts"), "utf8").split(/\r?\n/);
const pinned = [
  [23, `const MAX_WINDOWS = 12;`],
  [26, `const MIN_VISIBLE = { width: 200, height: 120 };`],
  [42, `const finite = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value) && Math.abs(value) <= 100000;`],
  [44, `function parseWindow(item: unknown): SavedWindow | null {
  const value = item as { targetId?: unknown; bounds?: Partial<Record<keyof Rect, unknown>>; maximized?: unknown; slot?: unknown } | null;
  const bounds = value?.bounds;
  if (typeof value?.targetId !== 'string' || !value.targetId || !bounds || !finite(bounds.x) || !finite(bounds.y) || !finite(bounds.width) || !finite(bounds.height)) return null;
  if (bounds.width < 100 || bounds.height < 100) return null;
  const slot = value.slot;
  const slotOk = typeof slot === 'number' && Number.isSafeInteger(slot) && slot >= 1;
  return { targetId: value.targetId, bounds: { x: Math.round(bounds.x), y: Math.round(bounds.y), width: Math.round(bounds.width), height: Math.round(bounds.height) }, maximized: value.maximized === true, ...(slotOk ? { slot } : {}) };
}

const overlap = (a: Rect, b: Rect): { width: number; height: number } => ({
  width: Math.max(0, Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)),
  height: Math.max(0, Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y)),
});`],
  [63, `export function fitBounds(bounds: Rect, areas: readonly Rect[]): Rect {
  if (!areas.length) return bounds;
  let best = areas[0]!;
  let bestArea = -1;
  for (const area of areas) {
    const common = overlap(bounds, area);
    if (common.width * common.height > bestArea) { best = area; bestArea = common.width * common.height; }
  }
  const common = overlap(bounds, best);
  const width = Math.min(bounds.width, best.width);
  const height = Math.min(bounds.height, best.height);
  const visible = common.width >= Math.min(bounds.width, MIN_VISIBLE.width) && common.height >= Math.min(bounds.height, MIN_VISIBLE.height);
  if (!visible) {
    const primary = areas[0]!;
    return { x: primary.x + Math.round((primary.width - width) / 2), y: primary.y + Math.round((primary.height - height) / 2), width, height };
  }
  return {
    x: Math.min(Math.max(bounds.x, best.x), best.x + best.width - width),
    y: Math.min(Math.max(bounds.y, best.y), best.y + best.height - height),
    width, height,
  };
}`],
  [107, `      return saved.windows.map(parseWindow).filter((item): item is SavedWindow => item !== null).slice(-MAX_WINDOWS);`],
];
for (const [start, block] of pinned) {
  for (const [offset, line] of block.split("\n").entries()) {
    assert.equal(source[start + offset - 1], line, `pinned Lair line ${start + offset}`);
  }
}

const [, , , , , [ , loadLine]] = pinned;
const ts = pinned.slice(0, -1).map(([, block]) => block).join("\n") + `
function load(saved: {windows: unknown[]}, parseWindow: (item: unknown, index: number) => SavedWindow | null) {
${loadLine}
}
`;
const reference = stripTypeScriptTypes(ts);
const { parseWindow, overlap, fitBounds, load } = new Function(
  reference.replace(/^export function /gm, "function ") + "\nreturn { parseWindow, overlap, fitBounds, load };"
)();

const axes = ["x", "y", "width", "height"];
const rect = (x, y, width, height) => ({ x, y, width, height });
const coords = r => axes.map(key => r[key]);
const window = (bounds = rect(0, 0, 100, 100), slot = 1) => ({ targetId: "local", bounds, slot });
const cases = [];
function add(op, input, expected, spec = null, kd = null) {
  cases.push({ op, input: [op, ...input].join(" "), expected, spec, kd });
}

function encode(item) {
  let flags = typeof item?.targetId === "string" && item.targetId.length ? 1 : 0;
  const pixels = axes.map((key, i) => {
    const value = item?.bounds?.[key];
    if (!Number.isFinite(value)) return 0;
    flags += 2 ** (i + 1);
    // Keep the wire value representable as i64 even for huge invalid inputs.
    const rounded = Math.round(value);
    if (rounded >= 2 ** 63) return 100001;
    if (rounded < -(2 ** 63)) return -100001;
    return BigInt(rounded);
  });
  const integral = Number.isInteger(item?.slot);
  if (integral) flags += 32;
  const slot = !integral ? 0 : item.slot >= 2 ** 63 ? 9007199254740992
    : item.slot < -(2 ** 63) ? -1 : BigInt(item.slot);
  return [flags, ...pixels, slot];
}

function rounded(item) {
  if (!item?.bounds) return item;
  return { ...item, bounds: Object.fromEntries(axes.map(key => {
    const value = item.bounds[key];
    return [key, Number.isFinite(value) ? Math.round(value) : value];
  })) };
}

function knownDifference(item) {
  const { x, y, width, height } = item.bounds;
  const ids = [];
  if ([width, height].some(n => n >= 99.5 && n < 100)) ids.push("KD-1");
  if ([x, y, width, height].some(n => Math.abs(n) > 100000 && Math.abs(n) <= 100000.5)) ids.push("KD-2");
  assert.ok(ids.length, "unexpected rounding difference");
  return ids.join("+");
}

function parseCase(item) {
  const code = value => value ? value.slot ?? 0 : -1;
  const expected = code(parseWindow(item));
  const spec = code(parseWindow(rounded(item)));
  add("parse", encode(item), [expected], [spec], expected === spec ? null : knownDifference(item));
}

function plan(items, parse) {
  const indices = new Map();
  return load({ windows: items }, (item, i) => {
    const parsed = parse(item);
    if (parsed) indices.set(parsed, i);
    return parsed;
  }).map(item => indices.get(item));
}

function planCase(items) {
  const expected = plan(items, parseWindow);
  const spec = plan(items, item => parseWindow(rounded(item)));
  const kd = expected.join() === spec.join() ? null : [...new Set(items
    .filter(item => !!parseWindow(item) !== !!parseWindow(rounded(item)))
    .map(knownDifference))].sort().join("+");
  assert.ok(expected.join() === spec.join() || kd);
  add("plan", items.flatMap(encode), expected, spec, kd);
}

function overlapCase(a, b) {
  const common = overlap(a, b);
  add("overlap", [...coords(a), ...coords(b)], [common.width * common.height]);
}

function fitCase(bounds, areas) {
  const valid = areas.every(a => Math.abs(a.x) <= 100000 && Math.abs(a.y) <= 100000 &&
    a.width >= 0 && a.width <= 100000 && a.height >= 0 && a.height <= 100000);
  add("fit", [...coords(bounds), ...areas.flatMap(coords)], valid ? coords(fitBounds(bounds, areas)) : []);
}

const malformed = [null, {}, { targetId: "" }, { targetId: 4, bounds: rect(0, 0, 100, 100) },
  { targetId: "local", bounds: null }];
malformed.forEach(parseCase);
for (const key of axes) {
  for (const value of [undefined, null, "100", NaN, Infinity, -Infinity, -100001, -100000.51, -100000.5,
    -100000, -1.5, 0, 99.49, 99.5, 99.99, 100, 100.5, 100000, 100000.49, 100000.5, 100001]) {
    parseCase(window({ ...rect(0, 0, 100, 100), [key]: value }));
  }
}
for (const slot of [null, "1", NaN, Infinity, -1, 0, 1, 1.5, 9007199254740991, 9007199254740992, 1e60]) {
  parseCase(window(rect(0, 0, 100, 100), slot));
}
for (let n = 0; n <= 40; n++) {
  planCase(Array.from({ length: n }, () => window()));
  planCase(Array.from({ length: n }, (_, i) => i % 3 ? window() : null));
}
planCase(Array(20).fill(null));
planCase([null, window(rect(0, 0, 99.5, 100)), window(rect(-100000.5, 0, 100, 100))]);

const bounds = rect(0, 0, 500, 400);
const primary = rect(-1000, -1000, 49, 49);
fitCase(bounds, []);
fitCase(bounds, [primary]);
fitCase(bounds, [rect(300, 280, 400, 500)]); // Exact visibility thresholds.
fitCase(bounds, [rect(301, 280, 400, 500)]);
fitCase(bounds, [rect(300, 281, 400, 500)]);
fitCase(bounds, [rect(-50, -50, 250, 170), rect(300, 280, 500, 500)]); // Equal overlap, different output.
fitCase(bounds, [primary, rect(400, 350, 500, 400)]); // Negative halves on both axes.
fitCase(bounds, [rect(500, 400, 1, 1), rect(600, 400, 2, 2)]); // Zero overlap tie.
fitCase(rect(100000, -100000, 0, 0), [rect(-100000, 100000, 0, 0)]);
for (const invalid of [rect(100001, 0, 10, 10), rect(0, -100001, 10, 10), rect(0, 0, -1, 10), rect(0, 0, 10, 100001)]) {
  fitCase(bounds, [primary, invalid]);
}
overlapCase(bounds, rect(500, 0, 1, 400));
overlapCase(bounds, rect(450, 350, 200, 200));
overlapCase(rect(-100000, -100000, 100000, 100000), rect(-100000, -100000, 100000, 100000));

let state = Number(seed) >>> 0;
function int(lo, hi) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return lo + Math.floor(state / 2 ** 32 * (hi - lo + 1));
}
const randomRect = () => int(0, 1)
  ? rect(int(-1000, 1000), int(-1000, 1000), int(0, 1600), int(0, 1600))
  : rect(int(-100000, 100000), int(-100000, 100000), int(0, 100000), int(0, 100000));
function randomWindow() {
  if (int(0, 4) === 0) return malformed[int(0, malformed.length - 1)];
  return window(rect(int(-100001, 100001), int(-100001, 100001),
    int(99, 100000), int(99, 100000)), int(-2, 100));
}
for (let i = 0; i < Number(random); i++) {
  parseCase(randomWindow());
  planCase(Array.from({ length: i % 2 ? int(9, 16) : int(0, 40) }, randomWindow));
  const a = randomRect();
  overlapCase(a, randomRect());
  fitCase(a, Array.from({ length: int(0, 5) }, randomRect));
}
console.log(JSON.stringify(cases));
