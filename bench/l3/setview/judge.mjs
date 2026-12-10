import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

// Judged Lair ranges at dc75b4738: [first line, last line, sha256 prefix of the lines joined by '\n'].
const RANGES = {
  'src/renderer/settings-view.ts': [
    [93, 93, '9cb26d8c'], [95, 95, 'fae4a9b2'], [100, 105, 'a306e506'], [125, 129, 'bde3f373'],
    [131, 151, '799e8e1e'], [153, 166, 'a10deae7'], [378, 378, 'bdebc7a4'], [379, 379, '6b265994'],
    [382, 382, '893ac67f'], [788, 793, 'f813c6c1'], [997, 1013, '691a74f4'], [1035, 1044, '5418ca34'],
    [1052, 1052, '6388b7d9'],
  ],
  'src/shared/settings-catalog.ts': [
    [17, 55, 'f5cfd45f'], [82, 87, '60d4583e'], [91, 92, 'd415e75b'], [94, 134, '9f24b533'],
  ],
};

const [copy, seed = '1', randomCount = '600'] = process.argv.slice(2);
const source = {};
for (const [file, ranges] of Object.entries(RANGES)) {
  source[file] = readFileSync(join(copy, file), 'utf8').split('\n');
  for (const [a, b, digest] of ranges) {
    const text = source[file].slice(a - 1, b).join('\n');
    assert.equal(createHash('sha256').update(text).digest('hex').slice(0, 8), digest, file + ':' + a + '-' + b);
  }
}
const slice = (file, a, b = a) => source[file].slice(a - 1, b).join('\n');
const view = (a, b) => slice('src/renderer/settings-view.ts', a, b);
const catalog = (a, b) => slice('src/shared/settings-catalog.ts', a, b);
const body = [
  view(93), view(95), view(100,105), view(125,129), view(131,151), view(153,166),
  view(378), view(379), view(382), view(788,793), view(997,1013), view(1035,1044),
  catalog(17,55), catalog(82,87), catalog(91,92), catalog(94,134),
  'function matched(searchable, words, indexTitle, indexWords, accountFirst) { let results;',
  view(1052), 'return results; }',
  '({HOST_PAGES,PAGE_ALIAS,TOC_GATED_PAGES,DICTATION_ROWS,PARTICIPANT_PAGES,GIT_ROWS,RECOVERY_TITLES,',
  'normalizePage,pageTarget,settingsHasPage,indexTitle,indexWords,searchable,accountFirst,matched,',
  'SETTING_IDS,SETTINGS,isSettingId, valueKinds: [ANSWER_LANGUAGE_VALUES, ANSWER_DETAILS, EMPTY_PANE_OPENS,',
  'APPROVAL_VALUES, AUTO_COMPACT_VALUES, ON_LIMIT_VALUES, PRESET_VALUES]})',
].join('\n').replace(/^export /gm, '');
const flagNames = [
  'remote', 'shareEnabled', 'orgAllowed', 'web', 'dictation', 'outputFolder',
  'saveLocations', 'notifyHostHidden', 'gitEnabled', 'libraryEnabled', 'hasMigrate', 'participant',
];
const feature = Object.fromEntries(['dictation','outputFolder','saveLocations'].map(k => [k,k]));
const context = {
  ANSWER_DETAILS: [], EMPTY_PANE_OPENS: [],
  GUEST_FEATURE_OUTPUT_FOLDER: 'outputFolder', GUEST_FEATURE_SAVE_LOCATIONS: 'saveLocations',
  remoteWindow: () => context.remote,
  isWebClient: () => context.web,
  shareAvailable: () => context.shareEnabled,
  orgSettingsAllowed: () => context.orgAllowed,
  gitAvailable: () => context.gitEnabled,
  hostLibraryAvailable: () => context.libraryEnabled,
  participantMode: () => context.participant,
  rowHidden: row => context.hidden.has(row),
  hostSupports: name => context[feature[name]],
  window: { lair: { appInfo: { get version() { return context.web ? 'web' : 'desktop'; } } } },
  document: { getElementById: () => ({hidden: context.notifyHostHidden}) },
  tocFor: () => [{pages: context.toc.map(page => ({page}))}],
  quickText: String, keyboardText: String, gitText: String, modelsText: String,
  policyText: String, appActionsText: String, recoveryText: key => key, t: String,
  settingsText: key => key === 'settings.search.accountWords' ? context.known : key,
};
const lair = runInNewContext(stripTypeScriptTypes(body), context);
const cases = [];
const hex = s => Buffer.from(s).toString('hex') || '-';
const vec = a => a.join(',') || '-';
const strings = a => [a.length, ...a.map(hex)];
const add = (args, expected, extra = {}) => cases.push({input: args.join(' '), expected: String(expected), ...extra});
const mode = item => ['', 'local', 'remote'][item.mode] || undefined;
// Each Lair text lookup returns its dictionary key here, so a key names the branch
// taken; it maps to the enum variant name the ports print.
const gitNames = ['Communication', 'Credentials', 'Author', 'Services', 'Ai'];
const recoveryNames = ['Resume', 'Limit', 'Overload', 'Order'];
const colorWords = ['spLabel','spDesc','header','background','accent','gradient'].map(k => 'shell.rowConvColor.'+k).join(' ');
const shared = [
  ['', 'Empty'], ['models.search.newChatTitle', 'Model(NewChat)'], ['models.search.newChatWords', 'Model(NewChat)'],
  ['models.search.delegationTitle', 'Model(Delegation)'], ['models.search.delegationWords', 'Model(Delegation)'],
  ...Object.values(lair.GIT_ROWS).flatMap((k,i) => ['title','words'].map(part => ['gitSettings.search.'+k+'.'+part, 'Git(' + gitNames[i] + ')'])),
];
const keyNames = new Map([
  ...shared,
  ['quickSetup.title', 'QuickSetup'], ['quickSetup.search', 'QuickSetup'],
  ['keyboard.search.title', 'Keyboard'], ['keyboard.search.words', 'Keyboard'],
  ['shell.rowNotifyOs.spLabelWeb', 'WebNotify'], ['shell.rowConvColor.spLabel', 'ConversationColor'],
  [colorWords, 'ConversationColor'],
  ['policy.heading', 'RolePolicy'], ['policy.search', 'RolePolicy'],
  ['appActions.search.title', 'AppActions'], ['appActions.search.words', 'AppActions'],
  ...Object.values(lair.RECOVERY_TITLES).map((k,i) => [k, 'Recovery(' + recoveryNames[i] + ')']),
  ['literal title', 'Literal'], [' shell.rowNotifyOs.spLabelWeb', 'WebNotify(false)'],
]);
function encodeKey(text) {
  if (keyNames.has(text)) return keyNames.get(text);
  if (typeof text === 'string' && text.startsWith('settings.search.')) {
    return text.endsWith(' shell.rowNotifyOs.spLabelWeb') ? 'WebNotify(true)' : 'SearchKey';
  }
  assert.ok(typeof text === 'function' || String(text).startsWith('gitSettings.search.'), String(text));
  return 'inherited';
}
function keys(row, web, hasTitle, k) {
  context.web = web;
  const item = {row, title: hasTitle ? 'literal title' : '', k};
  for (const [part, entry] of [['title',lair.indexTitle], ['words',lair.indexWords]]) {
    const expected = encodeKey(entry(item));
    const extra = expected === 'inherited' ? {
      known: 'plain-object inherited key',
      normalized: String(encodeKey(entry({...item,
        row: Object.hasOwn(lair.GIT_ROWS,row) || !(row in lair.GIT_ROWS) ? row : '',
        k: part === 'title' && !Object.hasOwn(lair.RECOVERY_TITLES,k) && k in lair.RECOVERY_TITLES ? 'ordinary' : k,
      }))),
    } : {};
    add([part,hex(row),+web,+hasTitle,hex(k)],expected,extra);
  }
}
function pageCase(page, toc) {
  context.toc = toc;
  context.remote = false;
  const normalized = lair.normalizePage(page);
  // None means the input page stands.
  const aliasName = {general: 'General', 'mcp-skills': 'McpSkills', 'data-about': 'DataAbout', remote: 'Remote'};
  const verdict = normalized === page ? 'None' : 'Some(' + aliasName[normalized] + ')';
  assert.ok(typeof normalized !== 'string' || normalized === page || aliasName[normalized], 'alias target ' + normalized);
  add(['normalize',hex(page),...strings(toc)],typeof normalized === 'string' ? verdict : 'inherited',
    typeof normalized === 'string' ? {} : {known: 'plain-object inherited alias', normalized: 'None'});
  const present = lair.settingsHasPage(page);
  const ownWanted = Object.hasOwn(lair.PAGE_ALIAS,page) ? lair.PAGE_ALIAS[page] : page;
  add(['has_page',hex(page),...strings(toc)],+present,
    present === toc.includes(ownWanted) ? {} : {known: 'plain-object inherited alias', normalized: String(+toc.includes(ownWanted))});
  add(['target',hex(page)], +(lair.pageTarget(page) === 'host'));
}
function filter(items, flags) {
  Object.assign(context,Object.fromEntries(flagNames.map((k,i) => [k,flags[i]])));
  context.toc = context.hasMigrate ? ['migrate'] : [];
  // DOM hidden state is keyed by row, so each case supplies consistent flags for equal rows.
  context.hidden = new Set(items.filter(item => item.hidden).map(item => item.row));
  context.INDEX = items.map((item, i) => ({...item, mode: mode(item), i}));
  add(['filter',...flags.map(Number),...strings(items.map(i => i.page)),...strings(items.map(i => i.row)),
    vec(items.map(i => i.mode)),vec(items.map(i => +context.hidden.has(i.row)))],
    vec(lair.searchable().map(i => i.i)));
}
const split = s => s.toLowerCase().split(/\s+/).filter(Boolean);
function account(items, words, known) {
  context.known = known;
  const found = items.map((item,i) => ({...item,i}));
  add(['account',...strings(items.map(i => i.row)),...strings(items.map(i => i.detail)),...strings(words),...strings(split(known))],
    vec(lair.accountFirst(found,words).map(i => i.i)));
}
function match(words, hay) {
  context.known = '';
  const expected = lair.matched(() => [1], words, () => hay, () => '', a => a).length;
  // Give the exact expression the same separating space the host supplies.
  const packed = hay.toLowerCase() + ' ';
  const altered = words.some(w => Buffer.from(w).toString() !== w);
  add(['match',...strings(words),hex(packed)],expected,
    altered ? {known: 'UTF-16 lone surrogate versus UTF-8', normalized: String(+words.every(w => packed.includes(Buffer.from(w).toString())))} : {});
}
const valueNames = ['AnswerLanguage','AnswerDetails','EmptyPaneOpens','Approval','AutoCompact','OnLimit','Presets'];
const names = {
  scope: {global: 'Global', project: 'Project', session: 'Session'},
  apply: {request: 'Request', open: 'Open'},
  type: {enum: 'Choice', bool: 'Toggle', none: 'NoValue'},
  page: {general: 'General', 'mcp-skills': 'McpSkills', remote: 'Remote', conversation: 'Conversation',
    delegation: 'Delegation', notify: 'Notify', engines: 'Engines', workspace: 'Workspace', terminal: 'Terminal', speech: 'Speech'},
  dynamic: {'new-chat-model': 'NewChatModel'},
};
const named = (field, value) => { assert.ok(names[field][value], field + ' ' + value); return names[field][value]; };
function setting(id) {
  const index = lair.SETTING_IDS.indexOf(id);
  const get = lair.isSettingId(id);
  assert.equal(get,index >= 0);
  add(['setting',hex(id)], (index < 0 ? 'None' : 'Some(' + index + ')') + ':' + +get);
}
function fields(index) {
  const item = lair.SETTINGS[lair.SETTING_IDS[index]];
  let values = 'None';
  if (item.values) {
    const name = valueNames[lair.valueKinds.indexOf(item.values)];
    assert.ok(name, 'unnamed value list at ' + index);
    values = 'Some(' + name + ')';
  }
  add(['fields',index], [named('scope', item.scope), named('apply', item.apply), named('type', item.type),
    named('page', item.page), item.row ?? '-', values,
    item.dynamic ? 'Some(' + named('dynamic', item.dynamic) + ')' : 'None'].join(','));
}

const pages = [...new Set([...lair.HOST_PAGES,...lair.TOC_GATED_PAGES,...Object.keys(lair.PAGE_ALIAS),
  ...lair.PARTICIPANT_PAGES,'remote-device','speech','general','constructor','','미지'])];
for (const page of pages) for (const toc of [[],[page],['unrelated',lair.PAGE_ALIAS[page] && typeof lair.PAGE_ALIAS[page] === 'string' ? lair.PAGE_ALIAS[page] : page]]) pageCase(page,toc);
const rows = [...Object.keys(lair.GIT_ROWS), 'row-settings-assistant','row-keyboard','row-notify-os',
  'row-conv-color','row-new-chat-model','row-delegation-models','row-role-policy','row-app-actions','', 'constructor'];
for (const row of rows) for (const k of ['', 'theme', ...Object.keys(lair.RECOVERY_TITLES),'constructor']) {
  for (const web of [false,true]) for (const title of [false,true]) keys(row,web,title,k);
}
const allOn = flagNames.map(k => !['web','notifyHostHidden','participant'].includes(k));
const filterRows = [...lair.DICTATION_ROWS,'row-output-folder','row-output-root','row-worktree-root','row-device-logs','row-notify-host','row-git-comm','constructor',''];
for (const switches of [allOn, ...allOn.map((_,i) => allOn.map((b,j) => i===j ? !b : b))]) {
  filter([],switches);
  for (const page of pages) for (const row of filterRows) filter([{page,row,mode:0}],switches);
}
filter([...lair.DICTATION_ROWS].map(row => ({page:'speech',row,mode:0})),
  allOn.map((b,i) => i === 3 ? true : i === 4 ? false : b));
for (const remote of [false,true]) for (const mode of [0,1,2]) for (const hidden of [false,true]) {
  filter([{page:'general',row:'row-theme',mode,hidden}],allOn.map((b,i) => i===0 ? remote : b));
}
const item = (row,detail='') => ({row,detail});
const engineItems = [item('unrelated'),item('row-codex'),item('row-other','codex'),item('row-codex'),
  item('row-lone','claude'),item('row-other','codex'),item('row-self','self')];
for (const words of [[],['account'],['preaccountpost'],['count'],['계정'],['ACCOUNT']]) {
  for (const found of [[],engineItems,engineItems.slice(1,3),[item('row-é'),item('x','é')]]) {
    account(found,words,'Account \t계정');
  }
}
for (const [words,hay] of [[[],''],[[''],''],[['x'],''],[['ab','x'],'xxab'],[['ab','y'],'xxab'],
  [['😀','계정'],'😀계정'],[['\ud83d'],'😀'],[['\ude00'],'😀'],[['é'],'e\u0301'],[['ba'],'aaaaba']]) match(words,hay);
lair.SETTING_IDS.forEach(setting);
assert.equal(lair.SETTING_IDS.length, 34);
for (const id of ['', 'constructor','__proto__','toString','approval ','APPROVAL','tool-ask','auto-restart',
  'tool-asks','auto-restar','auto-compac','auto-compact2']) setting(id);
for (let i=0;i<lair.SETTING_IDS.length;i++) fields(i);

// Fixed cases: control characters and odd characters around every text input, and empty lists.
const before = cases.length;
const odd = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\ufeff'];
const around = s => odd.flatMap(c => [c + s, s + c]);
for (const id of around('approval')) setting(id);
for (const page of [...around('browser'), ...around('mcp'), '']) { pageCase(page, []); pageCase('browser', [page]); }
for (const row of [...around('row-git-comm'), ...around('row-notify-os'), '']) keys(row, true, false, '');
for (const k of [...around('recoveryLimit'), ...odd]) keys('', false, false, k);
const everyFlag = [true, false].map(v => flagNames.map(() => v));
for (const flags of everyFlag) {
  filter([], flags);
  filter(lair.SETTING_IDS.map((_, i) => ({page: ['general','speech','git','browser','migrate','remote-share','org-audit','about-device'][i % 8],
    row: ['', 'row-output-root', 'row-device-logs', 'row-speech-model'][i % 4], mode: i % 3})), flags);
  for (const text of [...around('speech'), ...around('row-notify-host')]) filter([{page: text, row: text, mode: 0}], flags);
}
account([], [], '');
account([], ['account'], 'account');
for (const text of around('codex')) account([item('row-codex'), item('row-other', text), item('row-' + text), item('row-orphan', 'nowhere')], ['account'], 'account');
for (const c of odd) { match([c], 'a' + c + 'b'); match(['a' + c], 'ab'); }
match([], ''); match([''], '');
process.stderr.write('fixed cases ' + (cases.length - before) + '\n');

let state = Number(seed) >>> 0;
const next = n => ((state = (Math.imul(state,1664525)+1013904223)>>>0) >>> 8) % n;
const pick = a => a[next(a.length)];
for (let i=0;i<Number(randomCount);i++) {
  const list = (max, fn) => Array.from({length:next(max)},fn);
  pageCase(pick(pages),list(8,() => pick(pages)));
  filter(list(20,() => ({page:pick(pages),row:pick(filterRows),mode:next(3),hidden:next(5)===0})),flagNames.map(() => next(2)===1));
  account(list(18,() => item(pick(engineItems).row,pick(engineItems).detail)),list(5,() => pick(['account','ac','계정','no'])),'account 계정');
  const hay = list(20,() => pick(['a','b','😀','계정',' '])).join('');
  match(list(4,() => pick(['ab','😀','계정','bbb',' '])),hay);
  setting(pick([...lair.SETTING_IDS,'unknown','constructor']));
  keys(pick(rows),next(2)===1,next(2)===1,pick(['','theme','recoveryOrder']));
}
process.stdout.write(JSON.stringify(cases));
