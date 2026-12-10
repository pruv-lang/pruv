import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

const [copy, seed, random] = process.argv.slice(2);
const source = readFileSync(join(copy, "src/desktop/work-window-state.ts"), "utf8").split("\n");
assert.equal(source.length - 1, 208, "pinned Lair file length");
// [first line, last line, sha256 prefix of those lines with their newlines] at the pinned commit.
const RANGES = [
  [25, 25, "35fc516985c28822"], // window cap
  [27, 27, "78b0dd53aa85aac2"], // saved-id cap
  [30, 30, "2d4fdbe27e35fb05"], // visible size
  [48, 48, "3f0a97179d6ee2f9"], // coordinate check
  [50, 61, "1e6700b2616a0e58"], // parseWindow
  [63, 66, "0798e283d7f8441e"], // overlap
  [72, 93, "6454ad340ba6c49b"], // fitBounds
  [116, 116, "266b8b54be853ddb"], // load-time list
];
const blocks = RANGES.map(([first, last, digest]) => {
  const text = source.slice(first - 1, last).map(line => line + "\n").join("");
  assert.equal(createHash("sha256").update(text).digest("hex").slice(0, 16), digest, `pinned Lair lines ${first}-${last}`);
  return text;
});

const loadLine = blocks.pop();
const ts = blocks.join("") + `
function load(saved: {windows: unknown[]}, parseWindow: (item: unknown, index: number) => SavedWindow | null) {
${loadLine}}
`;
const reference = stripTypeScriptTypes(ts);
const { parseWindow, overlap, fitBounds, load } = new Function(
  reference.replace(/^export /gm, "") + "\nreturn { parseWindow, overlap, fitBounds, load };"
)();

const axes = ["x", "y", "width", "height"];
const rect = (x, y, width, height) => ({ x, y, width, height });
const coords = r => axes.map(key => r[key]);
const window = (bounds = rect(0, 0, 100, 100), slot = 1) => ({ targetId: "local", bounds, slot });
const cases = [];
function add(op, input, expected, spec = null, kd = null) {
  cases.push({ op, input: [op, ...input].join(" "), expected: expected.join(" "), spec: spec?.join(" "), kd });
}

// The boundary decodes the JSON typeof facts into bools and rounded pixels.
function encode(item) {
  const targetOk = typeof item?.targetId === "string" && item.targetId.length > 0;
  let numbersOk = !!item?.bounds;
  const pixels = axes.map(key => {
    const value = item?.bounds?.[key];
    if (!Number.isFinite(value)) { numbersOk = false; return 0; }
    // Keep the wire value representable as i64 even for huge invalid inputs.
    const rounded = Math.round(value);
    if (rounded >= 2 ** 63) return 100001;
    if (rounded < -(2 ** 63)) return -100001;
    return BigInt(rounded);
  });
  const slot = !Number.isInteger(item?.slot) ? "-" : item.slot >= 2 ** 63 ? "9007199254740992"
    : item.slot < -(2 ** 63) ? "-1" : String(BigInt(item.slot));
  return [+targetOk, +numbersOk, ...pixels, +(item?.maximized === true), slot];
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
  const code = value => value ? [...coords(value.bounds), +value.maximized, value.slot ?? "-"] : ["none"];
  const expected = code(parseWindow(item));
  const spec = code(parseWindow(rounded(item)));
  add("parse", encode(item), expected, spec, expected.join() === spec.join() ? null : knownDifference(item));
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
  add("fit", [...coords(bounds), ...areas.flatMap(coords)], valid ? coords(fitBounds(bounds, areas)) : ["none"]);
}

const hex = s => s.length ? Buffer.from(s, "utf8").toString("hex") : "-";
// KD-3: a Rust String cannot hold a lone surrogate, so the host keeps such ids to itself.
function savedCase(target, saved, opened) {
  const item = { targetId: target, bounds: rect(0, 0, 100, 100), saved, opened };
  const source = Array.isArray(saved) ? "S" : Array.isArray(opened) ? "O" : "N";
  const list = source === "S" ? saved : source === "O" ? opened : [];
  const strings = list.filter(id => typeof id === "string");
  const ids = strings.filter(id => id.isWellFormed());
  assert.ok(target.length && target.isWellFormed());
  const expected = parseWindow(item).saved.map(hex);
  const held = { ...item, [source === "S" ? "saved" : "opened"]: source === "N" ? undefined : ids };
  const spec = parseWindow(held).saved.map(hex);
  const kd = ids.length === strings.length ? null : "KD-3";
  if (!kd) assert.deepEqual(spec, expected);
  add("saved", [source, hex(target), ...ids.map(hex)], expected, spec, kd);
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

// saved family: which list wins, id length edges, tail after filter, target placement.
const astral = "\u{1F600}";
const edges = ["", "a", "a".repeat(128), "a".repeat(129), astral.repeat(64), astral.repeat(64) + "a",
  "a".repeat(126) + astral, "a".repeat(127) + astral, "\uD55C".repeat(128), "\uD55C".repeat(129), "\u00e9".repeat(128)];
const junk = [null, 4, {}, [], true, undefined];
const numbered = n => Array.from({ length: n }, (_, i) => `id${i}`);
const beforeSaved = cases.length;
for (const key of ["saved", "opened"]) {
  const send = list => key === "saved" ? savedCase("local", list, undefined) : savedCase("local", undefined, list);
  edges.forEach(id => send([id]));
  send(edges);
  for (const n of [0, 1, 31, 32, 33, 40]) {
    send(numbered(n));
    send(numbered(n).flatMap((id, i) => [id, i % 2 ? "" : junk[i % junk.length]]));
    send(numbered(n).flatMap(id => [id, "a".repeat(129)]));
    for (const times of [1, 3]) {
      for (const at of [0, Math.floor(n / 2), n]) {
        const list = numbered(n);
        list.splice(at, 0, ...Array(times).fill("local"));
        send(list);
      }
    }
  }
}
savedCase("local", undefined, undefined);
savedCase("local", ["a"], ["b"]);
savedCase("local", [], ["b"]);
for (const other of [null, "a", 4, {}, true]) {
  savedCase("local", other, ["b", "local", "c"]);
  savedCase("local", ["a"], other);
  savedCase("local", other, other);
}
savedCase("a".repeat(200), undefined, ["a".repeat(200), "b"]);
const savedFamily = cases.length - beforeSaved;

// Fixed cases (LMAPWXWY-T1): control and quoting characters in ids and the target, empty lists, lone surrogates.
const beforeFixed = cases.length;
const marks = [...Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)), '"', "\\", "\u2028", "\u2029", "\uFEFF"];
for (const mark of marks) {
  for (const id of [mark, "local" + mark, mark + "local"]) {
    savedCase("local", [id, "local"], undefined);
    savedCase("local", undefined, [id, "local"]);
    savedCase(id, undefined, [id, "local"]);
    savedCase(id, undefined, undefined);
  }
}
planCase([]);
fitCase(rect(0, 0, 0, 0), []);
savedCase("local", [], undefined);
savedCase("local", undefined, []);
for (const lone of ["\uD800", "\uDFFF", "a\uD800b"]) {
  savedCase("local", [lone, "a"], undefined);
  savedCase("local", undefined, [lone, "a"]);
}
const fixedCount = cases.length - beforeFixed;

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
  return { ...window(rect(int(-100001, 100001), int(-100001, 100001),
    int(99, 100000), int(99, 100000)), int(-2, 100)), maximized: int(0, 1) === 1 };
}
const pool = ["local", "other", "", "a".repeat(128), "a".repeat(129), astral.repeat(64), astral.repeat(65), "\uD55C\uAE00", ...junk];
const randomIds = () => Array.from({ length: int(0, 1) ? int(0, 8) : int(28, 48) },
  (_, i) => int(0, 2) ? `r${i}` : pool[int(0, pool.length - 1)]);
const maybeIds = () => int(0, 3) ? randomIds() : [undefined, null, "x", 4][int(0, 3)];
for (let i = 0; i < Number(random); i++) {
  parseCase(randomWindow());
  planCase(Array.from({ length: i % 2 ? int(9, 16) : int(0, 40) }, randomWindow));
  const a = randomRect();
  overlapCase(a, randomRect());
  fitCase(a, Array.from({ length: int(0, 5) }, randomRect));
  savedCase(int(0, 1) ? "local" : "other", maybeIds(), maybeIds());
}
console.error(`judge: ${cases.length} cases, saved family ${savedFamily}, fixed ${fixedCount}`);
console.log(JSON.stringify(cases));
