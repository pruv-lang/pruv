import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

const [copy, seed = "1", count = "20000"] = process.argv.slice(2);
const manifest = {
  keys: ["src/renderer/pane-keys.ts", "8083ee3568f3076f6da4c29358cded42bb5fa29e6eca66600bfc6facdc7f2746"],
  drag: ["src/renderer/pane-drag.ts", "0728cbab3778259c9cd990d321feff8c203b064dff5a96599ffec2fa0aae6bc1"],
  tree: ["src/logic/pane-layout-tree.ts", "e6e6ff11a7a5cdc18319635e830cf0c728f0183fdf009309c9cda56e75b7c9f0"],
};
const sources = Object.fromEntries(Object.entries(manifest).map(([key, [file, digest]]) => {
  const blob = readFileSync(join(copy, file));
  assert.equal(createHash("sha256").update(blob).digest("hex"), digest, file);
  return [key, blob.toString("utf8").split("\n")];
}));
const cut = (key, start, end) => sources[key].slice(start - 1, end).join("\n");
const keys = (start, end) => cut("keys", start, end);
const drag = (start, end) => cut("drag", start, end);
const treeCut = (start, end) => cut("tree", start, end);
const shareSource = drag(212, 265);
const compiled = new Map();
function evaluate(source, args = {}) {
  const names = Object.keys(args).join(",");
  const key = names + "\n" + source;
  if (!compiled.has(key)) {
    const wrapped = "(function(" + names + ") {\n" + source.replace(/^export /gm, "") + "\n})";
    compiled.set(key, Function("return " + stripTypeScriptTypes(wrapped))());
  }
  return compiled.get(key)(...Object.values(args));
}
const treeCore = evaluate([
  treeCut(16, 21), treeCut(31, 60), treeCut(125, 134), treeCut(224, 239), treeCut(409, 427),
  "return {clampRatioMinPx, getNodeAtPath, setSizeAtPath, treeRequiredWidth, treeRequiredHeight, pathToLeaf, boxAtPath};",
].join("\n"));
const core = evaluate([keys(23, 24), keys(30, 50), keys(52, 52), keys(55, 63), keys(185, 188),
  "return {EDGE_TOLERANCE,TIE,UNIT,nearestPane,treeBoxes,DIR_BY_CODE,NTH_BY_LETTER};"].join("\n"));
// Lines 133–134 take the host-provided visible boxes and select an ID.
const focusNth = (boxes, n) => evaluate(keys(133, 134) + "\nreturn id;", {boxes, n});
const dirs = ["", "left", "right", "up", "down"];
const keysCode = ["", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "KeyH", "KeyL", "KeyK", "KeyJ",
  ..."ABCDEFGZSX".split("").map(c => "Key" + c), "Equal", "Slash", "Semicolon", "BracketLeft", "Tab",
  ...Array.from({length: 10}, (_, i) => "Digit" + i), ...Array.from({length: 10}, (_, i) => "Numpad" + i),
  "Digit10", "Numpad-1", "Digit９", "Numpad\n", "KeyÅ"];
const command = {"close-pane": 6, split: 7, "split-down": 8, "equalize-panes": 9, "keyboard-cheatsheet": 11};
const leader = (code, flags, set) => {
  const [again, ctrlKey, metaKey, altKey, shiftKey, many] = flags;
  let result = [0, 0];
  evaluate(keys(199, 222) + "\nleaderAction(event)();", {
    ...core, event: {code, ctrlKey, metaKey, altKey, shiftKey},
    isLeaderKey: () => again, panesMany: () => many,
    focusLastPane: () => { result = [1, 0]; },
    focusDirection: dir => { result = [2, dirs.indexOf(dir)]; },
    swapDirection: dir => { result = [3, dirs.indexOf(dir)]; },
    focusNthPane: index => { result = [4, index]; },
    zoomFocusedPane: () => { result = [5, 0]; },
    leaderSetCommandAt: () => set,
    runCommand: name => { result = typeof name === "number" ? [10, name] : [command[name], 0]; },
  });
  return result;
};
const segments = (dir, hvv, vhh, a, b) =>
  evaluate(drag(130, 146) + "\nreturn segmentSpecs(split);", {
    split: {dir, a: {sizeA: a}, b: {sizeA: b}},
    isLocalHVV: () => hvv, isLocalVHH: () => vhh, panesText: text => text,
  });

const cases = [];
const encode = x => typeof x === "boolean" ? Number(x) : Object.is(x, -0) ? "-0" : x;
function add(op, input, expected, kd = null, spec = expected, label = op) {
  cases.push({op, label, input: [op, ...input.map(encode)].join(" "), expected: expected.map(encode),
              kd, spec: spec.map(encode)});
}
let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const hex = text => Buffer.from(text).toString("hex") || "-";
add("constants", [], [core.EDGE_TOLERANCE, core.TIE, core.UNIT]);
for (const code of keysCode) {
  add("tables", [hex(code)], [dirs.indexOf(core.DIR_BY_CODE[code] ?? ""), core.NTH_BY_LETTER[code] ?? 0]);
  for (let mask = 0; mask < 64; mask++) {
    const flags = Array.from({length: 6}, (_, i) => !!(mask & (1 << i)));
    for (const set of [0, 3]) add("leader", [hex(code), ...flags, set], leader(code, flags, set));
  }
}

const box = (id, left, top, right = left + 10, bottom = top + 10) => ({id, left, top, right, bottom});
function nearest(boxes, target, dir, tolerance) {
  const coords = boxes.flatMap(({id, left, top, right, bottom}) => [hex(id), left, top, right, bottom]);
  const id = core.nearestPane(boxes, target, dirs[dir], tolerance);
  // Duplicate source IDs are excluded by Lair. Duplicate target IDs are skipped together.
  add("nearest", [dir, tolerance, hex(target), boxes.length, ...coords], [boxes.findIndex(b => b.id === id)]);
}
function insertion(boxes, n) {
  const order = [];
  for (let i = 0; i < boxes.length; i++) {
    let j = i;
    const {top, left} = boxes[i];
    while (j > 0) {
      const prev = boxes[order[j - 1]];
      const dy = top - prev.top;
      if (!((Math.abs(dy) > 1 ? dy : left - prev.left) < 0)) break;
      order[j] = order[j - 1];
      j--;
    }
    order[j] = i;
  }
  return [order[n - 1] ?? -1];
}
function order(boxes, n) {
  const expected = boxes.findIndex(b => b.id === focusNth(boxes, n));
  const kd = boxes.length > 22 ? "KD-1" : null;
  add("order", [n, boxes.length, ...boxes.flatMap(b => [b.left, b.top])],
      [expected], kd, kd ? insertion(boxes, n) : [expected]);
}
nearest([box("a",0,0,0,0),box("b",2,0,2,0)], "a", 2, 0);
for (const boxes of [[], [box("a", 0, 0)], [box("a",0,0),box("b",6,0),box("c",5,0)],
  [box("a",0,0),box("no overlap",18,30),box("overlap",30,9),box("target",9,4)],
  [box("a",0,0),box("a",9,0),box("b",10,0)], Array.from({length: 22}, (_, i) => box(String(i), 22-i, 0))]) {
  for (const dir of [1,2,3,4]) for (const tol of [0,1,4]) for (const target of ["a","absent"]) nearest(boxes, target, dir, tol);
  if (new Set(boxes.map(b => b.id)).size === boxes.length) for (const n of [0,1,2,boxes.length,boxes.length+1]) order(boxes, n);
}
const leaf = paneId => ({type: "leaf", paneId});
const split = (dir, sizeA, a, b) => ({type: "split", dir, sizeA, a, b});
function flatten(tree, rows = []) {
  const i = rows.length;
  const row = [0, 0, 0, -1, -1, hex(tree.paneId ?? "")];
  rows.push(row);
  if (tree.type === "split") {
    row[0] = 1; row[1] = tree.dir === "h" ? 1 : 2; row[2] = tree.sizeA;
    row[3] = flatten(tree.a, rows); row[4] = flatten(tree.b, rows);
  }
  return i;
}
function treeCases(tree, target) {
  const rows = [];
  flatten(tree, rows);
  const input = [rows.length, ...rows.flat()];
  const boxes = core.treeBoxes(tree);
  const leaves = rows.flatMap((row, index) => row[0] === 0 ? [index] : []);
  add("tree", input, [boxes.length, ...boxes.flatMap((b, i) =>
    [leaves[i], hex(b.id), b.left, b.top, b.right, b.bottom])]);
  const path = treeCore.pathToLeaf(tree, target);
  add("path", [hex(target), ...input], [path?.length ?? -1, ...(path ?? []).map(side => side === "a" ? 0 : 1)]);
}
add("tree", [0], [0]);
add("path", ["-",0], [-1]);
treeCases(leaf(""), "");
treeCases(leaf("one"), "one");
treeCases(leaf("one"), "missing");
treeCases(split("v", 0, leaf("같음"), leaf("같음")), "같음");
const shareTree = split("h", .6, leaf("a"), split("v", .4, leaf("b"), split("h", .9, leaf("c"), leaf("d"))));
for (const target of ["a","b","c","d","missing"]) treeCases(shareTree, target);
let deep = leaf("end");
for (let i = 0; i < 100; i++) deep = split(i % 2 ? "h" : "v", .5, leaf(String(i)), deep);
treeCases(deep, "end");

for (const dir of [1,2]) for (const hvv of [false,true]) for (const vhh of [false,true]) {
  for (const [a,b] of [[0,0],[1,1],[0,1],[.05,.05],[.95,.95],["NaN",0]]) {
    const actual = segments(dir === 1 ? "h" : "v", hvv, vhh, Number(a), b);
    const kind = actual.length === 2
      ? ("top" in actual[0].style ? 1 : 2)
      : (actual[0].label.endsWith("hFull") ? 3 : 4);
    const kd = a === "NaN" && actual.length === 2 ? "KD-2" : null;
    const cut = actual.length === 1 ? 0 : parseFloat(actual[1].style.top ?? actual[1].style.left);
    const rest = actual.length === 1 ? 0 : parseFloat(actual[1].style.height ?? actual[1].style.width);
    if (actual.length === 2) {
      assert.deepEqual(actual.map(x => x.id), ["a","b"]);
      assert.equal(actual[0].style.top ?? actual[0].style.left, "0%");
      assert.equal(actual[0].style.height ?? actual[0].style.width, cut + "%");
    } else assert.equal(actual[0].id, "full");
    add("segment", [dir,hvv,vhh,a,b], [kind, Number.isNaN(cut) ? "NaN" : cut, Number.isNaN(rest) ? "NaN" : rest],
        kd, kd ? [kind,95,5] : [kind,cut,rest]);
  }
}

function share(tree, target, axis, gesture, visible, hasRange, percent, previous, now, signedZero = false) {
  const axisCode = axis === "height" ? 2 : 1;
  const dir = axisCode === 2 ? "v" : "h";
  const rect = {width: 103, height: 202, left: 7, top: -5};
  const thick = 3;
  const range = signedZero ? {min: 0, max: -0} : {min: 20, max: 80};
  const path = tree ? treeCore.pathToLeaf(tree, target) : null;
  // Host answers used by the ports. The original function owns the loop and decision.
  const answers = path?.map((_, length) => path.slice(0, length).reduce((node, side) => node[side], tree).dir) ?? [];
  let chosen;
  let absolute;
  let before = true;
  const result = evaluate(shareSource + "\nreturn setPaneShare(paneId, axis, percent);", {
    paneId: target, axis, percent, app: {tree}, pathToLeaf: treeCore.pathToLeaf, paneGestureActive: () => gesture,
    getNodeAtPath: treeCore.getNodeAtPath, paneGridBox: () => visible ? {visible: true} : null,
    dividerPx: () => thick,
    document: {querySelectorAll: () => {
      if (!visible) return [];
      return answers.map((_, i) => ({dataset: {path: path.slice(0,i).join(",")},
        parentElement: {classList: {contains: () => true}, getBoundingClientRect: () => rect}}));
    }},
    dirOf: line => answers[line.dataset.path === "" ? 0 : line.dataset.path.split(",").length],
    dividerMins: new Map(), thickness: () => thick, keepOf: prefix => { chosen = prefix.length; },
    legalAbsRange: () => hasRange ? range : null, ratioFromAbs: (_, abs) => { absolute = abs; },
    sizeAt: () => before ? previous : now, commitSize: () => { before = false; },
  });
  const reason = {gesture:1,missing:2,hidden:3,range:4};
  const status = result.ok ? 0 : reason[result.reason];
  add("share", [axisCode, gesture, !!tree, !!path, visible, hasRange, percent, previous, now,
    rect.width, rect.height, rect.left, rect.top, thick, range.min, range.max,
    answers.length, ...answers.map(d => d === "h" ? 1 : 2), ...(path ?? []).map(s => s === "b")],
    result.ok ? [status,chosen,absolute,result.percent,result.previous] : [status],
    signedZero ? "KD-3" : null,
    signedZero ? [status,chosen,"either zero",result.percent,result.previous] : undefined);
}
for (const tree of [null,shareTree]) for (const target of ["a","b","c","d","missing"]) {
  for (const axis of ["width","height"]) for (let mask = 0; mask < 8; mask++) {
    share(tree,target,axis,!!(mask&1),!!(mask&2),!!(mask&4),-30,.125,1.005);
    share(tree,target,axis,!!(mask&1),!!(mask&2),!!(mask&4),120,.375,.625);
  }
}

share(shareTree,"a","width",false,true,true,0,.125,-.001,true);
share(shareTree,"a","width",false,true,true,0,.125,-.001);
order([box("a", 2, 0), box("b", 1, .75), box("c", 0, 1.5)], 2);

function splitEntries(tree, path = [], entries = []) {
  if (tree?.type === "split") {
    entries.push({key: path.join(","), size: tree.sizeA});
    splitEntries(tree.a, [...path, "a"], entries);
    splitEntries(tree.b, [...path, "b"], entries);
  }
  return entries;
}

function shareDecision(label, tree, target, axis, percent, options = {}) {
  const {gesture = false, grid = {width: 1300, height: 900, visible: false},
    line = true, parent = true, hasRange = true, gap = 1} = options;
  const dir = axis === "height" ? "v" : "h";
  const axisCode = Number(dir === "v") + 1;
  const mode = grid ? (grid.visible ? 1 : 2) : 0;
  const path = tree ? treeCore.pathToLeaf(tree, target) : null;
  const entries = splitEntries(tree);
  const rect = {width: 1100, height: 800, left: 7, top: -5};
  const range = {min: 250, max: 650};
  const app = {tree};
  const steps = (path ?? []).map((side, i) => {
    const prefix = path.slice(0, i);
    const node = treeCore.getNodeAtPath(tree, prefix);
    const box = mode === 1 ? rect : grid && treeCore.boxAtPath(tree, prefix, grid, gap);
    return {side, node, box, key: prefix.join(","), slot: entries.findIndex(entry => entry.key === prefix.join(",")),
      minWidthA: treeCore.treeRequiredWidth(node.a, gap), minWidthB: treeCore.treeRequiredWidth(node.b, gap),
      minHeightA: treeCore.treeRequiredHeight(node.a, gap), minHeightB: treeCore.treeRequiredHeight(node.b, gap)};
  });
  let chosen = -1;
  let absolute = 0;
  let reasonMode = 0;
  let observedAxis = 0;
  let minA = 0;
  let minB = 0;
  let lastRatio;
  const effects = [];
  const lines = steps.map(step => ({
    dataset: {path: step.key, dir: step.node.dir},
    parentElement: {classList: {contains: name => parent && name === "pane-split"},
      getBoundingClientRect: () => rect},
  }));
  const minima = new Map(lines.map((item, i) => {
    const step = steps[i];
    return [item, dir === "h" ? [step.minWidthA, step.minWidthB] : [step.minHeightA, step.minHeightB]];
  }));
  const observedRatio = (direction, value, total, thickness, a, b) => {
    observedAxis = direction === "v" ? 2 : 1;
    minA = a;
    minB = b;
    lastRatio = treeCore.clampRatioMinPx(direction, value, total, thickness, a, b);
    return lastRatio;
  };
  const result = evaluate(shareSource + "\nreturn setPaneShare(paneId, axis, percent);", {
    paneId: target, axis, percent, app, ...treeCore,
    paneGestureActive: () => gesture,
    getNodeAtPath(root, prefix) {
      const node = treeCore.getNodeAtPath(root, prefix);
      if (chosen < 0 && node?.type === "split" && node.dir === dir) chosen = prefix.length;
      return node;
    },
    paneGridBox() { reasonMode = mode; return grid; },
    dividerPx: () => gap,
    document: {querySelectorAll: () => line ? lines : []},
    dirOf: item => item.dataset.dir,
    dividerMins: minima, thickness: () => gap, keepOf: () => undefined,
    legalAbsRange: () => hasRange ? range : null,
    sizeAt: prefix => treeCore.getNodeAtPath(app.tree, prefix).sizeA,
    ratioFromAbs(direction, abs, bounds, thickness, a, b) {
      absolute = abs;
      const vertical = direction === "v";
      const total = vertical ? bounds.height : bounds.width;
      const origin = vertical ? bounds.top : bounds.left;
      const gapPx = Math.max(0, thickness);
      return total > 0 ? observedRatio(direction, (abs - origin + gapPx) / (total + gapPx),
                                       total, gapPx, a, b) : 0.5;
    },
    commitSize(item, ratio) {
      effects.push(1);
      const prefix = item.dataset.path ? item.dataset.path.split(",") : [];
      app.tree = treeCore.setSizeAtPath(app.tree, prefix, ratio);
    },
    clampRatioMinPx: observedRatio,
    applyTreeSizes(updated) { effects.push(2); app.tree = updated; },
    sizeCommitted() { effects.push(3); },
  });
  const codes = {gesture: 1, missing: 2, hidden: 3, range: 4};
  const side = chosen < 0 ? 0 : path[chosen] === "b" ? 2 : 1;
  const status = result.ok ? 0 : codes[result.reason];
  const outcome = result.ok ? [result.previous, result.percent, lastRatio, absolute, minA, minB] : [];
  add("decision", [
    axisCode, gesture, percent, mode, line, parent, hasRange, gap, range.min, range.max,
    steps.length, ...steps.flatMap(step => [
      step.node.dir === "v" ? 2 : 1, step.side === "b" ? 2 : 1, step.slot,
      step.box?.width ?? 0, step.box?.height ?? 0, step.box?.left ?? 0, step.box?.top ?? 0,
      step.minWidthA, step.minWidthB, step.minHeightA, step.minHeightB,
    ]),
    entries.length, ...entries.map(entry => entry.size),
  ], [status, chosen, side, reasonMode, observedAxis, ...outcome,
    effects.length, ...effects, ...splitEntries(app.tree).map(entry => entry.size)],
  null, undefined, label);
}

const unequal = split("h", .5, leaf("a"), split("h", .5, leaf("b"), leaf("c")));
for (const [label, tree, target, axis, percent, options] of [
  ["no-grid", shareTree, "d", "width", 40, {grid: null}],
  ["visible-no-divider", shareTree, "d", "width", 40, {grid: {visible: true}, line: false}],
  ["visible-wrong-parent", shareTree, "d", "width", 40, {grid: {visible: true}, parent: false}],
  ["visible-no-range", shareTree, "d", "width", 40, {grid: {visible: true}, hasRange: false}],
  ["visible-commit", shareTree, "c", "width", 40, {grid: {visible: true}}],
  ["visible-height-side-b", shareTree, "d", "height", 60, {grid: {visible: true}}],
  ["hidden-nested-width-a", shareTree, "c", "width", 85, {grid: {width: 2600, height: 1000}}],
  ["hidden-nested-width-b", shareTree, "d", "width", 36, {grid: {width: 2600, height: 1000}}],
  ["hidden-nested-height-a", shareTree, "b", "height", 62, {}],
  ["hidden-nested-height-b", shareTree, "d", "height", 62, {}],
  ["one-pixel-too-small", unequal, "a", "width", 40, {grid: {width: 721, height: 850}}],
  ["exact-minimum-sum", unequal, "a", "width", 40, {grid: {width: 722, height: 850}}],
  ["hidden-percent-out-of-range", unequal, "a", "width", -25, {}],
  ["hidden-unchanged", unequal, "a", "width", 50, {}],
  ["ratio-changes-rounded-share-unchanged", unequal, "a", "width", 50.4, {}],
  ["gesture-before-missing-tree", null, "missing", "width", 40, {gesture: true, grid: null}],
  ["missing-path-before-grid", shareTree, "missing", "height", 60, {grid: null}],
  ["missing-axis", split("h", .5, leaf("a"), leaf("b")), "a", "height", 40, {}],
]) shareDecision(label, tree, target, axis, percent, options);

function randomTree(n, i = 0) {
  if (n === 1) return leaf("pane" + i);
  const left = 1 + rand(n - 1);
  return split(rand(2) ? "h" : "v", rand(101) / 100, randomTree(left, i), randomTree(n - left, i + left));
}
for (let i = 0; i < Number(count); i++) {
  const n = 1 + rand(22);
  const boxes = Array.from({length:n}, (_, j) => box("b"+j,rand(200)-100,4*rand(20)+rand(2)));
  nearest(boxes,"b"+rand(n),1+rand(4),[0,1,4][rand(3)]);
  order(boxes,rand(n+2));
  if (i % 10 === 0) order(Array.from({length:40}, (_, j) => box(String(j),rand(80),rand(7)*.75)),1+rand(40));
  const tree = randomTree(1+rand(15));
  const target = "pane"+rand(15);
  treeCases(tree,target);
  share(tree,target,rand(2) ? "height" : "width",false,true,true,rand(241)-60,rand(101)/100,rand(101)/100);
  const gridMode = rand(3);
  shareDecision("seeded-" + i, tree, target, rand(2) ? "height" : "width", rand(241)-60, {
    grid: gridMode === 0 ? null : {width: 200 + rand(2000), height: 100 + rand(1500), visible: gridMode === 1},
    gesture: rand(20) === 0, line: rand(8) !== 0, parent: rand(8) !== 0, hasRange: rand(8) !== 0,
    gap: rand(8),
  });
}
process.stdout.write(JSON.stringify(cases));
