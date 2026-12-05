import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

// Pinned source excerpts, including surrounding lines specified in the brief.
const excerpts = [
  ["pane-keys", 23, `
const EDGE_TOLERANCE = 4;
const TIE = 2;
`],
  ["pane-keys", 30, `
export function nearestPane(boxes: readonly PaneBox[], fromId: string, dir: PaneDir, tolerance = EDGE_TOLERANCE): string | null {
  const from = boxes.find(box => box.id === fromId);
  if (!from) return null;
  const horizontal = dir === 'left' || dir === 'right';
  const forward = dir === 'right' || dir === 'down' ? 1 : -1;
  const along = (box: PaneBox) => (horizontal ? box.left + box.right : box.top + box.bottom) / 2;
  const across = (box: PaneBox) => (horizontal ? box.top + box.bottom : box.left + box.right) / 2;
  let best: { id: string; overlap: boolean; gap: number; offset: number } | null = null;
  for (const box of boxes) {
    if (box.id === from.id || forward * (along(box) - along(from)) <= 0) continue;
    const gap = horizontal ? (forward > 0 ? box.left - from.right : from.left - box.right) : (forward > 0 ? box.top - from.bottom : from.top - box.bottom);
    if (gap < -tolerance) continue;
    const overlap = (horizontal ? Math.min(box.bottom, from.bottom) - Math.max(box.top, from.top) : Math.min(box.right, from.right) - Math.max(box.left, from.left)) > 0;
    const candidate = { id: box.id, overlap, gap: Math.max(0, gap), offset: Math.abs(across(box) - across(from)) };
    if (!best) { best = candidate; continue; }
    if (candidate.overlap !== best.overlap) { if (candidate.overlap) best = candidate; continue; }
    if (Math.abs(candidate.gap - best.gap) > tolerance / TIE) { if (candidate.gap < best.gap) best = candidate; continue; }
    if (candidate.offset < best.offset) best = candidate;
  }
  return best?.id ?? null;
}
`],
  ["pane-keys", 52, `
const UNIT = 1000;
`],
  ["pane-keys", 55, `
export function treeBoxes(tree: TreeNode, box: Omit<PaneBox, 'id'> = { left: 0, top: 0, right: UNIT, bottom: UNIT }): PaneBox[] {
  if (tree.type === 'leaf') return [{ id: tree.paneId, ...box }];
  if (tree.dir === 'h') {
    const mid = box.left + (box.right - box.left) * tree.sizeA;
    return [...treeBoxes(tree.a, { ...box, right: mid }), ...treeBoxes(tree.b, { ...box, left: mid })];
  }
  const mid = box.top + (box.bottom - box.top) * tree.sizeA;
  return [...treeBoxes(tree.a, { ...box, bottom: mid }), ...treeBoxes(tree.b, { ...box, top: mid })];
}
`],
  ["pane-keys", 131, `
export function focusNthPane(n: number): boolean {
  const boxes = soloOn() && app.tree ? treeBoxes(app.tree) : visibleBoxes();
  const ordered = [...boxes].sort((a, b) => (Math.abs(a.top - b.top) > 1 ? a.top - b.top : a.left - b.left));
  const id = ordered[n - 1]?.id;
`],
  ["pane-keys", 185, `
const DIR_BY_CODE: Readonly<Record<string, PaneDir>> = {
  ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down', KeyH: 'left', KeyL: 'right', KeyK: 'up', KeyJ: 'down',
};
const NTH_BY_LETTER: Readonly<Record<string, number>> = { KeyA: 10, KeyB: 11, KeyC: 12, KeyD: 13, KeyE: 14, KeyF: 15, KeyG: 16 };
`],
  ["pane-keys", 199, `
function leaderAction(event: KeyboardEvent): () => void {
  // 리더 키 재입력은 수식 검사보다 먼저 본다(리더 키 자체가 수식 조합이다).
  if (isLeaderKey(event)) return () => { focusLastPane(); };
  // 그 밖에는 수식 없음 또는 Shift 만 허용한다. Ctrl·Meta·Alt 가 있으면 취소.
  if (event.ctrlKey || event.metaKey || event.altKey) return () => undefined;
  const code = event.code;
  const dir = DIR_BY_CODE[code];
  if (dir) return () => { if (event.shiftKey) swapDirection(dir); else focusDirection(dir); };
  const digit = /^(?:Digit|Numpad)([1-9])$/.exec(code);
  if (digit) return () => { focusNthPane(Number(digit[1])); };
  const letterNth = NTH_BY_LETTER[code];
  if (letterNth) return () => { focusNthPane(letterNth); };
  // ; 를 누르면 직전 칸(리더 키 재입력은 위에서 처리)
  if (code === 'Semicolon') return () => { focusLastPane(); };
  if (code === 'KeyZ') return () => { if (panesMany()) zoomFocusedPane(); };
  if (code === 'KeyX') return () => runCommand('close-pane');
  if (code === 'KeyS') return () => runCommand(event.shiftKey ? 'split-down' : 'split');
  if (code === 'Equal') return () => runCommand('equalize-panes');
  // 다중대화창 세트 다섯 동작(기본 W 개요, ] 다음, [ 이전, Tab 직전, T 새 세트, 설정에서 바꾼 키면 그 키). 명령 처리표의 보일 조건이 없으면 아무 일도 하지 않는다.
  const setCommand = leaderSetCommandAt(code, event.shiftKey);
  if (setCommand) return () => runCommand(setCommand);
  if (code === 'Slash') return () => runCommand('keyboard-cheatsheet');
  return () => undefined;
}

function onLeaderKey(event: KeyboardEvent): void {
  // 리더 대기 중 모달이 떠 있으면 리더를 취소하고 키는 건드리지 않는다.
  // 명령 팔레트(dialog)도 같이 본다.
  if (document.querySelector(\`\${MODALS}, dialog[open]\`)) { cancelLeader(); return; }
  // 수식 키만 눌린 것은 다음 키를 기다린다(Shift+방향을 누르려고 Shift 를 먼저 눌러도 취소되지 않는다).
  if (isModifierOnlyKey(event.key)) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  // 리더를 시작한 키를 계속 누르고 있을 때 생기는 반복 입력은 삼키기만 한다.
`],
  ["pane-drag", 126, `
function segmentSpecs(split: SplitNode): { id: 'a' | 'b' | 'full'; label: string; style?: Partial<CSSStyleDeclaration> }[] {
  if (isLocalHVV(split)) {
    const top = Math.max(5, Math.min(95, ((split.a.sizeA + split.b.sizeA) / 2) * 100));
    return [
      { id: 'a', label: panesText('panes.drag.vTop'), style: { top: '0%', height: \`\${top}%\` } },
      { id: 'b', label: panesText('panes.drag.vBottom'), style: { top: \`\${top}%\`, height: \`\${100 - top}%\` } },
    ];
  }
  if (isLocalVHH(split)) {
    const left = Math.max(5, Math.min(95, ((split.a.sizeA + split.b.sizeA) / 2) * 100));
    return [
      { id: 'a', label: panesText('panes.drag.hLeft'), style: { left: '0%', width: \`\${left}%\` } },
      { id: 'b', label: panesText('panes.drag.hRight'), style: { left: \`\${left}%\`, width: \`\${100 - left}%\` } },
    ];
  }
  return [{ id: 'full', label: split.dir === 'v' ? panesText('panes.drag.hFull') : panesText('panes.drag.vFull') }];
}

/**
 * 표시 트리의 분할 하나에 놓는 경계. 끌거나 방향키(Shift는 크게)로 비율을 바꾸고 두 번 누르면 반반으로 돌아간다.
`],
  ["pane-drag", 201, `
function pathToLeaf(tree: TreeNode, paneId: string, path: Side[] = []): Side[] | null {
  if (tree.type === 'leaf') return tree.paneId === paneId ? path : null;
  return pathToLeaf(tree.a, paneId, [...path, 'a']) ?? pathToLeaf(tree.b, paneId, [...path, 'b']);
}

`],
  ["pane-drag", 214, `
export function setPaneShare(paneId: string, axis: 'width' | 'height', percent: number): PaneShareResult {
  if (paneGestureActive()) return { ok: false, reason: 'gesture' };
  if (!app.tree) return { ok: false, reason: 'missing' };
  const leafPath = pathToLeaf(app.tree, paneId);
  if (!leafPath) return { ok: false, reason: 'missing' };
  const dir: SplitDir = axis === 'height' ? 'v' : 'h';
  let splitPath: Side[] | null = null;
  for (let length = leafPath.length - 1; length >= 0; length--) {
    const candidate = getNodeAtPath(app.tree, leafPath.slice(0, length));
    if (candidate?.type === 'split' && candidate.dir === dir) { splitPath = leafPath.slice(0, length); break; }
  }
  if (!splitPath) return { ok: false, reason: 'missing' };
  const key = splitPath.join(',');
  const line = Array.from(document.querySelectorAll<HTMLElement>('.pane-grid .pane-divider')).find(item => item.dataset.path === key && dirOf(item) === dir);
  const split = line?.parentElement;
  if (!line || !split?.classList.contains('pane-split')) return { ok: false, reason: 'hidden' };
  const mins = dividerMins.get(line) ?? [0, 0];
  const rect = split.getBoundingClientRect();
  const thick = thickness(line, dir);
  const range = legalAbsRange(dir, rect, thick, ...mins, keepOf(splitPath));
  if (!range) return { ok: false, reason: 'range' };
  const second = leafPath[splitPath.length] === 'b';
  const wantA = second ? 1 - percent / 100 : percent / 100;
  const total = dir === 'v' ? rect.height : rect.width;
  const origin = dir === 'v' ? rect.top : rect.left;
  const abs = Math.min(range.max, Math.max(range.min, origin + wantA * (total - thick)));
  const previousA = sizeAt(splitPath);
  commitSize(line, ratioFromAbs(dir, abs, rect, thick, ...mins));
  const nowA = sizeAt(splitPath);
  const share = (value: number) => Math.round((second ? 1 - value : value) * 100);
  return { ok: true, percent: share(nowA), previous: share(previousA) };
}

`],
];

const [copy, seed = "1", count = "100"] = process.argv.slice(2);
const sources = new Map();
const pinned = new Map();
for (const [file, start, literal] of excerpts) {
  if (!sources.has(file)) {
    sources.set(file, readFileSync(join(copy, "src/renderer", file + ".ts"), "utf8").split(/\r?\n/));
  }
  const expected = literal.slice(1, -1).split("\n");
  const actual = sources.get(file).slice(start - 1, start - 1 + expected.length);
  for (let i = 0; i < expected.length; i++) {
    assert.equal(actual[i], expected[i], file + ".ts:" + (start + i));
  }
  pinned.set(file + start, actual.join("\n"));
}
const keys = (line) => pinned.get("pane-keys" + line);
const drag = (line) => pinned.get("pane-drag" + line);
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
const core = evaluate([keys(23), keys(30), keys(52), keys(55), keys(185), drag(201),
  "return {EDGE_TOLERANCE,TIE,UNIT,nearestPane,treeBoxes,DIR_BY_CODE,NTH_BY_LETTER,pathToLeaf};"].join("\n"));
// Lines 133–134 take the host-provided visible boxes and select an ID.
const focusNth = (boxes, n) => evaluate(keys(131).split("\n").slice(2).join("\n") + "\nreturn id;", {boxes, n});
const dirs = ["", "left", "right", "up", "down"];
const keysCode = ["", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "KeyH", "KeyL", "KeyK", "KeyJ",
  ..."ABCDEFGZSX".split("").map(c => "Key" + c), "Equal", "Slash", "Semicolon", "BracketLeft", "Tab",
  ...Array.from({length: 10}, (_, i) => "Digit" + i), ...Array.from({length: 10}, (_, i) => "Numpad" + i),
  "Digit10", "Numpad-1", "Digit９", "Numpad\n", "KeyÅ"];
const command = {"close-pane": 6, split: 7, "split-down": 8, "equalize-panes": 9, "keyboard-cheatsheet": 11};
const leader = (code, flags, set) => {
  const [again, ctrlKey, metaKey, altKey, shiftKey, many] = flags;
  let result = [0, 0];
  evaluate(keys(199).split("\n").slice(0, 24).join("\n") + "\nleaderAction(event)();", {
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
  evaluate(drag(126).split("\n").slice(0, 17).join("\n") + "\nreturn segmentSpecs(split);", {
    split: {dir, a: {sizeA: a}, b: {sizeA: b}},
    isLocalHVV: () => hvv, isLocalVHH: () => vhh, panesText: text => text,
  });

const cases = [];
const encode = x => typeof x === "boolean" ? Number(x) : Object.is(x, -0) ? "-0" : x;
function add(op, input, expected, kd = null, spec = expected) {
  cases.push({op, input: [op, ...input.map(encode)].join(" "), expected: expected.map(encode),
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
  const path = core.pathToLeaf(tree, target);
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
  const path = tree ? core.pathToLeaf(tree, target) : null;
  // Host answers used by the ports. The original function owns the loop and decision.
  const answers = path?.map((_, length) => path.slice(0, length).reduce((node, side) => node[side], tree).dir) ?? [];
  let chosen;
  let absolute;
  let before = true;
  const result = evaluate(drag(214) + "\nreturn setPaneShare(paneId, axis, percent);", {
    paneId: target, axis, percent, app: {tree}, pathToLeaf: core.pathToLeaf, paneGestureActive: () => gesture,
    getNodeAtPath: (root, prefix) => prefix.reduce((node, side) => node[side], root),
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
}
process.stdout.write(JSON.stringify(cases));
