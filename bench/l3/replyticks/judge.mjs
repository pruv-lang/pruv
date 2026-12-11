import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const [sourcePath, casesPath, fixedPath, seedText, countText] = process.argv.slice(2);
const blob = readFileSync(sourcePath);
const sha = "c354351ffdbd9c6604e77645f1820b09f3ddbe7f3c0974a0c827e15a599d5de8";
assert.equal(createHash("sha256").update(blob).digest("hex"), sha, "full Lair blob SHA-256");
const lines = blob.toString("utf8").split("\n");

function replaceOnce(source, before, after) {
  assert.equal(source.split(before).length, 2, before);
  return source.replace(before, after);
}

function observeLoop(source) {
  const raw = replaceOnce(source, "const v = lo + i * step;", "const v = lo + i * step; captureRaw(v);");
  return replaceOnce(
    raw,
    "fmt(Number(v.toPrecision(12)))",
    "fmt(captureLabel(Number(v.toPrecision(12))))",
  );
}

// The slice takes the already-decoded scale. SVG and fmt are call spies here;
// the integration below also executes the pinned implementations of those calls.
const pinnedSlice = observeLoop(lines.slice(69, 83).join("\n"));
const drawSlice = new Function(
  "scale", "data", "svg", "fmt", "captureRaw", "captureLabel",
  [
    ...lines.slice(13, 16),
    replaceOnce(pinnedSlice, "(v: number): number", "(v)"),
    "return root;",
  ].join("\n"),
);

function capture(draw, name) {
  const raw = [];
  const labels = [];
  const root = draw(value => raw.push(value), value => {
    labels.push(value);
    return value;
  });
  assert.equal(labels.length, raw.length, name + " formatter count");
  return { root, raw, labels };
}

function readTicks({ root, raw, labels }, scale, name, readAttr, usesLocale) {
  assert.equal(raw.length, scale.ticks + 1, name + " raw count");
  assert(root.children.length >= 2 * raw.length, name + " SVG child count");
  const result = raw.map((value, i) => {
    const line = root.children[2 * i];
    const text = root.children[2 * i + 1];
    assert.equal(line.tag, "line", name + " line order");
    assert.equal(text.tag, "text", name + " label order");
    const y = readAttr(line, "y1");
    assert.equal(readAttr(line, "y2"), y, name + " line geometry");
    assert.equal(readAttr(text, "y"), y + 4, name + " label offset");
    assert(Number.isFinite(value) && Number.isFinite(y), name + " finite geometry");
    assert.equal(labels[i], Number(value.toPrecision(12)), name + " formatter input");
    const expectedText = usesLocale
      ? labels[i].toLocaleString(undefined, { maximumFractionDigits: 2 })
      : labels[i];
    assert.equal(text.textContent, expectedText, name + " label text");
    return { value, y };
  });
  return result;
}

function evaluateSlice(scale, name) {
  const data = { ariaLabel: name };
  const svg = (tag, attrs) => ({
    tag, attrs, children: [],
    append(...children) { this.children.push(...children); },
  });
  const observed = capture(
    (raw, label) => drawSlice(scale, data, svg, value => value, raw, label), name,
  );
  assert.equal(observed.root.children.length, 2 * (scale.ticks + 1), name + " isolated SVG child count");
  return readTicks(observed, scale, name, (node, key) => node.attrs[key], false);
}

class Element {
  constructor(tag) {
    this.tag = tag;
    this.children = [];
    this.attrs = new Map();
    this.style = {};
  }

  append(...children) { this.children.push(...children); }

  setAttribute(key, value) { this.attrs.set(key, value); }
}

const document = {
  createElement: tag => new Element(tag),
  createElementNS: (ns, tag) => {
    assert.equal(ns, "http://www.w3.org/2000/svg");
    return new Element(tag);
  },
  createTextNode: text => text,
};

// Strip only the pinned TypeScript annotations to run the original complete chart.
let full = observeLoop(lines.slice(10).join("\n"));
for (const [from, to] of [
  ["svg<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>): SVGElementTagNameMap[K]", "svg(tag, attrs)"],
  ["fmt(value: number): string", "fmt(value)"],
  ["niceStep(range: number, count: number): number", "niceStep(range, count)"],
  ["shorten(text: string): string", "shorten(text)"],
  ["scaleOf(data: ReplyChartData): { lo: number; hi: number; step: number; ticks: number } | null", "scaleOf(data)"],
  ["(v): v is number => v !== null", "v => v !== null"],
  ["export function canBuildReplyChart(data: ReplyChartData): boolean", "function canBuildReplyChart(data)"],
  ["export function buildReplyChart(data: ReplyChartData, colorStart = 0): HTMLElement", "function buildReplyChart(data, colorStart = 0)"],
  ["(v: number): number", "(v)"],
  ["const dots: SVGElement[]", "const dots"],
]) {
  full = replaceOnce(full, from, to);
}
const actualChart = new Function(
  "document", "captureRaw", "captureLabel",
  full + "\nreturn { scaleOf, buildReplyChart };",
);

const integration = [
  ["scale-positive", "line", [2, 9, 12], { lo: 0, hi: 15, step: 5, ticks: 3 }],
  ["scale-negative", "line", [-9, null, -3], { lo: -10, hi: -2, step: 2, ticks: 4 }],
  ["scale-mixed", "line", [-2.2, 0, 3.1], { lo: -4, hi: 4, step: 2, ticks: 4 }],
  ["scale-constant", "line", [4, 4, 4], { lo: 4, hi: 5, step: 0.5, ticks: 2 }],
  ["scale-bar-baseline", "bar", [-4, -3, -2], { lo: -4, hi: 0, step: 1, ticks: 4 }],
];

function integrationScale([name, kind, values, expected]) {
  const data = {
    kind, labels: ["long-axis-label", "middle", "last"],
    series: [{ name, values }], ariaLabel: "Reply chart / 답변 차트",
  };
  let scale;
  const observed = capture((raw, label) => {
    const chart = actualChart(document, raw, label);
    scale = chart.scaleOf(data);
    assert.deepEqual(scale, expected, name + " scale discovery");
    const box = chart.buildReplyChart(data);
    assert.equal(box.className, "reply-chart");
    assert.equal(box.children[0].className, "reply-chart-legend");
    const root = box.children[1];
    assert.equal(root.attrs.get("aria-label"), data.ariaLabel);
    assert.equal(root.children[2 * (scale.ticks + 1)].textContent, "long-axis…");
    return root;
  }, name);
  const fullTicks = readTicks(observed, scale, name, (node, key) => Number(node.attrs.get(key)), true);
  assert.deepEqual(fullTicks, evaluateSlice(scale, name), name + " isolated vs complete render");
  return scale;
}

const fixed = [
  ...integration.map(item => [item[0], integrationScale(item)]),
  ["one-interval", { lo: -3.5, hi: -1.25, step: 2.25, ticks: 1 }],
  ["ten-intervals", { lo: -2.75, hi: -1.5, step: 0.125, ticks: 10 }],
  ["fractional", { lo: -0.3, hi: 0.4, step: 0.1, ticks: 7 }],
  ["negative-zero", { lo: -0, hi: 2, step: 0.5, ticks: 4 }],
  ["large-origin", { lo: 1000000001.05, hi: 1000000002.3, step: 0.25, ticks: 5 }],
  ["rounding-witness", { lo: 1.234567890123456, hi: 2.234567890123456, step: 0.25, ticks: 4 }],
  ["tiny-fractions", { lo: -4e-280, hi: 6e-280, step: 1e-280, ticks: 10 }],
];

let state = Number(seedText) >>> 0;
function random(max) {
  // Mulberry32 gives the same seeded cases across Node versions.
  state = (state + 0x6d2b79f5) >>> 0;
  let bits = Math.imul(state ^ (state >>> 15), state | 1);
  bits ^= bits + Math.imul(bits ^ (bits >>> 7), bits | 61);
  return ((bits ^ (bits >>> 14)) >>> 0) % max;
}

function seeded(i) {
  const ticks = i % 10 + 1;
  let lo;
  let span;
  switch (Math.floor(i / 10) % 5) {
    case 0: {
      const step = (1 + random(64)) / 16;
      lo = (random(81) - 40) * step;
      span = ticks * step;
      break;
    }
    case 1: {
      const step = (1 + random(900)) / 1000;
      lo = (-1 - random(80)) * step;
      span = ticks * step;
      break;
    }
    case 2: {
      const magnitude = Number("1e" + (random(541) - 270));
      lo = (random(201) - 100) * magnitude;
      span = (1 + random(12)) * ticks * magnitude;
      break;
    }
    case 3:
      lo = 1e9 + random(10_001) / 4096;
      span = (1 + random(300)) / 1024 * ticks;
      break;
    default:
      lo = (random(2_000_001) - 1_000_000) / 7143;
      span = (1 + random(600)) / 173 * ticks;
  }
  return [`seeded-${i}`, { lo, hi: lo + span, step: span / ticks, ticks }];
}

const bits = Buffer.alloc(8);
function f64(value) {
  bits.writeDoubleLE(value);
  return bits.readBigUInt64LE().toString(16).padStart(16, "0");
}

function frame([name, scale]) {
  const { lo, hi, step, ticks } = scale;
  assert([lo, hi, step, hi - lo].every(Number.isFinite), name + " finite input");
  assert(hi > lo && step > 0 && Number.isInteger(ticks) && ticks >= 1 && ticks <= 10, name + " legal scale");
  assert.equal(Math.round((hi - lo) / step), ticks, name + " interval count");
  const fields = [name, f64(lo), f64(hi), f64(step), ticks];
  for (const { value, y } of evaluateSlice(scale, name)) {
    fields.push(f64(value), f64(y));
  }
  return fields.join(" ") + "\n";
}

const count = Number(countText);
const fixedFrames = fixed.map(frame);
writeFileSync(fixedPath, fixedFrames.join(""));
writeFileSync(casesPath, fixedFrames.concat(Array.from({ length: count }, (_, i) => frame(seeded(i)))).join(""));
console.log(`Pinned Lair JS: ${fixed.length} fixed + ${count} seeded cases, seed ${seedText}, SHA-256 ${sha}`);
console.log(`Full chart integration: ${integration.length} scale, SVG and locale witnesses`);
