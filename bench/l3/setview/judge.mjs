import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

// Exact lines from Lair 8bd72631. Only these slices are evaluated.
const pinned = {
  "settings-view.ts": {
    "93": "const HOST_PAGES = new Set<SettingsPage>(['engines', 'mcp-skills', 'migrate', 'conversation', 'delegation', 'workspace', 'git', 'browser', 'remote', 'remote-share', 'org-policy', 'org-audit', 'data-backup', 'data-diagnostics', 'data-about']);",
    "95": "const PAGE_ALIAS: Partial<Record<SettingsPage, SettingsPage>> = { mcp: 'mcp-skills', skills: 'mcp-skills', 'data-diagnostics': 'data-about', 'remote-pair': 'remote', 'remote-route': 'remote' };",
    "100": "const TOC_GATED_PAGES = new Set<SettingsPage>(['browser', 'migrate', 'remote-people', 'remote-share', 'org-policy', 'org-audit']);",
    "101": "const normalizePage = (page: SettingsPage): SettingsPage => {",
    "102": "  const normal = PAGE_ALIAS[page] ?? page;",
    "103": "  return TOC_GATED_PAGES.has(normal) && !settingsHasPage(normal) ? 'general' : normal;",
    "104": "};",
    "105": "const pageTarget = (page: SettingsPage): Target => HOST_PAGES.has(page) ? 'host' : 'device';",
    "125": "const RECOVERY_TITLES: Partial<Record<SearchKey, 'recovery.settings.resume.label' | 'recovery.settings.limit.label' | 'recovery.settings.overload.label' | 'recovery.settings.order.label'>> = {",
    "126": "  recoveryResume: 'recovery.settings.resume.label', recoveryLimit: 'recovery.settings.limit.label', recoveryOverload: 'recovery.settings.overload.label', recoveryOrder: 'recovery.settings.order.label',",
    "127": "};",
    "128": "/** 모델 고르기 두 줄은 제목·검색어를 화면 언어 사전(models.search.*)에서 읽는다(화면개선-3 3b). */",
    "129": "const modelRowText = (row: string | undefined, part: 'Title' | 'Words'): string | undefined => row === 'row-new-chat-model' ? modelsText(`models.search.newChat${part}`) : row === 'row-delegation-models' ? modelsText(`models.search.delegation${part}`) : undefined;",
    "131": "const GIT_ROWS: Record<string, 'comm' | 'cred' | 'author' | 'services' | 'ai'> = { 'row-git-comm': 'comm', 'row-git-cred': 'cred', 'row-git-author': 'author', 'row-git-services': 'services', 'row-git-ai': 'ai' };",
    "132": "const gitRowText = (row: string | undefined, part: 'title' | 'words'): string | undefined => {",
    "133": "  const area = row ? GIT_ROWS[row] : undefined;",
    "134": "  return area ? gitText(`gitSettings.search.${area}.${part}`) : undefined;",
    "135": "};",
    "136": "function indexTitle(item: IndexItem): string {",
    "137": "  if (item.row === 'row-settings-assistant') return quickText('quickSetup.title');",
    "138": "  if (item.row === 'row-keyboard') return keyboardText('keyboard.search.title');",
    "139": "  const gitTitle = gitRowText(item.row, 'title');",
    "140": "  if (gitTitle) return gitTitle;",
    "141": "  if (item.row === 'row-notify-os' && isWebClient()) return t('shell.rowNotifyOs.spLabelWeb');",
    "142": "  if (item.row === 'row-conv-color') return t('shell.rowConvColor.spLabel');",
    "143": "  const modelTitle = modelRowText(item.row, 'Title');",
    "144": "  if (modelTitle) return modelTitle;",
    "145": "  if (item.row === 'row-role-policy') return policyText('policy.heading');",
    "146": "  if (item.row === 'row-app-actions') return appActionsText('appActions.search.title');",
    "147": "  const recovery = item.k ? RECOVERY_TITLES[item.k] : undefined;",
    "148": "  if (recovery) return recoveryText(recovery);",
    "149": "  if (item.title) return item.title;",
    "150": "  return item.k ? settingsText(`settings.search.${item.k as TitledKey}.title`) : '';",
    "151": "}",
    "153": "function indexWords(item: IndexItem): string {",
    "154": "  if (item.row === 'row-settings-assistant') return quickText('quickSetup.search');",
    "155": "  if (item.row === 'row-keyboard') return keyboardText('keyboard.search.words');",
    "156": "  // 대화 색 표시 줄: 화면 언어 이름·설명에 방식 이름을 더해 찾는다(검색어 전용 사전 키를 따로 두지 않는다).",
    "157": "  if (item.row === 'row-conv-color') return [t('shell.rowConvColor.spLabel'), t('shell.rowConvColor.spDesc'), t('shell.rowConvColor.header'), t('shell.rowConvColor.background'), t('shell.rowConvColor.accent'), t('shell.rowConvColor.gradient')].join(' ');",
    "158": "  const gitWords = gitRowText(item.row, 'words');",
    "159": "  if (gitWords) return gitWords;",
    "160": "  const modelWords = modelRowText(item.row, 'Words');",
    "161": "  if (modelWords) return modelWords;",
    "162": "  if (item.row === 'row-role-policy') return policyText('policy.search');",
    "163": "  if (item.row === 'row-app-actions') return appActionsText('appActions.search.words');",
    "164": "  const words = item.k ? settingsText(`settings.search.${item.k}.words`) : '';",
    "165": "  return item.row === 'row-notify-os' && isWebClient() ? `${words} ${t('shell.rowNotifyOs.spLabelWeb')}` : words;",
    "166": "}",
    "380": "const webClient = () => window.lair.appInfo.version === 'web';",
    "381": "const DICTATION_ROWS = new Set(['speech-runner-row', 'speech-microphone-row', 'speech-language-row', 'row-speech-model']);",
    "384": "const PARTICIPANT_PAGES = new Set<SettingsPage>(['general', 'about-device']);",
    "790": "export function settingsHasPage(page: SettingsPage): boolean {",
    "791": "  // 실제 목차와 같은 참여자·웹 거름(tocFor)을 거친다(감사 5). 옛 주소는 별칭이 가리키는 쪽으로 본다.",
    "792": "  const wanted = PAGE_ALIAS[page] ?? page;",
    "793": "  const keys: Key[] = remoteWindow() ? ['host', 'device'] : ['local'];",
    "794": "  return keys.some(key => tocFor(key).some(item => item.pages.some(entry => entry.page === wanted)));",
    "795": "}",
    "999": "function searchable(): IndexItem[] {",
    "1000": "  const remote = remoteWindow();",
    "1001": "  return INDEX.filter(item => !item.mode || item.mode === (remote ? 'remote' : 'local'))",
    "1002": "    .filter(item => !rowHidden(item.row))",
    "1003": "    .filter(item => remote || (item.page !== 'remote-device' && item.page !== 'about-device'))",
    "1004": "    .filter(item => item.page !== 'remote-share' || shareAvailable())",
    "1005": "    .filter(item => (item.page !== 'org-policy' && item.page !== 'org-audit') || orgSettingsAllowed())",
    "1006": "    .filter(item => !webClient() || hostSupports('dictation') || item.page !== 'speech' || !DICTATION_ROWS.has(item.row ?? ''))",
    "1007": "    .filter(item => item.row !== 'row-output-folder' || hostSupports(GUEST_FEATURE_OUTPUT_FOLDER))",
    "1008": "    .filter(item => (item.row !== 'row-output-root' && item.row !== 'row-worktree-root') || hostSupports(GUEST_FEATURE_SAVE_LOCATIONS))",
    "1009": "    .filter(item => !webClient() || item.row !== 'row-device-logs')",
    "1010": "    .filter(item => item.row !== 'row-notify-host' || !document.getElementById('row-notify-host')?.hidden)",
    "1011": "    .filter(item => item.page !== 'git' || gitAvailable())",
    "1012": "    .filter(item => item.page !== 'browser' || !remote || hostLibraryAvailable())",
    "1013": "    .filter(item => item.page !== 'migrate' || settingsHasPage('migrate'))",
    "1014": "    .filter(item => !participantMode() || PARTICIPANT_PAGES.has(item.page));",
    "1015": "}",
    "1037": "function accountFirst(found: IndexItem[], words: string[]): IndexItem[] {",
    "1038": "  const known = settingsText('settings.search.accountWords').toLowerCase().split(/\\s+/).filter(Boolean);",
    "1039": "  if (!words.some(word => known.some(item => word.includes(item)))) return found;",
    "1040": "  const rest = found.filter(item => !item.detail || !found.some(other => other.row === `row-${item.detail}`));",
    "1041": "  const ordered: IndexItem[] = [];",
    "1042": "  for (const item of rest) {",
    "1043": "    ordered.push(...found.filter(other => other.detail && item.row === `row-${other.detail}`), item);",
    "1044": "  }",
    "1045": "  return ordered;",
    "1046": "}",
    "1054": "  results = accountFirst(searchable().filter(item => { const hay = `${indexTitle(item)} ${indexWords(item)}`.toLowerCase(); return words.every(word => hay.includes(word)); }), words);"
  },
  "settings-catalog.ts": {
    "17": "export const SETTING_IDS = [",
    "18": "  // 앱 전체, 바로 적용",
    "19": "  'answer-language',",
    "20": "  'answer-detail',",
    "21": "  'change-marks',",
    "22": "  'empty-pane-open',",
    "23": "  'new-chat-model',",
    "24": "  'approval',",
    "25": "  'tool-ask',",
    "26": "  'notifications',",
    "27": "  'auto-compact',",
    "28": "  'auto-restart',",
    "29": "  'recovery-auto-resume',",
    "30": "  'recovery-on-limit',",
    "31": "  'recovery-overload-fallback',",
    "32": "  'delegation',",
    "33": "  'delegation-preset',",
    "34": "  'claude-user-mcp',",
    "35": "  'codex-user-mcp',",
    "36": "  // 대화를 지정해 연 경우(입력칸 명령)만, 그 대화와 그 대화의 프로젝트",
    "37": "  'project-delegation-preset',",
    "38": "  'session-delegation-preset',",
    "39": "  'session-memory',",
    "40": "  // 설정의 그 칸을 여는 항목: 비밀값·로그인, 이 기기 화면 설정, 재시작이나 별도 동의가 있는 설정",
    "41": "  'engine-login',",
    "42": "  'remote-door',",
    "43": "  'mcp-servers',",
    "44": "  'workspace',",
    "45": "  'folder-root',",
    "46": "  'save-locations',",
    "47": "  'theme',",
    "48": "  'ui-language',",
    "49": "  'terminal',",
    "50": "  'speech',",
    "51": "  'common-rules',",
    "52": "  'code-completion',",
    "53": "  'delegation-models',",
    "54": "  'recovery-order',",
    "55": "  'skills',",
    "56": "  'app-actions',",
    "57": "] as const;",
    "84": "export const ANSWER_LANGUAGE_VALUES = ['screen', 'written', 'ko', 'en', 'ja', 'zh'] as const;",
    "85": "export const APPROVAL_VALUES = ['ask', 'workspace', 'full'] as const;",
    "86": "export const AUTO_COMPACT_VALUES = ['off', '150000', '250000'] as const;",
    "87": "export const ON_LIMIT_VALUES = ['stop', 'wait', 'fallback'] as const;",
    "88": "/** 위임 프리셋. none 은 그 범위의 정책을 지운다(전역이면 정책 없음, 프로젝트·대화면 위 층을 따름). custom 은 지금 값으로만 보이고 제안 값으로는 받지 않는다. */",
    "89": "export const PRESET_VALUES = ['none', 'save', 'balanced', 'best', 'lair-dev'] as const;",
    "93": "const def = (id: SettingId, scope: SettingScope, apply: 'request' | 'open', type: SettingDef['type'], page: SettingPage, row?: string,",
    "94": "  extra: Partial<Pick<SettingDef, 'values' | 'dynamic'>> = {}): SettingDef => ({ id, scope, apply, type, page, ...(row ? { row } : {}), ...extra });",
    "96": "export const SETTINGS: Readonly<Record<SettingId, SettingDef>> = {",
    "97": "  'answer-language': def('answer-language', 'global', 'request', 'enum', 'conversation', 'row-answer-language', { values: ANSWER_LANGUAGE_VALUES }),",
    "98": "  'answer-detail': def('answer-detail', 'global', 'request', 'enum', 'conversation', 'row-answer-detail', { values: ANSWER_DETAILS }),",
    "99": "  'change-marks': def('change-marks', 'global', 'request', 'bool', 'conversation', 'row-change-marks'),",
    "100": "  'empty-pane-open': def('empty-pane-open', 'global', 'request', 'enum', 'conversation', 'row-empty-pane-open', { values: EMPTY_PANE_OPENS }),",
    "101": "  'new-chat-model': def('new-chat-model', 'global', 'request', 'enum', 'conversation', 'row-new-chat-model', { dynamic: 'new-chat-model' }),",
    "102": "  'approval': def('approval', 'global', 'request', 'enum', 'conversation', 'row-new-chat-approval', { values: APPROVAL_VALUES }),",
    "103": "  'tool-ask': def('tool-ask', 'global', 'request', 'enum', 'conversation', 'row-tool-ask', { values: ['auto', 'ask'] }),",
    "104": "  'notifications': def('notifications', 'global', 'request', 'bool', 'notify', 'row-notify-os'),",
    "105": "  'auto-compact': def('auto-compact', 'global', 'request', 'enum', 'conversation', 'row-auto-compact', { values: AUTO_COMPACT_VALUES }),",
    "106": "  'auto-restart': def('auto-restart', 'global', 'request', 'bool', 'conversation', 'row-auto-restart'),",
    "107": "  'recovery-auto-resume': def('recovery-auto-resume', 'global', 'request', 'bool', 'conversation', 'row-recovery-resume'),",
    "108": "  'recovery-on-limit': def('recovery-on-limit', 'global', 'request', 'enum', 'conversation', 'row-recovery-limit', { values: ON_LIMIT_VALUES }),",
    "109": "  'recovery-overload-fallback': def('recovery-overload-fallback', 'global', 'request', 'bool', 'conversation', 'row-recovery-overload'),",
    "110": "  'delegation': def('delegation', 'global', 'request', 'bool', 'delegation', 'row-delegation'),",
    "111": "  'delegation-preset': def('delegation-preset', 'global', 'request', 'enum', 'delegation', 'row-role-policy', { values: PRESET_VALUES }),",
    "112": "  'claude-user-mcp': def('claude-user-mcp', 'global', 'request', 'bool', 'mcp-skills', 'row-user-mcp'),",
    "113": "  'codex-user-mcp': def('codex-user-mcp', 'global', 'request', 'bool', 'mcp-skills', 'row-codex-user-mcp'),",
    "114": "  'project-delegation-preset': def('project-delegation-preset', 'project', 'request', 'enum', 'delegation', 'row-role-policy', { values: PRESET_VALUES }),",
    "115": "  'session-delegation-preset': def('session-delegation-preset', 'session', 'request', 'enum', 'delegation', 'row-role-policy', { values: PRESET_VALUES }),",
    "116": "  'session-memory': def('session-memory', 'session', 'request', 'bool', 'conversation'),",
    "117": "  'engine-login': def('engine-login', 'global', 'open', 'none', 'engines'),",
    "118": "  'remote-door': def('remote-door', 'global', 'open', 'none', 'remote', 'row-remote-door'),",
    "119": "  'mcp-servers': def('mcp-servers', 'global', 'open', 'none', 'mcp-skills'),",
    "120": "  'workspace': def('workspace', 'global', 'open', 'none', 'workspace', 'row-workspace'),",
    "121": "  'folder-root': def('folder-root', 'global', 'open', 'none', 'workspace', 'row-folder-root'),",
    "122": "  'save-locations': def('save-locations', 'global', 'open', 'none', 'workspace', 'row-output-root'),",
    "123": "  'theme': def('theme', 'global', 'open', 'none', 'general', 'row-theme'),",
    "124": "  'ui-language': def('ui-language', 'global', 'open', 'none', 'general', 'row-ui-language'),",
    "125": "  'terminal': def('terminal', 'global', 'open', 'none', 'terminal'),",
    "126": "  'speech': def('speech', 'global', 'open', 'none', 'speech'),",
    "127": "  'common-rules': def('common-rules', 'global', 'open', 'none', 'workspace', 'row-common-rules'),",
    "128": "  'code-completion': def('code-completion', 'global', 'open', 'none', 'workspace', 'row-cc-enabled'),",
    "129": "  'delegation-models': def('delegation-models', 'global', 'open', 'none', 'delegation', 'row-delegation-models'),",
    "130": "  'recovery-order': def('recovery-order', 'global', 'open', 'none', 'conversation', 'row-recovery-order'),",
    "131": "  'skills': def('skills', 'global', 'open', 'none', 'mcp-skills'),",
    "132": "  // 카드 적용은 백엔드 연결이 필요해 설정 위치 열기로만 둔다(docs/notes/app-actions-2026-10-13.md 화면·논쟁 9).",
    "133": "  'app-actions': def('app-actions', 'global', 'open', 'none', 'conversation', 'row-app-actions'),",
    "134": "};",
    "135": "",
    "136": "export function isSettingId(value: unknown): value is SettingId {",
    "137": "  return typeof value === 'string' && Object.prototype.hasOwnProperty.call(SETTINGS, value);",
    "138": "}"
  }
};

const [copy, seed = '1', randomCount = '600'] = process.argv.slice(2);
const books = JSON.parse(readFileSync(new URL('./codebooks.json', import.meta.url), 'utf8'));
const source = {};
for (const [file, lines] of Object.entries(pinned)) {
  source[file] = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
  for (const [n, expected] of Object.entries(lines)) {
    assert.equal(source[file][Number(n) - 1], expected, file + ':' + n);
  }
}
const slice = (file, a, b = a) => source[file].slice(a - 1, b).join('\n');
const view = (a, b) => slice('settings-view.ts', a, b);
const catalog = (a, b) => slice('settings-catalog.ts', a, b);
const body = [
  view(93), view(95), view(100,105), view(125,129), view(131,151), view(153,166),
  view(380), view(381), view(384), view(790,795), view(999,1015), view(1037,1046),
  catalog(17,57), catalog(84,89), catalog(93,94), catalog(96,138),
  'function matched(searchable, words, indexTitle, indexWords, accountFirst) { let results;',
  view(1054), 'return results; }',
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
// Stable codes represent the selected localization operation. Exact Lair text
// calls above return their keys, so this mapping observes the original branches.
const keyCodes = new Map([
  ['',0], ['quickSetup.title',1], ['quickSetup.search',1],
  ['keyboard.search.title',2], ['keyboard.search.words',2],
  ['shell.rowNotifyOs.spLabelWeb',15], ['shell.rowConvColor.spLabel',16],
  [['spLabel','spDesc','header','background','accent','gradient'].map(k => 'shell.rowConvColor.'+k).join(' '),16],
  ['models.search.newChatTitle',17], ['models.search.newChatWords',17],
  ['models.search.delegationTitle',18], ['models.search.delegationWords',18],
  ['policy.heading',19], ['policy.search',19], ['appActions.search.title',20], ['appActions.search.words',20],
  ...Object.values(lair.RECOVERY_TITLES).map((k,i) => [k,21+i]),
  ['literal title',25], [' shell.rowNotifyOs.spLabelWeb',28],
  ...Object.values(lair.GIT_ROWS).flatMap((k,i) => ['title','words'].map(part => ['gitSettings.search.'+k+'.'+part,10+i])),
]);
function encodeKey(text) {
  if (keyCodes.has(text)) return keyCodes.get(text);
  if (typeof text === 'string' && text.startsWith('settings.search.')) {
    return text.endsWith(' shell.rowNotifyOs.spLabelWeb') ? 27 : 26;
  }
  assert.ok(typeof text === 'function' || String(text).startsWith('gitSettings.search.'));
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
  add(['normalize',hex(page),...strings(toc)],typeof normalized === 'string' ? hex(normalized) : 'inherited',
    typeof normalized === 'string' ? {} : {known: 'plain-object inherited alias', normalized: hex(page)});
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
const valueNames = ['ANSWER_LANGUAGE_VALUES','ANSWER_DETAILS','EMPTY_PANE_OPENS','APPROVAL_VALUES','AUTO_COMPACT_VALUES','ON_LIMIT_VALUES','PRESET_VALUES'];
function setting(id) {
  const index = lair.SETTING_IDS.indexOf(id);
  const get = lair.isSettingId(id);
  assert.equal(get,index >= 0);
  add(['setting',hex(id)], index + ':' + +get);
}
function fields(index) {
  const item = lair.SETTINGS[lair.SETTING_IDS[index]];
  const values = item?.values && (valueNames[lair.valueKinds.indexOf(item.values)] ?? '[');
  add(['fields',index],vec(Object.keys(books).map(k => item ? books[k].indexOf((k === 'values' ? values : item[k]) ?? '') : -1)));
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
for (const id of ['', 'constructor','__proto__','toString','approval ','APPROVAL']) setting(id);
for (let i=-1;i<=lair.SETTING_IDS.length;i++) fields(i);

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
