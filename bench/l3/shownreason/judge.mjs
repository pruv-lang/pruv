// Execute the exact selected lines from Lair 8bd72631 with host dependencies injected.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' },
  random: { type: 'string', default: '100' },
  seed: { type: 'string', default: '1' },
}});
assert(values['lair-copy'], '--lair-copy is required');
const file = 'src/desktop/browser/shown-text.ts';
const lines = readFileSync(join(values['lair-copy'], file), 'utf8').split(/\r?\n/);
const spans = [
  [22, [
    "export const PANEL_WAIT_MS = 800;",
  ]],
  [24, [
    "export const REMOTE_PANEL_WAIT_MS = 2500;",
  ]],
  [47, [
    "export const REMOTE_FIRST_WAIT_MS = 6000;",
  ]],
  [49, [
    "const REMOTE_LIST_FRESH_MS = 7000;",
  ]],
  [58, [
    "export function openWaitMs<T extends OpenWaitTab>(state: OpenWaitState<T>): number {",
    "  const { tab, allTabs, remoteShown, remote } = state;",
    "  if (remote && Date.now() - remoteListAt <= REMOTE_LIST_FRESH_MS) return REMOTE_FIRST_WAIT_MS;",
    "  const others = [...allTabs];",
    "  if (others.some(other => other.info.projectKey === tab.info.projectKey && !other.closed && (remoteShown(other) || Boolean(other.remoteLease)))) return REMOTE_PANEL_WAIT_MS;",
    "  return others.some(other => other.shown) ? PANEL_WAIT_MS : 0;",
    "}",
  ]],
  [78, [
    "export function createShownText<T extends ShownTextTab>(deps: ShownTextDeps<T>) {",
    "  const { surface, isVisible, allTabs, hostMinimized, remoteShown } = deps;",
  ]],
  [81, [
    "  const remoteSeen = (tab: T): boolean => !tab.closed && remoteShown(tab) && !isVisible(tab);",
  ]],
  [83, [
    "  const shownText = (tab: T, language: BrowserCall['language']): string =>",
    "    remoteSeen(tab) ? engineText(RT.remoteShown, language)",
    "      : engineText(surface() === 'window' ? (isVisible(tab) ? RT.windowShown : RT.windowHidden) : (isVisible(tab) ? RT.panelShown : RT.panelHidden), language);",
  ]],
  [87, [
    "  function hiddenWhy(tab: T): 'closed' | 'other' | 'minimized' | null {",
    "    if (tab.closed || isVisible(tab) || remoteSeen(tab)) return null;",
    "    if (surface() === 'window') {",
    "      try {",
    "        return tab.shown && hostMinimized() ? 'minimized' : null;",
    "      } catch {",
    "        return null;",
    "      }",
    "    }",
    "    return [...allTabs()].some(other => other !== tab && other.shown && !other.closed) ? 'other' : tab.shown ? null : 'closed';",
    "  }",
    "  const shownShortText = (tab: T, language: BrowserCall['language']): string => {",
    "    const why = hiddenWhy(tab);",
    "    if (why) return engineText(why === 'closed' ? RT.panelHiddenClosed : why === 'other' ? RT.panelHiddenOther : RT.windowHiddenMinimized, language);",
    "    if (remoteSeen(tab)) return engineText(RT.remoteShownShort, language);",
    "    return engineText(surface() === 'window' ? (isVisible(tab) ? RT.windowShownShort : RT.windowHiddenShort) : (isVisible(tab) ? RT.panelShownShort : RT.panelHiddenShort), language);",
    "  };",
  ]],
  [105, [
    "  const tabListLine = (tab: T, info: Pick<PreviewTab, 'id' | 'url' | 'title' | 'permission' | 'blocked'>, call: BrowserCall): string => {",
    "    const title = info.title || engineText(RT.untitled, call.language);",
    "    const { permission, blocked } = info;",
    "    const line = `${info.id} · ${info.url || engineText(RT.blankTab, call.language)} · ${title} · ${engineText(tab.info.ownerSessionId === call.sessionId ? RT.agentTab : RT.sharedUserTab, call.language)} · ${shownShortText(tab, call.language)}`;",
    "    const pending = permission ? ` · ${engineText(RT.tabPermission, call.language)}: ${permission.id} · ${permission.origin} · ${permission.kinds.join(', ')}` : '';",
    "    const move = blocked ? ` · ${engineText(RT.tabBlockedMove, call.language)}: ${blocked.id} · ${blocked.origin}` : '';",
    "    return line + pending + move;",
    "  };",
    "  return { shownText, shownShortText, tabListLine };",
    "}",
  ]],
];
const selected = spans.flatMap(([start, expected]) => expected.map((line, index) => {
  assert.equal(lines[start + index - 1], line, `8bd72631:${file}:${start + index}`);
  return lines[start + index - 1];
})).join('\n');
const loadSource = new Function('Date', 'remoteListAt', 'engineText', 'RT', 'captureHiddenWhy',
  stripTypeScriptTypes(selected).replace(/^export /gm, '').replace('return { shownText, shownShortText, tabListLine };',
    'captureHiddenWhy(hiddenWhy); return { shownText, shownShortText, tabListLine };') +
  '\nreturn { openWaitMs, createShownText };');

const keys = [
  'remoteShown', 'windowShown', 'windowHidden', 'panelShown', 'panelHidden',
  'panelHiddenClosed', 'panelHiddenOther', 'windowHiddenMinimized', 'remoteShownShort',
  'windowShownShort', 'windowHiddenShort', 'panelShownShort', 'panelHiddenShort',
];
const labels = Object.fromEntries(keys.map(key => [key, key]));
Object.assign(labels, {
  untitled: '(untitled Ω)', blankTab: '(blank)', agentTab: 'agent 😀', sharedUserTab: 'shared',
  tabPermission: 'permission', tabBlockedMove: 'blocked',
});
let elapsed;
let hiddenWhy;
const oracle = loadSource({ now: () => Number(elapsed) }, 0, text => text, labels, fn => { hiddenWhy = fn; });
const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex');
const bits = values => values.map(Number).join('');
const push = (label, op, fields, expected) =>
  cases.push({ label, input: [op, ...fields].join('\t'), expected: String(expected) });

function openCase(label, remote, time, rows) {
  elapsed = time;
  const allTabs = rows.map(([same, closed, seen, lease, shown]) => ({
    info: { projectKey: same ? 'a' : 'b' }, closed, seen, remoteLease: lease ? {} : null, shown,
  }));
  const tab = { info: { projectKey: 'a' } };
  push(label, 'open', [Number(remote), time, ...[0, 1, 2, 3, 4].map(i => bits(rows.map(row => row[i])))],
    oracle.openWaitMs({ tab, allTabs, remoteShown: other => other.seen, remote }));
}

function visibilityCase(label, flags, rows, selfAt, owner, session, lineInfo) {
  const [closed, shown, visible, seen, window, throws, minimized] = flags;
  const tab = { closed, shown, info: { ownerSessionId: owner } };
  const tabs = rows.map(([shown, closed], i) => i === selfAt ? tab : { shown, closed });
  const deps = {
    surface: () => window ? 'window' : 'panel',
    isVisible: () => visible,
    remoteShown: () => seen,
    allTabs: () => tabs,
    hostMinimized: () => { if (throws) throw new Error('missing window'); return minimized; },
  };
  // Expose the exact hiddenWhy implementation separately from shownShortText.
  const { shownText, shownShortText, tabListLine } = oracle.createShownText(deps);
  push(label, 'shown', [closed, seen, visible, window].map(Number), keys.indexOf(shownText(tab, 'en')));
  push(label, 'why', [selfAt, ...flags.map(Number), bits(tabs.map(t => t.shown)),
    bits(tabs.map(t => t.closed))],
    [null, 'closed', 'other', 'minimized'].indexOf(hiddenWhy(tab)) + ':' +
    keys.indexOf(shownShortText(tab, 'en')));

  const { id, url, title, permission, blocked } = lineInfo;
  const fields = [id, url, title, labels.untitled, labels.blankTab,
    Number(owner !== undefined), owner ?? '', session, labels.agentTab, labels.sharedUserTab,
    shownShortText(tab, 'en'), Number(!!permission), labels.tabPermission, permission?.id ?? '',
    permission?.origin ?? '', permission?.kinds.join(', ') ?? '', Number(!!blocked),
    labels.tabBlockedMove, blocked?.id ?? 0n, blocked?.origin ?? ''];
  push(label, 'line', fields.map(v => typeof v === 'string' ? hex(v) : String(v)),
    hex(tabListLine(tab, lineInfo, { sessionId: session, language: 'en' })));
}

const flagRow = (mask, width) => Array.from({ length: width }, (_, i) => !!(mask & (1 << i)));
const near = [6999, 7000, 7001];
const eligible = [true, false, true, false, false];
const shownOnly = [false, true, true, true, true];
for (const remote of [false, true]) {
  for (const time of [...near, -9223372036854775808n, 9223372036854775807n]) {
    for (const [index, rows] of [[], [eligible], [shownOnly], [shownOnly, eligible],
      [[true, false, false, true, false]]].entries()) {
      openCase(`wait-${remote}-${time}-${index}`, remote, time, rows);
    }
  }
}

const samples = ['', 'https://example.test/é', '雪 😀', 'line\nwith\ttab\0'];
function lineSample(mask) {
  return {
    id: 'tab-1', url: samples[mask & 3], title: samples[(mask >> 2) & 3],
    permission: mask & 16 ? { id: 'p-7', origin: samples[2], kinds: ['camera', 'microphone'] } : undefined,
    blocked: mask & 32 ? { id: [0n, -1n, -9223372036854775808n, 9223372036854775807n][mask & 3],
      origin: samples[1] } : undefined,
  };
}
const ownerSamples = [undefined, '', 'agent', 'other'];
const sessionSamples = ['', 'agent'];
for (let mask = 0; mask < 128; mask++) {
  const flags = flagRow(mask, 7);
  const scenarios = [[[], 0], [[[true, false]], 0], [[[true, false]], 1],
    [[[true, true], [true, false]], 0], [[[true, true], [false, false]], 1],
    [[[true, false]], 2147483648]];
  for (const [index, [rows, selfAt]] of scenarios.entries()) {
    visibilityCase(`flags-${mask}-${index}`, flags, rows, selfAt,
      ownerSamples[mask & 3], sessionSamples[(mask >> 2) & 1], lineSample(mask));
  }
}

const randomCount = Number(values.random);
const seed = Number(values.seed);
assert(Number.isSafeInteger(randomCount) && randomCount >= 0 && Number.isSafeInteger(seed));
let state = seed >>> 0;
function rand() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state >>> 16;
}
for (let i = 0; i < randomCount; i++) {
  const rows = Array.from({ length: rand() % 64 }, () => flagRow(rand(), 5));
  openCase(`random-wait-${i}`, !!(rand() & 1), 6960 + rand() % 81, rows);
  visibilityCase(`random-visibility-${i}`, flagRow(rand(), 7), rows.map(row => row.slice(0, 2)),
    rand() % (rows.length + 2), ownerSamples[rand() % 4], sessionSamples[rand() % 2],
    lineSample(rand()));
}
process.stdout.write(JSON.stringify(cases) + '\n');
