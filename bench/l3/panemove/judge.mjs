import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

const excerpts = [
  ["pane-tree.ts", [
    [25, `export const PANE_MIN_H = 240;
export const PANE_MIN_V = 120;
export const PANE_DIVIDER_PX = 1;`],
    [44, `export function createLeaf(paneId: string): LeafNode { return { type: 'leaf', paneId }; }`],
    [47, `export function leaves(tree: TreeNode | null): string[] {
  if (!tree) return [];
  return tree.type === 'leaf' ? [tree.paneId] : [...leaves(tree.a), ...leaves(tree.b)];
}`],
    [66, `function withChild(node: SplitNode, side: Side, child: TreeNode): SplitNode {
  return side === 'a' ? { type: 'split', dir: node.dir, a: child, b: node.b, sizeA: node.sizeA }
    : { type: 'split', dir: node.dir, a: node.a, b: child, sizeA: node.sizeA };
}`],
    [171, `export function removeLeaf(tree: TreeNode, paneId: string): TreeNode {
  if (tree.type === 'leaf') return tree;
  if (tree.a.type === 'leaf' && tree.a.paneId === paneId) return tree.b;
  if (tree.b.type === 'leaf' && tree.b.paneId === paneId) return tree.a;
  const a = removeLeaf(tree.a, paneId);
  if (a !== tree.a) return withChild(tree, 'a', a);
  const b = removeLeaf(tree.b, paneId);
  return b !== tree.b ? withChild(tree, 'b', b) : tree;
}`],
    [319, `export function treeRequiredWidth(node: TreeNode | null): number {
  if (!node) return 0;
  if (node.type === 'leaf') return PANE_MIN_H;
  const a = treeRequiredWidth(node.a);
  const b = treeRequiredWidth(node.b);
  return node.dir === 'v' ? Math.max(a, b) : a + b + dividerPx();
}`],
    [328, `export function treeRequiredHeight(node: TreeNode | null): number {
  if (!node) return 0;
  if (node.type === 'leaf') return PANE_MIN_V;
  const a = treeRequiredHeight(node.a);
  const b = treeRequiredHeight(node.b);
  return node.dir === 'h' ? Math.max(a, b) : a + b + dividerPx();
}`],
  ]],
  ["pane-move.ts", [
    [9, `const EDGE_RATIO = 0.2;
const EDGE_MIN_PX = 24;`],
    [15, `function replaceLeaf(tree: TreeNode, paneId: string, replacement: TreeNode): TreeNode {
  if (tree.type === 'leaf') return tree.paneId === paneId ? replacement : tree;
  const a = replaceLeaf(tree.a, paneId, replacement);
  if (a !== tree.a) return { ...tree, a };
  const b = replaceLeaf(tree.b, paneId, replacement);
  return b !== tree.b ? { ...tree, b } : tree;
}`],
    [27, `export function moveLeaf(tree: TreeNode, sourceId: string, targetId: string, edge: DockEdge): TreeNode {
  const ids = leaves(tree);
  if (ids.length < 2 || sourceId === targetId || !ids.includes(sourceId) || !ids.includes(targetId)) return tree;
  const rest = removeLeaf(tree, sourceId);
  if (rest === tree) return tree;
  const dir: SplitDir = edge === 'left' || edge === 'right' ? 'h' : 'v';
  const source = createLeaf(sourceId);
  const target = createLeaf(targetId);
  const wrapped: TreeNode = edge === 'left' || edge === 'top'
    ? { type: 'split', dir, a: source, b: target, sizeA: 0.5 }
    : { type: 'split', dir, a: target, b: source, sizeA: 0.5 };
  return replaceLeaf(rest, targetId, wrapped);
}`],
    [42, `export function edgeAt(rect: RectLike, x: number, y: number): DockEdge | null {
  const short = Math.min(rect.width, rect.height);
  if (short <= 0) return null;
  const band = Math.min(Math.max(short * EDGE_RATIO, EDGE_MIN_PX), short / 3);
  const distances: Array<[DockEdge, number]> = [
    ['left', x - rect.left],
    ['right', rect.left + rect.width - x],
    ['top', y - rect.top],
    ['bottom', rect.top + rect.height - y],
  ];
  let best: [DockEdge, number] | null = null;
  for (const entry of distances) {
    if (entry[1] < 0) return null;
    if (entry[1] <= band && (!best || entry[1] < best[1])) best = entry;
  }
  return best ? best[0] : null;
}`],
    [93, `export function dockFits(tree: TreeNode, sourceId: string, targetId: string, edge: DockEdge, box: { width: number; height: number } | null = paneGridBox()): boolean {
  const next = moveLeaf(tree, sourceId, targetId, edge);
  if (next === tree) return false;
  if (!box) return true;
  return treeRequiredWidth(next) <= box.width && treeRequiredHeight(next) <= box.height;
}`],
  ]],
];

const { seed, count } = JSON.parse(readFileSync(process.argv[3], "utf8"));
let state = seed;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}

const source = excerpts.flatMap(([file, chunks]) => {
  const lines = readFileSync(join(process.argv[2], "src", "renderer", file), "utf8").split(/\r?\n/);
  return chunks.map(([start, body]) => {
    body.split("\n").forEach((line, i) => assert.equal(lines[start + i - 1], line, `${file}:${start + i}`));
    return body;
  });
}).join("\n");
let divider = 1;
const { moveLeaf, edgeAt, dockFits, treeRequiredWidth, treeRequiredHeight, leaves, removeLeaf } =
  Function("dividerPx", stripTypeScriptTypes(source.replace(/^export /gm, "")) +
    "\nreturn { moveLeaf, edgeAt, dockFits, treeRequiredWidth, treeRequiredHeight, leaves, removeLeaf };")(() => divider);

const edges = [null, "left", "right", "top", "bottom"];
const leaf = paneId => ({ type: "leaf", paneId: String(paneId) });
const split = (a, b, dir = "h", ratio = 500000) => ({ type: "split", a, b, dir, sizeA: ratio / 1e6 });
const direction = tree => tree.dir === "h" ? 1 : 2;
const ratio = tree => Math.round(tree.sizeA * 1e6);
function canonical(tree) {
  if (tree.type === "leaf") return `L${tree.paneId}`;
  return `S${direction(tree)}:${ratio(tree)}(${canonical(tree.a)},${canonical(tree.b)})`;
}
function flatten(tree, cols) {
  const n = cols[0].length;
  if (tree.type === "leaf") {
    [0, 0, 0, -1, -1, tree.paneId].forEach((value, i) => cols[i].push(value));
    return n;
  }
  const a = flatten(tree.a, cols);
  const b = flatten(tree.b, cols);
  [1, direction(tree), ratio(tree), a, b, -1].forEach((value, i) => cols[i].push(value));
  return cols[0].length - 1;
}
function emit(name, expected, wire) {
  console.log([name, expected, wire.join(" ")].join("\t"));
}
function treeCase(name, tree, source, target, edge) {
  const cols = [[], [], [], [], [], []];
  flatten(tree, cols);
  const input = [cols[0].length, source, target, edge, ...cols.flat()];
  const next = moveLeaf(tree, String(source), String(target), edges[edge]);
  const ids = leaves(tree);
  if (next === tree) {
    const code = ids.length < 2 ? 1 : source === target ? 2 :
      !ids.includes(String(source)) || !ids.includes(String(target)) ? 3 : 4;
    if (code === 4) assert.equal(removeLeaf(tree, String(source)), tree);
    emit(name, `E${code}`, ["M", ...input]);
  } else {
    const order = (a, b) => a - b;
    assert.deepEqual(leaves(next).sort(order), ids.sort(order), name);
    emit(name, canonical(next), ["M", ...input]);
  }

  divider = rand(5) + 1;
  const width = treeRequiredWidth(next);
  const height = treeRequiredHeight(next);
  for (const [suffix, box] of [
    ["no-box", null], ["exact", { width, height }],
    ["too-narrow", { width: width - 0.125, height }],
    ["too-short", { width, height: height - 0.125 }],
  ]) {
    const expected = dockFits(tree, String(source), String(target), edges[edge], box);
    emit(`${name}/${suffix}`, Number(expected),
      ["D", ...input, Number(box !== null), Math.floor(box?.width ?? 0), Math.floor(box?.height ?? 0), divider]);
  }
}
function edgeCase(name, x, y, w, h) {
  const expected = edges.indexOf(edgeAt({ left: 0, top: 0, width: w, height: h }, x, y));
  emit(name, expected, ["E", x, y, w, h]);
}

const two = split(leaf(1), leaf(2), "v", 630001);
const mixed = split(split(leaf(2), leaf(3), "v"), leaf(1), "h", 345678);
const duplicate = split(split(leaf(1), leaf(2)), split(leaf(1), leaf(2), "v"));
treeCase("single", leaf(1), 1, 1, 1);
treeCase("same", two, 1, 1, 1);
treeCase("missing-source", two, 9, 1, 1);
treeCase("missing-target", two, 1, 9, 1);
for (let edge = 1; edge <= 4; edge++) {
  treeCase(`two-${edge}`, two, 1, 2, edge);
  treeCase(`two-reverse-${edge}`, two, 2, 1, edge);
  treeCase(`mixed-${edge}`, mixed, 1, 3, edge);
  treeCase(`duplicate-${edge}`, duplicate, 1, 2, edge);
}
emit("malformed-child", "E5", ["M", 3, 1, 2, 1,
  0, 0, 1, 0, 0, 1, 0, 0, 500000, -1, -1, 2, -1, -1, 1, 1, 2, -1]);
for (const [i, args] of [
  [0, 0, 100, 100], [100, 100, 100, 100], [100, 0, 100, 100],
  [2, 1, 100, 100], [98, 99, 100, 100], [50, 50, 100, 100],
  [24, 50, 100, 100], [25, 50, 100, 100],
  [10, 15, 30, 30], [11, 15, 30, 30], [40, 100, 200, 200], [41, 100, 200, 200],
  [-1, 0, 100, 100], [101, 0, 100, 100], [0, 101, 100, 100],
  [0, 0, 0, 10], [0, 0, 10, -1],
  [200000000, 500000000, 1000000000, 1000000000],
].entries()) edgeCase(`edge-${i}`, ...args);

// KD-1. Tenths are integers here; the host can judge fractional geometry without
// rounding coordinates to pixels. Include cancellation after a nonzero origin.
function exactTenths(x, y, w, h) {
  const short = Math.min(w, h);
  const distances = [x, w - x, y, h - y];
  if (short <= 0 || distances.some(d => d < 0)) return null;
  let best = -1;
  distances.forEach((d, i) => {
    if ((5 * d <= short || d <= 240) && 3 * d <= short && (best < 0 || d < distances[best])) best = i;
  });
  return edges[best + 1];
}
let floatDifferences = 0;
for (const [x, y, w, h, origin, expected] of [
  [241, 500, 1000, 1000, 0, null],
  [240, 500, 1000, 1000, 0, "left"],
  [301, 500, 1503, 1000, 0, null],
  [240, 450, 900, 900, 2 ** 50, "left"],
  [241, 450, 900, 900, 2 ** 50, null],
]) {
  assert.equal(exactTenths(x, y, w, h), expected);
  const observed = edgeAt({ left: origin, top: 0, width: w / 10, height: h / 10 }, origin + x / 10, y / 10);
  if (observed !== expected) floatDifferences++;
}
console.error(`KD-1: 5 exact fractional fixtures, ${floatDifferences} Lair floating-point difference(s)`);

// KD-2. Flooring a box is only valid with integer required dimensions.
divider = 1.5;
assert.equal(dockFits(two, "1", "2", "left", { width: 481.5, height: 120 }), true);
assert.equal(dockFits(two, "1", "2", "left", { width: 481, height: 120 }), false);

// KD-3. A surviving split keeps its JS ratio while the wire keeps its millionths.
const precise = split(leaf(2), leaf(3));
precise.sizeA = 0.3456789;
const preserved = moveLeaf(split(precise, leaf(1)), "1", "3", "top");
assert.equal(preserved.sizeA, 0.3456789);
assert.equal(ratio(preserved), 345679);

function randomTree(n) {
  if (n === 1) return leaf(rand(12));
  const a = 1 + rand(n - 1);
  return split(randomTree(a), randomTree(n - a), rand(2) ? "h" : "v", 50000 + rand(900001));
}
for (let i = 0; i < count; i++) {
  const tree = randomTree(1 + rand(24));
  const ids = leaves(tree);
  treeCase(`random-tree-${i}`, tree, ids[rand(ids.length)], rand(5) ? ids[rand(ids.length)] : 99, 1 + rand(4));
  const w = rand(1200), h = rand(1200);
  edgeCase(`random-edge-${i}`, rand(w + 3) - 1, rand(h + 3) - 1, w, h);
}
