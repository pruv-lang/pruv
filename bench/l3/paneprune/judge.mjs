import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const { layoutSessions, pruneLayout } = await import(pathToFileURL(resolve(process.argv[2])).href);
const { seed, count } = JSON.parse(readFileSync(process.argv[3], 'utf8'));
const bit = Number;
const leaf = id => ({ type: 'leaf', paneId: String(id) });
const split = (a, b) => ({ type: 'split', a, b, dir: 'horizontal' });
const session = (id, terminal = false) => terminal
  ? { terminal: { sessionId: id }, sessionId: 'fallback' }
  : { sessionId: id };
const flags = pane => [!!pane && typeof pane === 'object', !!pane?.terminal,
  typeof pane?.terminal?.sessionId === 'string', typeof pane?.sessionId === 'string'];
const code = ([, terminal, inner, outer]) => terminal ? (inner ? 1 : 0) : (outer ? 2 : 0);
const idAt = (pane, source) => source === 1 ? pane.terminal.sessionId : pane.sessionId;
const emit = (label, expected, wire) => console.log([label, expected, wire.join(' ')].join('\t'));

for (const layout of [null, {}, { panes: 'text' }, { panes: null }]) {
  assert.deepEqual(layoutSessions(layout), []);
  assert.equal(pruneLayout(layout, () => true), null);
}
assert.equal(pruneLayout({ tree: { type: 'leaf', paneId: 7 }, panes: {} }, () => true), null);

for (const terminal of [false, true]) {
  for (const inner of [false, true]) {
    for (const outer of [false, true]) {
      // The inner flag is irrelevant when the terminal is falsy.
      const pane = { terminal: terminal ? { sessionId: inner ? 'inner' : 17 } : 0,
        sessionId: outer ? 'outer' : null };
      const [id] = layoutSessions({ panes: { p: pane } });
      emit('session-code', id === 'inner' ? 1 : id === 'outer' ? 2 : 0,
        ['C', bit(terminal), bit(inner), bit(outer)]);
    }
  }
}

function layoutCase(label, panes) {
  const values = Object.values(panes);
  const columns = values.map(flags);
  const selected = columns.flatMap((f, i) => f[0] && code(f) ? [i] : []);
  const ids = selected.map(i => idAt(values[i], code(columns[i])));
  const actual = layoutSessions({ panes });
  assert.deepEqual(actual, ids, label);
  // Use unique probe strings to recover indices even when the original IDs repeat.
  const tagged = values.map((pane, i) => {
    const [obj, terminal, inner, outer] = columns[i];
    if (!obj) return pane;
    return { terminal: terminal ? { sessionId: inner ? 'i' + i : null } : pane.terminal,
      sessionId: outer ? 'o' + i : null };
  });
  const positions = layoutSessions({ panes: tagged }).map(id => Number(id.slice(1)));
  emit(label, JSON.stringify(positions), ['S', values.length,
    ...[0, 1, 2, 3].flatMap(col => columns.map(f => bit(f[col])))]);
}
layoutCase('empty-layout', {});
layoutCase('object-values-order', { z: session(''), 10: session('same', true),
  2: null, a: { terminal: {}, sessionId: 'ignored' }, b: session('same'),
  c: 42, d: { terminal: false, sessionId: '' }, e: [] });

function treeText(tree) {
  return tree.type === 'leaf' ? 'L' + tree.paneId
    : 'S' + tree.sizeA + '(' + treeText(tree.a) + ',' + treeText(tree.b) + ')';
}

// The duplicate fixtures have exactly one eligible pane and a split root.
function removeFirstOccurrence(tree, paneId) {
  if (tree.type === "leaf") return null;
  if (tree.a.type === "leaf" && tree.a.paneId === paneId) {
    return { tree: tree.b, sibling: tree.b };
  }
  const a = removeFirstOccurrence(tree.a, paneId);
  if (a) return { tree: { ...tree, a: a.tree }, sibling: a.sibling };
  if (tree.b.type === "leaf" && tree.b.paneId === paneId) {
    return { tree: tree.a, sibling: tree.a };
  }
  const b = removeFirstOccurrence(tree.b, paneId);
  return b && { tree: { ...tree, b: b.tree }, sibling: b.sibling };
}

function pruneCase(label, tree, entries, goneIds, focus, duplicate) {
  const kind = [], left = [], right = [], panesAt = [];
  function flatten(node) {
    const i = kind.length;
    const isLeaf = node.type === 'leaf';
    kind.push(isLeaf ? 0 : 1);
    left.push(-1);
    right.push(-1);
    panesAt.push(isLeaf ? Number(node.paneId) : -1);
    if (!isLeaf) {
      node.sizeA = i;
      left[i] = flatten(node.a);
      right[i] = flatten(node.b);
    }
    return i;
  }
  flatten(tree);
  const ids = new Set(goneIds);
  const gone = id => ids.has(id);
  const panes = Object.fromEntries(entries.flatMap((pane, i) => pane === null ? [] : [[i, pane]]));
  const focusedPaneId = focus < 0 ? 'outside' : String(focus);
  const result = pruneLayout({ tree, panes, focusedPaneId }, gone);
  let expected = 'N';
  if (result) {
    const removed = entries.flatMap((pane, i) => pane !== null && !Object.hasOwn(result.panes, i) ? [i] : []);
    const emptied = entries.flatMap((pane, i) => pane && result.panes[i]?.sessionId === null
      && !Object.hasOwn(result.panes[i], 'terminal') && code(flags(pane)) !== 0 ? [i] : []);
    assert(emptied.length <= 1, label);
    expected = [treeText(result.tree), removed.join(','), emptied[0] ?? -1,
      result.focusedPaneId === 'outside' ? -1 : result.focusedPaneId].join('|');
  }
  if (duplicate) {
    assert.equal(expected, duplicate.lair, label);
    const eligible = entries.flatMap((pane, i) => {
      const source = code(flags(pane));
      return source && gone(idAt(pane, source)) ? [i] : [];
    });
    assert.equal(eligible.length, 1);
    const paneId = String(eligible[0]);
    const port = removeFirstOccurrence(tree, paneId);
    let first = port.sibling;
    while (first.type === "split") first = first.a;
    const portFocus = focusedPaneId === paneId ? first.paneId : focus;
    expected = [treeText(port.tree), paneId, -1, portFocus].join("|");
    assert.equal(expected, duplicate.port, label);
  }
  const codes = entries.map(pane => code(flags(pane)));
  emit(label, expected, ['P', kind.length, entries.length, focus, ...kind, ...left, ...right, ...panesAt,
    ...entries.map(pane => bit(pane !== null)), ...codes.map(c => bit(c !== 0)),
    ...entries.map((pane, i) => bit(codes[i] !== 0 && gone(idAt(pane, codes[i]))))]);
}

pruneCase('single-gone', leaf(0), [session('a', true)], ['a'], 0);
pruneCase('single-live', leaf(0), [session('a')], [], 0);
pruneCase('all-gone', split(leaf(0), leaf(1)), [session('a'), session('b')], ['a', 'b'], 0);
pruneCase('nested-sibling-focus', split(leaf(0), split(split(leaf(1), leaf(2)), leaf(3))),
  [session('a'), session('b'), session('c'), session('d')], ['a'], 0);
pruneCase("promoted-sibling-removed-next", split(split(leaf(0), leaf(1)), leaf(2)),
  [session("a"), session("b"), session("c")], ["a", "b"], 0);
pruneCase("plain-shell-terminal", leaf(0), [{ terminal: {}, sessionId: "fallback" }], ["fallback"], 0);
pruneCase('outside-focus', split(leaf(0), leaf(1)), [session('a'), session('b')], ['b'], -1);
pruneCase('focus-on-unused-pane', split(leaf(0), leaf(1)), [session('a'), session('b'), session('a')], ['a'], 2);
pruneCase('terminal-no-fallback', split(leaf(0), leaf(1)),
  [{ terminal: { sessionId: 3 }, sessionId: 'fallback' }, session('engine', true)],
  ['engine', 'fallback'], 1);
pruneCase('falsy-terminal', leaf(0), [{ terminal: '', sessionId: '' }], [''], 0);
pruneCase('missing-pane', split(leaf(0), leaf(1)), [null, session('b')], ['b'], 1);

// Lair checks the root's immediate leaf first. The port visits the deeper left leaf first.
pruneCase('duplicate-right-leaf-priority', split(split(leaf(0), leaf(1)), leaf(0)),
  [session('a'), session('b')], ['a'], 0,
  { lair: 'S1(L0,L1)|0|-1|0', port: 'S0(L1,L0)|0|-1|1' });
pruneCase('duplicate-left-leaf-priority', split(leaf(0), split(leaf(1), leaf(0))),
  [session('a'), session('b')], ['a'], 0,
  { lair: 'S2(L1,L0)|0|-1|1', port: 'S2(L1,L0)|0|-1|1' });

let state = seed >>> 0;
function random(max) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 4294967296 * max);
}
function randomTree(first, end) {
  if (first + 1 === end) return leaf(first);
  const at = first + 1 + random(end - first - 1);
  const a = randomTree(first, at);
  const b = randomTree(at, end);
  return random(2) ? split(a, b) : split(b, a);
}
for (let i = 0; i < count; i++) {
  const n = 1 + random(25);
  const id = j => 'id' + (j % 7);
  const entries = Array.from({ length: n }, (_, j) => [
    null, {}, { terminal: {}, sessionId: id(j) }, session(id(j)), session(id(j), true),
  ][random(5)]);
  const gone = Array.from({ length: 7 }, (_, j) => id(j)).filter(() => random(2));
  pruneCase('random-prune-' + i, randomTree(0, n), entries, gone, random(n + 1) - 1);
  layoutCase('random-layout-' + i, entries);
}
