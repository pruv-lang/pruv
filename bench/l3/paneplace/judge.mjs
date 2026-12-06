import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Pinned pieces, followed by two private oracle dependencies. Imports and DOM stay out.
const excerpts = [
  [30, `function firstEmptyChatPane(quiet = false): Pane | undefined {
  return app.panes.find(pane => !pane.terminal && pane.showingNew && !(quiet && (pane.id === app.focusedId || newChatText(pane).trim() !== '')));
}`],
  [35, `function shownHere(sessionId: string): boolean {
  return app.panes.some(pane => (!pane.showingNew && !pane.terminal && pane.sessionId === sessionId) || pane.terminal?.sessionId === sessionId);
}`],
  [43, `export function setsShowing(sessionId: string): SetPlace[] {
  const ordered = listSets().map(set => ({ set, rank: setRank(set.id) })).sort((a, b) => a.rank - b.rank);
  const places: SetPlace[] = [];
  for (const { set } of ordered) {
    const layout = layoutOfSet(set.id);
    if (!layout) continue;
    const ids = leaves(layout.tree);
    const at = ids.findIndex(paneId => {
      const entry: SavedLayout['panes'][string] | undefined = layout.panes[paneId];
      return entry !== undefined && !entry.terminal && entry.sessionId === sessionId;
    });
    if (at >= 0) places.push({ setId: set.id, name: set.name, current: set.current, layout, paneId: ids[at], paneNumber: at + 1 });
  }
  return places;
}`],
  [65, `export function openInEmptyPane(sessionId: string, options: { quiet?: boolean } = {}): PlaceResult {
  // 사람이 연 경우 칸 초점만이 아니라 입력창도 받게 한다. 새 칸은 대화가 실릴 때까지 입력창이 잠겨 그 사이 준 초점은 버려지므로,
  // 칸을 바꾸기 전에 입력창에 초점을 둬서 입력창의 '잠기기 전 초점이면 풀릴 때 되돌리기'(composer.ts focusBeforeLock)를 탄다.
  if (options.quiet !== true) focusPromptInput();
  return placeInEmptyPane(sessionId, options.quiet === true).result;
}`],
  [87, `function placeInEmptyPane(sessionId: string, quiet: boolean): InnerPlace {
  if (shownHere(sessionId)) { if (!quiet) openSession(sessionId); return { result: 'focused' }; }
  // 엔진 터미널 대화는 openSession 이 터미널 칸 규칙으로 연다.
  if (app.snapshot?.sessions.find(item => item.id === sessionId)?.terminal) { if (quiet) return { result: 'kept', reason: 'terminal' }; openSession(sessionId); return { result: 'opened' }; }
  const empty = firstEmptyChatPane(quiet);
  if (empty) { if (quiet) placeSessionInPane(empty, sessionId); else openSession(sessionId, empty); return { result: 'opened' }; }
  const mode = emptyPaneSetting();
  if (mode === 'sidebar') return { result: 'kept', reason: 'setting' };
  if (mode === 'new-set') {
    if (quiet) {
      const created = createSet(undefined, [sessionId]);
      return created ? { result: 'opened', setId: created.id } : { result: 'full' };
    }
    // 세트가 최대면 createSet 이 알린다.
    if (!createAndSwitch(undefined, [sessionId])) return { result: 'full' };
    openSession(sessionId);
    return { result: 'opened' };
  }
  // 칸이 최대면 growPane 이 알린다. 좁은 화면·칸을 더할 자리가 없으면 열지 않는다.
  const before = new Set(app.panes.map(pane => pane.id));
  const grown = growPane({ keepFocus: quiet });
  if (grown === 'max') return { result: 'full' };
  if (grown !== 'ok') return { result: 'kept', reason: 'room' };
  const added = app.panes.find(pane => !before.has(pane.id));
  if (!added) return { result: 'kept', reason: 'room' };
  if (quiet) placeSessionInPane(added, sessionId); else openSession(sessionId, added);
  return { result: 'opened' };
}`],
  [128, `export function openInSetOf(anchorSessionId: string, sessionId: string): SetPlaceResult {
  const places = setsShowing(anchorSessionId);
  if (places.some(place => place.current)) {
    return openQuietHere(sessionId);
  }
  const place = places[0];
  if (!place) return { result: 'none' };
  const already = Object.values(place.layout.panes).some(entry => entry.terminal?.sessionId === sessionId || (!entry.terminal && entry.sessionId === sessionId));
  if (already) return { result: 'focused', set: setBrief(place.setId) };
  if (app.snapshot?.sessions.find(item => item.id === sessionId)?.terminal) return { result: 'kept', set: setBrief(place.setId), reason: 'terminal' };
  const mode = emptyPaneSetting();
  const placed = placeInSet(place.setId, sessionId, mode);
  // placeInSet 은 지금 세트가 아닌 세트에만 불리므로 kept 는 sidebar 설정이거나 칸을 더할 자리가 없을 때다.
  return { result: placed.result, set: setBrief(placed.setId), ...(placed.result === 'kept' ? { reason: mode === 'sidebar' ? 'setting' : 'room' } as const : {}) };
}`],
  [148, `export function closeInSetOf(sessionId: string): 'ok' | 'last' | 'none' {
  const place = setsShowing(sessionId).find(item => !item.current);
  if (!place) return 'none';
  const result = removeFromSet(place.setId, sessionId);
  return result === 'missing' ? 'none' : result;
}`],
  [156, `export function openQuietHere(sessionId: string): SetPlaceResult {
  const placed = placeInEmptyPane(sessionId, true);
  // 지금 세트에 넣었으면 백엔드가 받을 때까지 지킨다(B-1039 감사 2). 새 세트(new-set)는 그 세트 생성 저장이 올린다.
  if (placed.result === 'opened' && !placed.setId) keepPlacedHere(sessionId);
  return { result: placed.result, set: setBrief(placed.setId ?? currentSetId()), ...(placed.reason ? { reason: placed.reason } : {}) };
}`],
  [171, `export function openInNamedPane(setId: string, paneId: string, sessionId: string): NamedPlaceResult {
  const answer = (result: NamedPlaceResult['result']): NamedPlaceResult => ({ result, set: setBrief(setId) });
  const layout = layoutOfSet(setId);
  if (!layout || !leaves(layout.tree).includes(paneId)) return answer('changed');
  const current = setId === currentSetId();
  const holds = (entry: SavedLayout['panes'][string] | undefined): boolean => entry !== undefined && (entry.terminal?.sessionId === sessionId || (!entry.terminal && entry.sessionId === sessionId));
  const pane = current ? app.panes.find(candidate => candidate.id === paneId) : undefined;
  const here = current
    ? pane !== undefined && !pane.terminal && !pane.showingNew && pane.sessionId === sessionId
    : holds(layout.panes[paneId]);
  if (here) return answer('focused');
  const elsewhere = current ? shownHere(sessionId) : Object.values(layout.panes).some(holds);
  if (elsewhere) return answer('elsewhere');
  if (app.snapshot?.sessions.find(item => item.id === sessionId)?.terminal) return answer('kept');
  if (!current) return answer(placeInPaneOfSet(setId, paneId, sessionId) ? 'opened' : 'changed');
  if (!pane || pane.terminal || !pane.showingNew || pane.id === app.focusedId || newChatText(pane).trim() !== '' || app.budgetChoice.has(budgetChoiceKey(pane))) return answer('changed');
  placeSessionInPane(pane, sessionId);
  keepPlacedHere(sessionId, paneId);
  return answer('opened');
}`],
  [193, `function setBrief(setId: string): { id: string; number: number; name: string; current: boolean; panes: number } {
  const current = setId === currentSetId();
  const name = current ? currentSetName() : listSets().find(item => item.id === setId)?.name ?? '';
  return { id: setId, number: setNumber(setId), name, current, panes: current ? app.panes.length : leaves(layoutOfSet(setId)?.tree ?? null).length };
}`],
  [215, `export function revealAcrossSets(sessionId: string): Promise<boolean> {
  const places = setsShowing(sessionId);
  if (!places.length) {
    const empty = app.snapshot?.sessions.find(item => item.id === sessionId)?.terminal ? undefined : firstEmptyChatPane();
    if (empty) openSession(sessionId, empty); else openSession(sessionId);
    return Promise.resolve(true);
  }
  return Promise.resolve(goToPlace(sessionId, places[0]));
}`],
  [22, `function emptyPaneSetting(): EmptyPaneOpen {
  return app.snapshot?.viewOptions?.emptyPaneOpen ?? 'grow';
}`],
  [205, `function goToPlace(sessionId: string, place: SetPlace): boolean {
  if (!place.current && !switchTo(place.setId, place.paneId)) return false;
  openSession(sessionId);
  return true;
}`],
];

const [source, seedArg = '1', randomArg = '3000'] = process.argv.slice(2);
const lines = readFileSync(join(source, 'src/renderer/pane-place.ts'), 'utf8').split(/\r?\n/);
for (const [start, block] of excerpts) {
  for (const [offset, line] of block.split('\n').entries()) {
    assert.equal(lines[start + offset - 1], line, `pane-place.ts:${start + offset}`);
  }
}
const names = [
  'firstEmptyChatPane', 'shownHere', 'setsShowing', 'openInEmptyPane', 'placeInEmptyPane',
  'openInSetOf', 'closeInSetOf', 'openQuietHere', 'openInNamedPane', 'setBrief', 'revealAcrossSets',
];
const compile = new Function(`return (${stripTypeScriptTypes(`(host) => {
  const { app, newChatText, leaves, listSets, setRank, layoutOfSet, currentSetId,
    currentSetName, setNumber, focusPromptInput, openSession, placeSessionInPane, createSet,
    createAndSwitch, growPane, placeInSet, removeFromSet, keepPlacedHere, placeInPaneOfSet,
    budgetChoiceKey, switchTo } = host;
  ${excerpts.map(([, block]) => block.replace(/^export /gm, '')).join('\n')}
  return { ${names.join(', ')} };
}`)})`)();

const codes = { focused: 1, opened: 2, full: 6, none: 7, changed: 8, elsewhere: 9, ok: 20, last: 21 };
const reasons = { setting: 3, room: 4, terminal: 5 };
const modeName = [undefined, 'sidebar', 'new-set', 'grow'];
const removeName = ['missing', 'ok', 'last'];
const session = 'S';
const anchor = 'A';
function pane(kind, id) {
  const p = { id };
  if (kind === 1 || kind === 2) return { ...p, showingNew: true, text: kind === 2 ? '\u2003한' : '\uFEFF\u2003' };
  if (kind === 3) return { ...p, sessionId: session };
  if (kind === 4) return { ...p, terminal: { sessionId: session } };
  if (kind === 5) return { ...p, showingNew: true, terminal: { sessionId: 'other' } };
  return { ...p, sessionId: 'other' };
}

function fixture(c, setQuery = session) {
  const app = {
    panes: c.panes.map(pane),
    focusedId: c.focus,
    budgetChoice: new Set(c.budget ? [c.target] : []),
    snapshot: { sessions: [{ id: session, terminal: c.terminal }], viewOptions: { emptyPaneOpen: modeName[c.mode] } },
  };
  const sets = c.sets.map((kinds, id) => ({
    id, name: `saved-${id}`, current: id === 0, rank: c.ranks[id],
    layout: kinds === null ? undefined : {
      tree: kinds.map((_, i) => i),
      panes: Object.fromEntries(kinds.flatMap((k, i) => {
        if (k === 0) return [];
        if (k === 1 || k === 2) return [[i, { sessionId: setQuery, terminal: k === 2 ? { sessionId: setQuery } : undefined }]];
        if (k === 3) return [[i, { sessionId: session }]];
        if (k === 4) return [[i, { terminal: { sessionId: session } }]];
        return [[i, { sessionId: 'other' }]];
      })),
    },
  }));
  const events = [];
  const emit = (...words) => events.push(...words);
  const host = {
    app, newChatText: p => p.text ?? '', leaves: tree => tree ?? [],
    listSets: () => sets, setRank: id => sets[id].rank, layoutOfSet: id => sets[id]?.layout,
    currentSetId: () => 0, currentSetName: () => 'live', setNumber: id => sets[id] ? id + 1 : 0,
    focusPromptInput: () => emit(30),
    openSession: (_, p) => emit(31, p?.id ?? -1),
    placeSessionInPane: (p, _) => emit(32, p.id),
    createSet: () => { emit(33); return c.created ? { id: 9 } : undefined; },
    createAndSwitch: () => { emit(34); return c.created; },
    growPane: ({ keepFocus }) => {
      emit(35, +keepFocus);
      if (c.added) app.panes = [...app.panes, pane(1, 90), pane(1, 91)];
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
    switchTo: (id, p) => { emit(40, id, p); return c.switched; },
  };
  return { oracle: compile(host), app, sets, events };
}

function row(piece, args, value, events = []) {
  assert([...args, ...value, ...events].every(Number.isSafeInteger), `invalid encoded case: ${piece}`);
  console.log(JSON.stringify({ piece, input: [piece, ...args].join(' '), want: [...value, ...events].join(' ') }));
}
function packed(panes, focus) {
  return panes.map(p => {
    if (p.terminal?.sessionId === session || (!p.terminal && !p.showingNew && p.sessionId === session)) return 3;
    if (p.terminal || !p.showingNew) return 0;
    return p.id === focus || p.text.trim() !== '' ? 2 : 1;
  });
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
  const flags = packed(app.panes, app.focusedId);
  return [c.sets.length > 0 ? 1 : 0, +c.terminal, c.mode, +c.created, c.grown, c.added ? 90 : -1, flags.length, ...flags];
}
async function emitCase(c) {
  {
    const { oracle, app, sets } = fixture(c);
    const flags = packed(app.panes, app.focusedId);
    for (const quiet of [false, true]) {
      row('first', [+quiet, ...flags], [oracle.firstEmptyChatPane(quiet)?.id ?? -1]);
    }
    row('shown', flags, [+oracle.shownHere(session)]);
    const { ranked, ends, flags: saved } = setFacts(sets, session);
    const places = oracle.setsShowing(session);
    row('sets', [ends.length, ...ends, ...saved], places.flatMap(p => [ranked.findIndex(s => s.id === p.setId), p.paneNumber]));
    const id = c.setId;
    const s = sets[id];
    row('brief', [id, +(id === 0), s ? id + 1 : 0, 1, s ? id + 2 : 0, app.panes.length, s?.layout?.tree.length ?? 0], brief(oracle.setBrief(id)));
  }
  for (const quiet of [false, true]) {
    {
      const { oracle, app, events } = fixture(c);
      const inputs = placementInputs(c, app);
      const r = oracle.placeInEmptyPane(session, quiet);
      row('place', [+quiet, ...inputs], [result(r), r.setId ?? -1], events);
    }
    {
      const { oracle, app, events } = fixture(c);
      const inputs = placementInputs(c, app);
      const r = oracle.openInEmptyPane(session, { quiet });
      row('open', [+quiet, ...inputs], [r === 'kept' ? 0 : codes[r]], events);
    }
  }
  {
    const { oracle, app, events } = fixture(c);
    const inputs = placementInputs(c, app);
    const r = oracle.openQuietHere(session);
    row('quiet', [1, ...inputs], [result(r), ...brief(r.set)], events);
  }
  {
    const { oracle, app, events } = fixture(c, anchor);
    const places = oracle.setsShowing(anchor);
    const other = places[0];
    const entries = Object.values(other?.layout.panes ?? {});
    const already = entries.some(p => p.terminal ? p.terminal.sessionId === session : p.sessionId === session);
    const placed = c.otherResult === 'kept' ? 0 : codes[c.otherResult];
    const dst = c.otherResult === 'opened' && c.mode === 2 ? 9 : other?.setId ?? -1;
    const inputs = placementInputs(c, app);
    const r = oracle.openInSetOf(anchor, session);
    row('other', [places.length, ...places.map(p => p.setId), +already, placed, dst,
      other?.layout.tree.length ?? 0, ...inputs], [result(r), ...brief(r.set)], events);
  }
  {
    const { oracle, events } = fixture(c);
    const places = oracle.setsShowing(session);
    const r = oracle.closeInSetOf(session);
    row('close', [places.length, ...places.map(p => p.setId), codes[removeName[c.removed]] ?? 0], [codes[r]], events);
  }
  {
    const { oracle, app, sets, events } = fixture(c);
    const id = c.setId;
    const p = app.panes[c.target];
    const layout = sets[id]?.layout;
    const saved = layout?.panes[c.target];
    const holds = e => e && (e.terminal ? e.terminal.sessionId === session : e.sessionId === session);
    const current = id === 0;
    const here = current ? p && !p.terminal && !p.showingNew && p.sessionId === session : holds(saved);
    const elsewhere = current ? oracle.shownHere(session) : Object.values(layout?.panes ?? {}).some(holds);
    const r = oracle.openInNamedPane(id, c.target, session);
    row('named', [id, c.target, +Boolean(layout?.tree.includes(c.target)), +Boolean(here), +elsewhere,
      +c.terminal, +current, +Boolean(p), +Boolean(p?.terminal), +Boolean(p?.showingNew), +(p?.id === c.focus),
      +Boolean(p?.text?.trim()), +c.budget, +c.placed, sets[id] ? id + 1 : 0, app.panes.length,
      layout?.tree.length ?? 0], [r.result === 'kept' ? reasons.terminal : result(r), ...brief(r.set)], events);
  }
  {
    const { oracle, app, events } = fixture(c);
    const p = oracle.setsShowing(session)[0];
    const flags = packed(app.panes, app.focusedId);
    const r = await oracle.revealAcrossSets(session);
    row('reveal', [p?.setId ?? -1, +(p?.current ?? false), p?.paneId ?? -1, +c.terminal, +c.switched, ...flags], [+r], events);
  }
}

const base = {
  panes: [], focus: -1, budget: false, target: 0, sets: [[], null, [0, 2, 1, 1]],
  ranks: [0, 2, 1], mode: 0, terminal: false, grown: 0, added: false, created: false,
  otherResult: 'kept', removed: 0, placed: false, switched: false, setId: 0,
};
const boundary = [
  {}, {sets: [], setId: 9}, {sets: [null], setId: 0}, {sets: [[1], [1]], ranks: [1, 0]},
  {sets: [[1], [1]], ranks: [0, 0], panes: [4]},
  {sets: [[], [1], [1]], ranks: [0, 0, 0], switched: true},
  ...[0, 1, 2, 3, 4, 5].flatMap(k => [
    {panes: [k], sets: [[5]], focus: 0},
    {panes: [k, 1, 1], sets: [[5]], terminal: false},
    {panes: [k], sets: [[5]], budget: true},
  ]),
  ...[false, true].flatMap(terminal => [0, 1, 2, 3].flatMap(mode =>
    [0, 1, 2].flatMap(grown => [false, true].map(created =>
      ({ terminal, mode, grown, created, added: created }))))),
  ...['kept', 'opened', 'focused', 'full'].flatMap(otherResult => [0, 1, 2].map(mode =>
    ({ otherResult, mode, removed: mode, setId: 2, target: 0, placed: mode === 2, switched: mode !== 0,
      sets: [[], [], [1, 0, 2, 1]] }))),
];
for (const c of boundary) await emitCase({ ...base, ...c });

let state = Number(seedArg) >>> 0;
const pick = n => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return Math.floor(state / 2**32 * n); };
const flag = () => pick(2) === 1;
for (let i = 0; i < Number(randomArg); i++) {
  const sets = Array.from({length: pick(6)}, () => pick(5) === 0 ? null : Array.from({length: pick(8)}, () => pick(6)));
  const panes = Array.from({length: pick(8)}, () => pick(6));
  await emitCase({ ...base, sets, panes, ranks: sets.map(() => pick(4)), focus: pick(panes.length + 1) - 1,
    target: pick(8), setId: pick(sets.length + 2), terminal: flag(), budget: flag(), mode: pick(4),
    grown: pick(3), added: flag(), created: flag(), otherResult: ['kept','opened','full','focused'][pick(4)],
    removed: pick(3), placed: flag(), switched: flag() });
}
