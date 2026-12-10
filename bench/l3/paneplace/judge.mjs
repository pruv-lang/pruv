// The judge cuts the line ranges below from the pinned Lair files (each checked by sha256), strips the types and
// runs them against a stub host. It prints one JSON case per line: the facts the host would pass to the port, and
// the answer plus the host calls the original made.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const PLACE = 'src/renderer/pane-place.ts';
const TREE = 'src/logic/pane-layout-tree.ts';
const SHARED = 'src/shared/session-run.ts';
// [file, first line, last line, sha256 of those lines joined by \n]; the order is the order of the loaded code.
const RANGES = [
  [SHARED, 11, 11, 'a0152ddd3984656128da3595818647415b807d39428d3669239480a8607818e0'],
  [TREE, 15, 15, '6c34e84754366a113fa19d4569d3a17d2a0abdfeb859a1ca1a418c9da661d905'],
  [PLACE, 23, 25, '6a1090c78c81e79ff79ecb4ecc4b0bd705e4cfff72511a8f3ae75ae944b8500f'],
  [PLACE, 31, 34, '1a790846f3e1744c2555758a602d4657ab03d01e4e3ed725cfef0b20de666082'],
  [PLACE, 37, 39, '9d4b243abf7c3dd11f0340690d9c1118daf244515b47f858f1049ad202350048'],
  [PLACE, 45, 59, '580066eb5558ab0eca65eb047394f1504f0b0a39474bb258144c50bd81f891b0'],
  [PLACE, 67, 72, '15a7ab8af52ba05300bfa9acc0ac58ebf41c4659d4402bf5a76cfc4a75b80069'],
  [PLACE, 78, 81, 'cf86ebfabfbc283f62ee4167c2b0d5cac04a4e8ca0dce86d6f9b0e727ebf5b4d'],
  [PLACE, 89, 117, 'a0db4db14dcf1f5ba83c06959c753856485865246978fb65fa2b90ca894c347d'],
  [PLACE, 119, 145, 'c2e20d89c71d2ff69fa8da57c9a9a5d3de84676ef09850f09889096acc40b56f'],
  [PLACE, 151, 156, 'c8b8b808248c59799887ea1f955d32dc15a80bf6418aac798faadf745b71e0f9'],
  [PLACE, 159, 164, 'fad62f28d1b2cd76aea3a7b1a49e0c25199f1f3298374f01629819be87475666'],
  [PLACE, 174, 193, '8528ea321079b974254b37b03fc61280e7e399b8df828ed739ed32782cf76d52'],
  [PLACE, 196, 200, 'c1c6d9758415329175addb51815716c17c472f20f9a3138bdeef137f0623776a'],
  [PLACE, 203, 214, '6b4152022e9d97d87df400bee546d55881b418e3dd9f7d90afa62830e08f7a5c'],
  [PLACE, 222, 226, '26f1629deff2dcd8c3078bae4080f94d0316d3f25d7bd8428d526493f51d0a2c'],
  [PLACE, 232, 240, 'f6338d4856335df5bb32c403a7d71e698b5799d738ab971134abada78afc9022'],
];

const [source, seedArg = '1', randomArg = '3000'] = process.argv.slice(2);
const files = new Map();
const cuts = RANGES.map(([file, first, last, want]) => {
  if (!files.has(file)) files.set(file, readFileSync(join(source, file), 'utf8').split('\n'));
  const text = files.get(file).slice(first - 1, last).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex'), want, `${file}:${first}-${last}`);
  return text;
});
console.error(`source: ${RANGES.length} line ranges match their sha256`);
const names = [
  'MAX_LEAVES', 'firstEmptyChatPane', 'shownHere', 'setsShowing', 'openInEmptyPane', 'placeInEmptyPane',
  'openInSetOf', 'closeInSetOf', 'openQuietHere', 'openInNamedPane', 'setBrief', 'placeDroppedSession',
  'revealAcrossSets',
];
const compile = new Function(`return (${stripTypeScriptTypes(`(host) => {
  const { app, newChatText, leaves, listSets, setRank, layoutOfSet, currentSetId,
    currentSetName, setNumber, openSession, placeSessionInPane, createSet,
    createAndSwitch, growPane, placeInSet, removeFromSet, keepPlacedHere, placeInPaneOfSet,
    budgetChoiceKey, switchTo, document, HTMLTextAreaElement } = host;
  ${cuts.join('\n').replace(/^export /gm, '')}
  return { ${names.join(', ')} };
}`)})`)();

const codes = { focused: 1, opened: 2, full: 6, none: 7, changed: 8, elsewhere: 9, ok: 20, last: 21 };
const reasons = { setting: 3, room: 4, terminal: 5 };
const placeCode = { kept: 0, focused: 1, opened: 2, full: 6 };
const modeName = [undefined, 'sidebar', 'new-set', 'grow'];
const removeName = ['missing', 'ok', 'last'];
const anchor = 'A';

// Current panes: 0 other chat, 1 empty chat with a blank draft, 2 empty chat with a typed draft, 3 chat showing the
// target, 4 engine terminal showing the target, 5 new chat inside another engine terminal, 6 other chat that still
// holds the target id under showingNew, 7 empty chat whose draft is the case text.
function pane(c, session, kind, id) {
  const p = { id };
  if (kind === 1) return { ...p, showingNew: true, text: '﻿ ' };
  if (kind === 2) return { ...p, showingNew: true, text: ' 한' };
  if (kind === 3) return { ...p, sessionId: session };
  if (kind === 4) return { ...p, terminal: { sessionId: session } };
  if (kind === 5) return { ...p, showingNew: true, terminal: { sessionId: 'other' } };
  if (kind === 6) return { ...p, showingNew: true, sessionId: session, text: '' };
  if (kind === 7) return { ...p, showingNew: true, text: c.text };
  return { ...p, sessionId: 'other' };
}

// Saved leaves: 0 missing entry, 1 query chat, 2 query terminal, 3 target chat, 4 target terminal, 5 other chat,
// 6 entry whose own id is the target but whose terminal is another chat.
function savedEntry(k, query, session) {
  if (k === 1) return { sessionId: query };
  if (k === 2) return { sessionId: query, terminal: { sessionId: query } };
  if (k === 3) return { sessionId: session };
  if (k === 4) return { terminal: { sessionId: session } };
  if (k === 6) return { sessionId: session, terminal: { sessionId: 'other' } };
  return { sessionId: 'other' };
}

class TextArea { constructor(emit) { this.disabled = false; this.focus = () => emit(30); } }

function fixture(c, setQuery) {
  const session = c.session;
  const query = setQuery ?? session;
  const app = {
    panes: c.panes.map((k, i) => pane(c, session, k, i)),
    focusedId: c.focus,
    budgetChoice: new Set([...(c.budget ? [c.target] : []), ...c.budgets]),
    snapshot: { sessions: [{ id: session, terminal: c.terminal }], viewOptions: { emptyPaneOpen: modeName[c.mode] } },
  };
  const sets = c.sets.map((kinds, id) => ({
    id, name: `saved-${id}`, current: id === 0, rank: c.ranks[id] ?? 0,
    layout: kinds === null ? undefined : {
      tree: kinds.map((_, i) => i),
      panes: Object.fromEntries(kinds.flatMap((k, i) => k === 0 ? [] : [[i, savedEntry(k, query, session)]])),
    },
  }));
  const events = [];
  const emit = (...words) => events.push(...words);
  const open = (id, p, who) => {
    assert.equal(id, session);
    assert.equal(who, p === undefined ? 'human' : undefined);
    emit(31, p?.id ?? -1, +(who === 'human'));
  };
  const host = {
    app, newChatText: p => p.text ?? '', leaves: tree => tree ?? [],
    listSets: () => sets, setRank: id => sets[id].rank, layoutOfSet: id => sets[id]?.layout,
    currentSetId: () => 0, currentSetName: () => 'live', setNumber: id => sets[id] ? id + 1 : 0,
    document: { getElementById: () => new TextArea(emit) }, HTMLTextAreaElement: TextArea,
    openSession: open,
    placeSessionInPane: (p, id) => { assert.equal(id, session); emit(32, p.id); },
    createSet: () => { emit(33); return c.created ? { id: 9 } : undefined; },
    createAndSwitch: () => { emit(34); return c.created; },
    growPane: ({ keepFocus, carry }) => {
      emit(35, +keepFocus, +carry);
      if (c.added) app.panes = [...app.panes, pane(c, session, 1, 90), pane(c, session, 1, 91)];
      return ['room', 'ok', 'max'][c.grown];
    },
    placeInSet: (id, _, mode) => {
      emit(36, id, modeName.indexOf(mode));
      return { result: c.otherResult, setId: c.otherResult === 'opened' && mode === 'new-set' ? 9 : id };
    },
    removeFromSet: id => { emit(37, id); return removeName[c.removed]; },
    keepPlacedHere: (_, id) => emit(38, id ?? -1),
    placeInPaneOfSet: (id, p) => { emit(39, id, p); return c.placed; },
    budgetChoiceKey: p => p.id,
    switchTo: (id, who, p) => { assert.equal(who, 'human'); emit(40, id, p); return c.switched; },
  };
  return { oracle: compile(host), app, sets, events, session };
}

let group = 'boundary';
function row(piece, args, value, events = []) {
  assert([...args, ...value, ...events].every(Number.isSafeInteger), `invalid encoded case: ${piece}`);
  console.log(JSON.stringify({ piece, group, input: [piece, ...args].join(' '), want: [...value, ...events].join(' ') }));
}
// The facts the host passes per current pane, as bits for the test line.
function paneBits(app, session) {
  const bits = app.panes.map(p =>
    +Boolean(p.terminal)
    | +Boolean(p.showingNew) << 1
    | +(p.id === app.focusedId) << 2
    | +((p.text ?? '').trim() !== '') << 3
    | +app.budgetChoice.has(p.id) << 4
    | +Boolean((!p.showingNew && !p.terminal && p.sessionId === session) || p.terminal?.sessionId === session) << 5);
  return [bits.length, ...bits];
}
const result = r => r.result === 'kept' ? reasons[r.reason] : codes[r.result];
const brief = s => s ? [s.id, s.number, s.name === 'live' ? 1 : s.name ? s.id + 2 : 0, +s.current, s.panes] : [-1, 0, 0, 0, 0];
function setFacts(sets, query) {
  const ranked = [...sets].sort((a, b) => a.rank - b.rank);
  const flags = [];
  const ends = [];
  for (const s of ranked) {
    for (const id of s.layout?.tree ?? []) {
      const p = s.layout.panes[id];
      flags.push(+(p !== undefined && !p.terminal && p.sessionId === query));
    }
    ends.push(flags.length);
  }
  return { ranked, flags, ends };
}
function placementInputs(c, app) {
  return [c.sets.length > 0 ? 1 : 0, +c.terminal, c.mode, +c.created, c.grown, +c.added, ...paneBits(app, c.session)];
}

async function emitCase(c) {
  {
    const { oracle, app, sets, session } = fixture(c);
    for (const quiet of [false, true]) {
      for (const protect of [false, true]) {
        row('first', [+quiet, +protect, ...paneBits(app, session)], [oracle.firstEmptyChatPane(quiet, protect)?.id ?? -1]);
      }
    }
    row('shown', paneBits(app, session), [+oracle.shownHere(session)]);
    const { ranked, ends, flags } = setFacts(sets, session);
    const places = oracle.setsShowing(session);
    row('sets', [ends.length, ...ends, flags.length, ...flags], places.flatMap(p => [ranked.findIndex(s => s.id === p.setId), p.paneNumber]));
    const id = c.setId;
    const s = sets[id];
    row('brief', [id, +(id === 0), s ? id + 1 : 0, 1, s ? id + 2 : 0, app.panes.length, s?.layout?.tree.length ?? 0], brief(oracle.setBrief(id)));
  }
  for (const quiet of [false, true]) {
    {
      const { oracle, app, events, session } = fixture(c);
      const inputs = placementInputs(c, app);
      const r = oracle.placeInEmptyPane(session, quiet);
      row('place', [+quiet, ...inputs], [result(r), r.setId ?? -1], events);
    }
    {
      const { oracle, app, events, session } = fixture(c);
      const inputs = placementInputs(c, app);
      const r = oracle.openInEmptyPane(session, { quiet });
      row('open', [+quiet, ...inputs], [placeCode[r]], events);
    }
  }
  {
    const { oracle, app, events, session } = fixture(c);
    const inputs = placementInputs(c, app);
    const r = oracle.openQuietHere(session);
    row('quiet', inputs, [result(r), ...brief(r.set)], events);
  }
  {
    const { oracle, app, events, session } = fixture(c, anchor);
    const places = oracle.setsShowing(anchor);
    const other = places[0];
    const entries = Object.values(other?.layout.panes ?? {});
    const already = entries.some(p => p.terminal ? p.terminal.sessionId === session : p.sessionId === session);
    const dst = c.otherResult === 'opened' && c.mode === 2 ? 9 : other?.setId ?? 0;
    const inputs = placementInputs(c, app);
    const r = oracle.openInSetOf(anchor, session);
    row('other', [places.length, ...places.map(p => p.setId), +already, placeCode[c.otherResult], dst,
      other?.layout.tree.length ?? 0, ...inputs], [result(r), ...brief(r.set)], events);
  }
  {
    const { oracle, events, session } = fixture(c);
    const places = oracle.setsShowing(session);
    const r = oracle.closeInSetOf(session);
    row('close', [places.length, ...places.map(p => p.setId), c.removed], [codes[r]], events);
  }
  {
    const { oracle, app, sets, events, session } = fixture(c);
    const id = c.setId;
    const at = id === 0 ? app.panes.findIndex(p => p.id === c.target) : -1;
    const p = app.panes[at];
    const layout = sets[id]?.layout;
    const saved = layout?.panes[c.target];
    const holds = e => e && (e.terminal ? e.terminal.sessionId === session : e.sessionId === session);
    const current = id === 0;
    const here = current ? p && !p.terminal && !p.showingNew && p.sessionId === session : holds(saved);
    const elsewhere = current ? oracle.shownHere(session) : Object.values(layout?.panes ?? {}).some(holds);
    const facts = paneBits(app, session);
    const r = oracle.openInNamedPane(id, c.target, session);
    row('named', [id, c.target, +Boolean(layout?.tree.includes(c.target)), +Boolean(here), +Boolean(elsewhere),
      +c.terminal, +current, at, +c.placed, sets[id] ? id + 1 : 0, app.panes.length,
      layout?.tree.length ?? 0, ...facts], [r.result === 'kept' ? reasons.terminal : result(r), ...brief(r.set)], events);
  }
  {
    const { oracle, app, sets, events, session } = fixture(c);
    const id = c.setId;
    const layout = sets[id]?.layout;
    const leafBits = (layout?.tree ?? []).map(i => {
      const p = layout.panes[i];
      return +(p?.sessionId === session) | +(p?.terminal?.sessionId === session) << 1;
    });
    const inputs = placementInputs(c, app);
    const r = oracle.placeDroppedSession(id, session);
    row('drop', [id, +(id === 0), +Boolean(layout), placeCode[c.otherResult], leafBits.length, ...leafBits, ...inputs],
      [placeCode[r]], events);
  }
  {
    const { oracle, app, events, session } = fixture(c);
    const p = oracle.setsShowing(session)[0];
    const bits = paneBits(app, session);
    const r = await oracle.revealAcrossSets(session);
    row('reveal', [p?.setId ?? -1, +(p?.current ?? false), p?.paneId ?? -1, +c.terminal, +c.switched, ...bits], [+r], events);
  }
}

const base = {
  panes: [], focus: -1, budget: false, budgets: [], target: 0, sets: [[], null, [0, 2, 1, 1]],
  ranks: [0, 2, 1], mode: 0, terminal: false, grown: 0, added: false, created: false,
  otherResult: 'kept', removed: 0, placed: false, switched: false, setId: 0, session: 'S', text: '',
};
const fill = (n, kind) => Array.from({ length: n }, () => kind);
const kinds = [0, 1, 2, 3, 4, 5, 6];
const boundary = [
  {}, {sets: [], setId: 9}, {sets: [null], setId: 0}, {sets: [[1], [1]], ranks: [1, 0]},
  {sets: [[1], [1]], ranks: [0, 0], panes: [4]},
  {sets: [[], [1], [1]], ranks: [0, 0, 0], switched: true},
  ...kinds.flatMap(k => [
    {panes: [k], sets: [[5]], focus: 0},
    {panes: [k, 1, 1], sets: [[5]], terminal: false},
    {panes: [k], sets: [[5]], budget: true},
    {panes: [k, 0], sets: [[5]], budgets: [0], mode: 1},
  ]),
  ...[false, true].flatMap(terminal => [0, 1, 2, 3].flatMap(mode =>
    [0, 1, 2].flatMap(grown => [false, true].map(created =>
      ({ terminal, mode, grown, created, added: created }))))),
  ...['kept', 'opened', 'focused', 'full'].flatMap(otherResult => [0, 1, 2, 3].map(mode =>
    ({ otherResult, mode, removed: mode % 3, setId: 2, target: 0, placed: mode === 2, switched: mode !== 0,
      sets: [[], [], [1, 0, 2, 1]] }))),
  // drop on the current set: an empty pane, only a draft pane, only a budget pane, then no empty pane at the cap
  ...[[[1], []], [[2], []], [[1], [0]], [[2, 1], []], [[1, 1], [0]]].flatMap(([panes, budgets]) =>
    [0, 1, 2].map(grown => ({ panes, budgets, grown, added: grown === 1, mode: 1 }))),
  ...[15, 16, 17].flatMap(n => [0, 1, 2, 3].flatMap(mode => [0, 2, 3].flatMap(kind =>
    [0, 1, 2].map(grown => ({ panes: fill(n, kind === 3 ? 0 : kind), mode, grown, added: grown === 1 }))))),
  // drop on another set: no layout, target shown as chat / terminal / both fields, not shown
  ...[null, [], [3], [4], [6], [5], [0], [5, 3], [5, 4], [1, 2]].flatMap(layout =>
    ['kept', 'opened', 'focused', 'full'].map(otherResult => ({ sets: [[], layout], ranks: [0, 1], setId: 1, otherResult }))),
  // go to a place in the current set or another one
  ...[false, true].flatMap(switched => [
    {sets: [[3], [5]], ranks: [0, 1], switched},
    {sets: [[5], [5, 3]], ranks: [0, 1], switched},
  ]),
];
for (const c of boundary) await emitCase({ ...base, ...c });

// Fixed cases (LMAPWXWY-T1): the text inputs are the draft of a pane and the chat id. The host trims the draft and
// compares ids, so the port sees the resulting facts.
group = 'fixed';
const specials = [...Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' ', '﻿', '\uD800'];
for (const ch of ['', ' \t\r\n ', ...specials]) {
  await emitCase({ ...base, text: ch, panes: [7], sets: [[5]] });
  await emitCase({ ...base, text: `${ch}x`, panes: [7, 1], focus: 0, sets: [[5]] });
}
for (const ch of specials) {
  for (const session of [`S${ch}`, `${ch}S`]) {
    await emitCase({ ...base, session, panes: [0, 3], sets: [[5], [3]], ranks: [0, 1], setId: 1 });
  }
}
for (const n of [0, 1, 16, 17]) {
  for (const kind of [0, 1, 2, 3, 4]) {
    await emitCase({ ...base, panes: fill(n, kind), sets: [fill(n, kind), fill(n, kind)], ranks: [0, 0], setId: n % 2 });
  }
}

group = 'random';
let state = Number(seedArg) >>> 0;
const pick = n => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return Math.floor(state / 2**32 * n); };
const flag = () => pick(2) === 1;
for (let i = 0; i < Number(randomArg); i++) {
  const sets = Array.from({length: pick(6)}, () => pick(5) === 0 ? null : Array.from({length: pick(8)}, () => pick(7)));
  const panes = pick(10) === 0 ? Array.from({length: 14 + pick(5)}, () => [0, 0, 2][pick(3)])
    : Array.from({length: pick(8)}, () => pick(7));
  await emitCase({ ...base, sets, panes, ranks: sets.map(() => pick(4)), focus: pick(panes.length + 1) - 1,
    target: pick(8), setId: pick(3) === 0 ? 0 : pick(sets.length + 2), terminal: pick(4) === 0, budget: flag(),
    budgets: panes.flatMap((_, j) => pick(5) === 0 ? [j] : []), mode: pick(4),
    grown: pick(3), added: flag(), created: flag(), otherResult: ['kept','opened','full','focused'][pick(4)],
    removed: pick(3), placed: flag(), switched: flag() });
}
