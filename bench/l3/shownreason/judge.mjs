// Execute source cuts from the verified Lair fc7754176 Git blobs.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' },
  random: { type: 'string', default: '20000' },
  seed: { type: 'string', default: '1' },
}});
assert(values['lair-copy'], '--lair-copy is required');

function cut(file, sha256, ranges) {
  const blob = readFileSync(join(values['lair-copy'], file));
  assert.equal(createHash('sha256').update(blob).digest('hex'), sha256, `fc7754176:${file}`);
  const lines = blob.toString('utf8').split(/\r?\n/);
  return ranges.map(([start, end = start]) => lines.slice(start - 1, end).join('\n')).join('\n');
}

const shownSource = cut('src/desktop/browser/shown-text.ts',
  '7b49dd1da3c00fc3b51d818d0e01eb27b86cc91b2a5bbbe3abcabd3f1f8e0ffa',
  [[25], [27], [50], [52], [61, 67], [81, 126]]);
const redactSource = cut('src/desktop/browser/net-redact.ts',
  '67601189e917c77149eb26e67f0a15d48d3fe1da9d7dc600aef19041b588595d',
  [[5, 6], [23, 43], [58]]);
const captureSite = 'return { shownText, shownShortText, tabListLine, noteSeen };';
assert.equal(shownSource.split(captureSite).length, 2);
const selected = redactSource + '\n' + shownSource.replace(captureSite, 'captureHiddenWhy(hiddenWhy); ' + captureSite);
const loadSource = new Function('Date', 'remoteListAt', 'engineText', 'RT', 'captureHiddenWhy',
  'redactProviderKeys', 'redact',
  stripTypeScriptTypes(selected).replace(/^export /gm, '') + '\nreturn { openWaitMs, createShownText };');

const keys = [
  'remoteShown', 'windowShown', 'windowHidden', 'panelShown', 'panelHidden',
  'panelHiddenClosed', 'panelHiddenOther', 'windowHiddenMinimized', 'remoteShownShort',
  'windowShownShort', 'windowHiddenShort', 'panelShownShort', 'panelHiddenShort',
];
const labels = Object.fromEntries(keys.map(key => [key, key]));
Object.assign(labels, {
  untitled: '(untitled Ω)', blankTab: '(blank)', agentTab: 'agent 😀 MASK_TRIGGER', sharedUserTab: 'shared',
  tabPermission: 'permission MASK_TRIGGER', tabBlockedMove: 'blocked MASK_TRIGGER',
});
let elapsed;
let hiddenWhy;
let trace;
const engineText = text => text;
const redactProviderKeys = text => {
  trace?.push(['provider', text]);
  return text.replaceAll('PROVIDER_KEY', '[provider]');
};
const redact = text => {
  trace?.push(['diagnostics', text]);
  return { text: text.replaceAll('DIAG_TEXT', '[diagnostics]') };
};
const maskText = text => {
  trace?.push(['mask', text]);
  if (text === 'MASK_EMPTY') return '';
  if (text === 'MASK_QUERY') return 'https://url.example/雪?x=keep&t%6fken=synthetic#stay';
  return text.replaceAll('MASK_TRIGGER', 'MASKED');
};
const oracle = loadSource({ now: () => Number(elapsed) }, 0, engineText, labels,
  fn => { hiddenWhy = fn; }, redactProviderKeys, redact);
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
    replaced: () => false,
    hostMinimized: () => { if (throws) throw new Error('missing window'); return minimized; },
  };
  // Expose the exact hiddenWhy implementation separately from shownShortText.
  const { shownText, shownShortText, tabListLine } = oracle.createShownText(deps);
  push(label, 'notice', [`0,${bits([closed, seen, visible, window, false])}`], hex(shownText(tab, 'en')));
  push(label, 'why', [selfAt, ...flags.map(Number), bits(tabs.map(t => t.shown)),
    bits(tabs.map(t => t.closed))],
    [null, 'closed', 'other', 'minimized'].indexOf(hiddenWhy(tab)) + ':' +
    keys.indexOf(shownShortText(tab, 'en')));

  lineCase(label, tab, owner, session, lineInfo, shownShortText, tabListLine);
}

function lineCase(label, tab, owner, session, raw, shownShortText, tabListLine, script, mask) {
  const { id, permission, blocked } = raw;
  // The port receives each explicit host dependency result. Fixtures with
  // nontrivial redaction give those results independently of the oracle.
  const fields = [Number(!!mask), id, script?.url ?? raw.url, script?.title ?? raw.title,
    labels.untitled, labels.blankTab, Number(owner !== undefined), owner ?? '', session,
    labels.agentTab, labels.sharedUserTab, shownShortText(tab, 'en'), Number(!!permission),
    labels.tabPermission, permission?.id ?? '', script?.permission ?? permission?.origin ?? '',
    permission?.kinds.join(', ') ?? '', Number(!!blocked), labels.tabBlockedMove,
    blocked?.id ?? 0n, script?.blocked ?? blocked?.origin ?? ''];

  trace = script ? [] : undefined;
  const expected = tabListLine(tab, raw, { sessionId: session, language: 'en' }, mask);
  if (script) assert.deepEqual(trace, script.trace, `${label}: dependency order and arguments`);
  trace = undefined;
  push(label, 'line', fields.map(v => typeof v === 'string' ? hex(v) : String(v)), hex(expected));
}

function noticeCase(label, events) {
  const tabs = new Map();
  let flags = [];
  const { shownText, noteSeen } = oracle.createShownText({
    surface: () => flags[3] ? 'window' : 'panel',
    isVisible: () => flags[2],
    remoteShown: () => flags[1],
    replaced: () => flags[4],
  });
  const expected = [];
  const inputs = [];
  for (const [id, state] of events) {
    if (!tabs.has(id)) tabs.set(id, { closed: false, shown: false, info: {} });
    const tab = tabs.get(id);
    if (state === 'seen') {
      noteSeen(tab);
      inputs.push(`${id},seen`);
    } else {
      flags = state;
      tab.closed = flags[0];
      expected.push(hex(shownText(tab, 'en')));
      inputs.push(`${id},${bits(flags)}`);
    }
  }
  push(label, 'notice', inputs, expected.join(','));
}

const hidden = [false, false, false, false, false];
const visible = [false, false, true, false, false];
const remote = [false, true, false, false, false];
const replaced = [false, false, false, false, true];
noticeCase('hidden-twice', [[0, hidden], [0, hidden]]);
noticeCase('replaced-twice-then-normal-twice', [[0, replaced], [0, replaced], [0, hidden], [0, hidden]]);
noticeCase('visible-clears', [[0, hidden], [0, visible], [0, hidden], [0, hidden]]);
noticeCase('remote-clears', [[0, hidden], [0, remote], [0, hidden], [0, hidden]]);
noticeCase('note-seen-clears', [[0, hidden], [0, 'seen'], [0, hidden], [0, hidden]]);
noticeCase('interleaved-tab-identities', [[0, hidden], [1, hidden], [0, hidden], [1, hidden],
  [0, 'seen'], [1, hidden], [0, hidden]]);

const redactionTab = { closed: false, shown: false, info: { ownerSessionId: 'agent' } };
const redactionAPI = oracle.createShownText({
  surface: () => 'panel', isVisible: () => false, remoteShown: () => false,
  allTabs: () => [redactionTab], replaced: () => false,
});
const redactionCase = (label, raw, script, mask) => lineCase(label, redactionTab, 'agent', 'agent',
  raw, redactionAPI.shownShortText, redactionAPI.tabListLine, script, mask);

redactionCase('default-mask-distinct-origins', {
  id: 'tab-MASK_TRIGGER', url: 'https://url.example/雪?ordinary=yes#留',
  title: '題 PROVIDER_KEY DIAG_TEXT?token=title-secret',
  permission: { id: 'perm-MASK_TRIGGER', origin: 'https://perm.example?token=p#perm', kinds: ['camera', 'MASK_TRIGGER'] },
  blocked: { id: -31n, origin: 'https://blocked.example?code=b#blocked' },
}, {
  url: 'https://url.example/雪?ordinary=yes#留',
  title: '題 [provider] [diagnostics]?token=***',
  permission: 'https://perm.example?token=***#perm',
  blocked: 'https://blocked.example?code=***#blocked',
  trace: [
    ['provider', '題 PROVIDER_KEY DIAG_TEXT?token=***'], ['diagnostics', '題 [provider] DIAG_TEXT?token=***'],
    ['provider', 'https://url.example/雪?ordinary=yes#留'],
    ['provider', 'https://perm.example?token=***#perm'],
    ['provider', 'https://blocked.example?code=***#blocked'],
  ],
});

redactionCase('mask-before-redactor-trusted-fields', {
  id: 'tab-MASK_TRIGGER', url: 'MASK_QUERY', title: 'MASK_EMPTY',
  permission: { id: 'perm-MASK_TRIGGER', origin: 'https://perm.example/MASK_TRIGGER?sig=p', kinds: ['MASK_TRIGGER', 'microphone'] },
  blocked: { id: -9223372036854775808n, origin: 'https://blocked.example?session=b#雪' },
}, {
  url: 'https://url.example/雪?x=keep&t%6fken=***#stay', title: '',
  permission: 'https://perm.example/MASKED?sig=***', blocked: 'https://blocked.example?session=***#雪',
  trace: [
    ['mask', 'MASK_EMPTY'], ['provider', ''], ['diagnostics', ''],
    ['mask', 'MASK_QUERY'], ['provider', 'https://url.example/雪?x=keep&t%6fken=***#stay'],
    ['mask', 'https://perm.example/MASK_TRIGGER?sig=p'], ['provider', 'https://perm.example/MASKED?sig=***'],
    ['mask', 'https://blocked.example?session=b#雪'], ['provider', 'https://blocked.example?session=***#雪'],
  ],
}, maskText);

redactionCase('masked-empty-url', { id: 'empty-url', url: 'MASK_EMPTY', title: '題' }, {
  url: '', title: '題',
  trace: [['mask', '題'], ['provider', '題'], ['diagnostics', '題'], ['mask', 'MASK_EMPTY'], ['provider', '']],
}, maskText);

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
  noticeCase(`random-notice-${i}`, Array.from({ length: 12 }, () => {
    const tab = rand() % 3;
    const state = rand() % 8 === 0 ? 'seen' : flagRow(rand(), 5);
    return [tab, state];
  }));
}
process.stdout.write(JSON.stringify(cases) + '\n');
