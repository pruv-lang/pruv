// Usage: node judge.mjs <lair-copy> <cases.json> [--print-cuts]
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, casesFile, flag] = process.argv.slice(2);
const path = "src/renderer/palette.ts";
const source = (copy === "-"
  ? execFileSync("git", ["-C", "/Users/spica4345/Projects/lair", "show", "6fc47362c:" + path], { encoding: "utf8" })
  : readFileSync(join(copy, path), "utf8")).split("\n");
const cut = (first, last) => source.slice(first - 1, last).join('\n');
const definitions = [cut(66, 76), cut(79, 99), cut(133, 156), cut(212, 218), cut(242, 248)];
const render = cut(250, 295);
const browse = cut(287, 292);
const first = cut(319, 324);
const keys = cut(378, 379);
const cuts = [...definitions, render, browse, first, keys];
for (const piece of cuts) {
  const lines = piece.split('\n');
  assert(source.some((_, i) => lines.every((line, j) => line === source[i + j])));
}
if (flag === '--print-cuts') {
  process.stdout.write(JSON.stringify(cuts));
  process.exit(0);
}

const prelude = `
const composerText = (key, args) => args?.title ?? key;
const commandsText = (key, args) => args?.name ?? key;
const placeholderText = () => '';
const GROUP_ICON = {};
const searchTokens = query => query;
const backEntry = () => ({ back: true });
const commandEntry = (id, group) => ({ command: id, group });
const changeState = () => {};
const node = () => ({});
let opened, COMMAND_INFO, COMMAND_TABLE, COMMAND_GROUP_ORDER, app, paletteState, input;
let localStorage, listedSessions, listSets, legacyGroups, focusedPane, commandVisible, matchScore;
const switchSession = id => { opened = ['Session', id]; };
const switchTo = id => { opened = ['Set', id]; };
`;

const fakeLair = `
const groups = ['go', 'chat', 'pane', 'view', 'project', 'settings', 'help'];
const state = c => c.state === 'InGroup' ? { group: c.group } : c.state === 'Legacy' ? 'legacy' : 'top';
const picked = entry => {
  opened = null;
  entry.run();
  return opened;
};
const renderRow = entry => {
  if (entry.back) return ['Back', ''];
  if (entry.command !== undefined) {
    const section = { now: 'Now', frequent: 'Frequent', recent: 'Recent', start: 'Start' }[entry.group.split('.').at(-1)];
    return [paletteState === 'top' && !input.value.trim() ? section : 'Command', entry.command];
  }
  if (entry.count !== undefined) return ['Browse', entry.label.split('.').at(-1)];
  if (entry.label === 'composer.palette.legacyOpen') return ['Legacy', 'legacy'];
  return picked(entry);
};
export function evaluate(c) {
  const commands = c.cmds ?? (c.visible ?? []).map(id => [id, '_', true, null, null]);
  const known = c.known ?? commands.map(([id]) => id);
  COMMAND_INFO = Object.fromEntries(known.map(id => [id, { group: '_' }]));
  const visible = new Map();
  const scores = new Map();
  for (const [id, group, shown, label, kw] of commands) {
    COMMAND_INFO[id] = { group };
    visible.set(id, shown);
    scores.set('label:' + id, label);
    scores.set('kw:' + id, kw);
  }
  const topGroups = c.groups ?? groups.map(group => [group, 0, 0]);
  COMMAND_GROUP_ORDER = topGroups.map(([group]) => group);
  if (c.k === 'top' || c.k === 'render') {
    for (const [group, n] of topGroups) {
      for (let i = 0; i < n; i++) {
        const id = '@browse-' + group + '-' + i;
        COMMAND_INFO[id] = { group };
        visible.set(id, true);
      }
    }
  }
  COMMAND_TABLE = [...visible.keys()].map(id => ({ id }));
  commandVisible = id => visible.get(id);
  const counts = c.rawCounts ?? Object.fromEntries(c.counts ?? []);
  const storage = {
    [RECENT_KEY]: c.recentJSON ?? JSON.stringify(c.raw ?? c.recent ?? []),
    [COUNTS_KEY]: c.countJSON ?? JSON.stringify(counts),
  };
  localStorage = {
    getItem: key => storage[key],
    setItem: (key, value) => { storage[key] = value; },
  };
  app = { backendUnavailable: !!c.offline, creating: !!c.creating, snapshot: { attention: c.attention ? [true] : [] } };
  focusedPane = () => c.current == null ? null : { sessionId: c.current };
  const sessions = (c.sessions ?? []).map(([id, score, ms]) => {
    scores.set('session:' + id, score);
    return { id, title: 'session:' + id, updatedAt: new Date(ms).toISOString() };
  });
  listedSessions = () => sessions;
  const sets = (c.sets ?? []).map(([id, current, number, score]) => {
    scores.set('set:' + id, score);
    return { id, current, number, name: 'set:' + id };
  });
  listSets = () => sets;
  const legacyItems = (c.legacy ?? []).map(([id, score]) => {
    const label = 'legacy:' + id;
    scores.set('composer.palette.legacyGroup ' + label, score);
    return { label, run: () => { opened = ['Legacy', id]; } };
  });
  scores.set('composer.palette.legacyOpen composer.palette.legacyKw', c.legacyScore);
  const topLegacy = topGroups.some(([group, , n]) => group === 'go' && n > 0);
  legacyGroups = () => legacyItems.length || topLegacy ? [{ name: 'test', items: legacyItems }] : [];
  matchScore = (_, text) => scores.get(text) ?? -1;
  const commandLabel = id => 'label:' + id;
  const commandKeywords = id => 'kw:' + id;
  // These bindings are used by the cuts, which are declared inside evaluate.
  ${definitions.slice(2).join('\n')}
  const query = c.query ? 'needle' : '';
  switch (c.k) {
    case 'recent': return readRecent();
    case 'counts': return Object.entries(readCounts());
    case 'remember':
      rememberRecent(c.id);
      return JSON.parse(storage[RECENT_KEY]);
    case 'bump':
      rememberRecent(c.id);
      return Object.entries(JSON.parse(storage[COUNTS_KEY]));
    case 'sessions': return sessionEntries(query).map(entry => picked(entry)[1]);
    case 'sets': return setEntries(query).map(entry => picked(entry)[1]);
    case 'matching': return matchingCommands(commands.map(([id]) => id), query).map(entry => entry.command);
    case 'legacy': return legacyEntries(query).slice(1).map(entry => picked(entry)[1]);
    case 'top':
    case 'render': {
      input = { value: query };
      paletteState = state(c);
      ${render}
        return entries.map(renderRow);
      }
      return render();
    }
    case 'browse': {
      const entries = [];
      const byGroup = Object.fromEntries(topGroups.map(([group, browse]) => [group, browse]));
      const browseCommands = group => ({ length: byGroup[group] });
      const legacy = { length: topGroups.find(([group]) => group === 'go')?.[2] ?? 0 };
      ${browse}
      return entries.map(entry => [entry.label.split('.').at(-1), entry.count]);
    }
    case 'first':
    case 'notice': {
      paletteState = state(c);
      const entries = c.back.map(back => ({ back }));
      const items = entries.map(entry => ({ entry }));
      let active = -1;
      let empty = false;
      const list = { append: () => { empty = true; } };
      const select = index => { active = index; };
      ${first}
      return c.k === 'notice' ? empty : active;
    }
    case 'keys': {
      const items = { length: c.length };
      const active = c.active ?? -1;
      let index = -1;
      const select = value => { index = value; };
      const event = { key: c.down ? 'ArrowDown' : 'ArrowUp', preventDefault() {} };
      ${keys}
      return index;
    }
    default: throw new Error('unknown entry ' + c.k);
  }
}
`;

const lair = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(
  [prelude, ...definitions.slice(0, 2), fakeLair].join('\n'),
)));

const hidden = new Set([
  ...Array.from({ length: 9 }, (_, i) => 'workspace-' + (i + 1)),
  ...Array.from({ length: 9 }, (_, i) => 'pane-set-' + (i + 1)),
  'workspace-next', 'workspace-previous', 'next-tab', 'previous-tab', 'close-tab', 'close-window', 'find-next', 'find-previous',
]);
const match = value => value !== null && value !== undefined && value >= 0;
const parse = (text, fallback) => {
  if (text === undefined) return fallback;
  try { return JSON.parse(text); } catch { return null; }
};
const rawRecent = c => {
  const value = parse(c.recentJSON, c.raw ?? c.recent ?? []);
  return Array.isArray(value) ? value : [];
};
const rawCounts = c => {
  const value = parse(c.countJSON, c.rawCounts ?? Object.fromEntries(c.counts ?? []));
  return value && typeof value === 'object' && !Array.isArray(value) ? Object.entries(value) : [];
};
const recent = (raw, known) => raw.filter(id => typeof id === 'string' && known.includes(id)).slice(0, 50);
const counts = (raw, known) => raw.filter(([id, n]) => known.includes(id) && Number.isInteger(n) && n > 0);
const sessions = c => c.offline || c.creating ? [] : (c.sessions ?? [])
  .filter(([id, score]) => id !== c.current && match(score))
  .sort((a, b) => b[1] - a[1] || b[2] - a[2]).slice(0, 8).map(([id]) => id);
const sets = c => c.offline ? [] : (c.sets ?? [])
  .filter(([, current, , score]) => !current && match(score))
  .sort((a, b) => b[3] - a[3] || a[2] - b[2]).map(([id]) => id);
const matching = cmds => cmds.map(([id, , , label, kw]) => [id, Math.max(label ?? -1, kw ?? -1)])
  .filter(([, score]) => match(score)).sort((a, b) => b[1] - a[1]).map(([id]) => id);
const legacy = c => (c.legacy ?? []).filter(([, score]) => !c.query || match(score)).map(([id]) => id);
const browseCounts = groups => groups
  .map(([group, n, legacy]) => [group, n + (group === 'go' ? legacy : 0)]).filter(([, n]) => n > 0);
const rows = (section, ids) => ids.map(id => [section, id]);

function top(c, browse) {
  const visible = new Set(c.visible);
  const counts = new Map(c.counts);
  const ranks = new Map();
  for (const [i, id] of c.recent.entries()) {
    if (!ranks.has(id)) ranks.set(id, i);
  }
  const now = (c.attention ? ['stop-reply', 'next-attention'] : ['stop-reply']).filter(id => visible.has(id));
  const frequent = c.visible.filter(id => counts.get(id) >= 2 && !now.includes(id))
    .sort((a, b) => counts.get(b) - counts.get(a) || (ranks.get(a) ?? 50) - (ranks.get(b) ?? 50)).slice(0, 3);
  const history = c.recent.filter(id => visible.has(id) && !now.includes(id) && !frequent.includes(id))
    .slice(0, 5 - frequent.length);
  const start = frequent.length + history.length === 0
    ? ['new-chat', 'quick-open', 'attention', 'settings'].filter(id => visible.has(id)) : [];
  return [...rows('Now', now), ...rows('Frequent', frequent), ...rows('Recent', history),
    ...rows('Start', start), ...rows('Browse', browseCounts(browse).map(([id]) => id))];
}

function topGroups(c) {
  return c.groups.map(([group, n, legacy]) => [group, n, group === 'go' && !c.offline && legacy > 0 ? 1 : 0]);
}

function renderGroups(c) {
  return c.groups.map(([group, n, legacy]) => [group,
    n + c.cmds.filter(([id, candidate, visible]) => visible && candidate === group && !hidden.has(id)).length,
    group === 'go' && !c.offline && (legacy > 0 || c.legacy.length > 0) ? 1 : 0]);
}

function launcher(c) {
  return !c.offline && (c.legacy.length || c.groups.some(([group, , n]) => group === 'go' && n > 0))
    && (!c.query || match(c.legacyScore)) ? ['legacy'] : [];
}

function renderSpec(c) {
  const back = [['Back', '']];
  if (c.state === 'Legacy') return [...back, ...rows('Legacy', legacy(c))];
  if (c.state === 'Top' && !c.query) {
    return top({ ...c, visible: c.cmds.filter(([, , shown]) => shown).map(([id]) => id) }, renderGroups(c));
  }
  const ids = matching(c.cmds.filter(([id, group, shown]) => shown &&
    (c.state === 'Top' || (group === c.group && (c.query || !hidden.has(id))))));
  if (c.state === 'InGroup') {
    return [...back, ...rows('Command', ids), ...rows('Legacy', c.group === 'go' ? launcher(c) : [])];
  }
  return [...rows('Command', ids), ...rows('Set', sets(c)), ...rows('Legacy', launcher(c)), ...rows('Session', sessions(c))];
}

function spec(c) {
  switch (c.k) {
    case 'recent': return recent(rawRecent(c), c.known);
    case 'counts': return counts(rawCounts(c), c.known);
    case 'remember': return [c.id, ...c.recent.filter(id => id !== c.id)].slice(0, 50);
    case 'bump': {
      const result = new Map(c.counts);
      result.set(c.id, (result.get(c.id) ?? 0) + 1);
      return [...result];
    }
    case 'sessions': return sessions(c);
    case 'sets': return sets(c);
    case 'matching': return matching(c.cmds);
    case 'legacy': return legacy(c);
    case 'top': return top(c, topGroups(c));
    case 'browse': return browseCounts(c.groups);
    case 'render': return renderSpec(c);
    case 'notice': return c.back.every(Boolean);
    case 'first': {
      const first = c.back.indexOf(false);
      if (c.query) return first;
      return c.state !== 'Top' && first >= 0 ? first : c.back.length ? 0 : -1;
    }
    case 'keys':
      if (!c.length) return -1;
      return c.down ? Math.min((c.active ?? -1) + 1, c.length - 1) : Math.max((c.active ?? -1) - 1, 0);
    default: throw new Error('unknown spec ' + c.k);
  }
}

const txt = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const opt = n => n ?? '-';
const bit = b => Number(Boolean(b));
const vec = (values, row) => [values.length, ...values.flatMap(row)];
const texts = values => vec(values, txt);
const countRows = values => vec(values, ([id, n]) => [txt(id), n]);
const topRows = values => vec(values, ([section, id]) => [section, txt(id)]);
const groupRows = values => vec(values, row => row);
const cmdRows = values => vec(values, ([id, group, shown, label, kw]) => [txt(id), group, bit(shown), opt(label), opt(kw)]);

function answer(k, value) {
  if (k === 'notice') return String(bit(value));
  if (k === 'first' || k === 'keys') return value < 0 ? '-' : String(value);
  if (k === 'top' || k === 'render') return topRows(value).join(' ');
  if (k === 'counts' || k === 'bump') return countRows(value).join(' ');
  if (k === 'browse') return groupRows(value).join(' ');
  return texts(value).join(' ');
}

function packet(c) {
  switch (c.k) {
    case 'recent': return [...vec(rawRecent(c), s => [bit(typeof s === 'string'), txt(typeof s === 'string' ? s : '')]), ...texts(c.known)];
    case 'counts': return [...vec(rawCounts(c), ([id, n]) => [txt(id), bit(Number.isInteger(n)), Number.isInteger(n) ? n : 0]), ...texts(c.known)];
    case 'remember': return [...texts(c.recent), txt(c.id)];
    case 'bump': return [...countRows(c.counts), txt(c.id)];
    case 'sessions': return [c.current == null ? '-' : txt(c.current), ...vec(c.offline || c.creating ? [] : c.sessions,
      ([id, score, ms]) => [txt(id), opt(score), ms])];
    case 'sets': return vec(c.offline ? [] : c.sets, ([id, current, n, score]) => [txt(id), bit(current), n, opt(score)]);
    case 'matching': return cmdRows(c.cmds);
    case 'legacy': return [bit(c.query), ...vec(c.legacy, ([id, score]) => [txt(id), opt(score)])];
    case 'top': return [bit(c.attention), ...texts(c.visible), ...texts(c.recent), ...countRows(c.counts), ...groupRows(topGroups(c))];
    case 'browse': return groupRows(c.groups);
    case 'render': return [c.state, c.group, bit(c.query), ...topRows(c.state === 'Top' && !c.query ? renderSpec(c) : []),
      ...cmdRows(c.cmds), ...texts(sets(c)), ...texts(c.state === 'Legacy' ? legacy(c) : launcher(c)), ...texts(sessions(c))];
    case 'first':
    case 'notice': return [c.state, bit(c.query), ...vec(c.back, bit)];
    case 'keys': return [opt(c.active), c.length, bit(c.down)];
    default: throw new Error('unknown packet ' + c.k);
  }
}

for (const c of JSON.parse(readFileSync(casesFile, 'utf8'))) {
  process.stdout.write([
    answer(c.k, spec(c)), answer(c.k, lair.evaluate(c)), [c.k, ...packet(c)].join(' '),
  ].join('\t') + '\n');
}
