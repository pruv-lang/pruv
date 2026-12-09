// LMAP-VD judge: Lair src/backend/schedules.ts at afb593333 (checkScheduleInput, checkScheduleSaveInput, scheduleSaveProblem,
// scheduleSaveDetails, taskImportDetails, scheduleLinkDetails, describeChat, describeScriptChat and the scalar callees they call),
// exact line cuts run as Lair with host stubs. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>".
// The spec lane is the same Lair cuts with the one change named below.
// Known differences:
//   KD-16 clipValue's `text.slice(0, max)` and the `.slice(0, 8)` id heads cut at a UTF-16 unit, so an astral char that
//         straddles the cut leaves a lone high surrogate (sent on as U+FFFD by the UTF-8 encoder); the port cuts at a char
//         boundary and drops that char whole (spec lane: the same cut at a char boundary).
// Host scope (both lanes alike): NFC of the name (the packet carries the NFC text), URL.parse of the trimmed script url
// (url_ok), the wire / i18n texts (stubbed to their keys), the ported callees whose inputs the host reads (checkRepeat,
// checkLocalInput, checkPrecheck, checkScheduleStop, checkScriptTrigger: scenario flags), repeatText / describeStop (one part
// each), fillEditOmitted (identity: the edit fill is the host's), titleOf (a map) and the caller session.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join as pathJoin } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const SC = 'src/backend/schedules.ts', SH = 'src/shared/schedules.ts', CT = 'src/shared/contracts.ts', RP = 'src/shared/role-policy.ts',
  IL = 'src/shared/input-limits.ts', PIN = 'afb593333';
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const files = Object.fromEntries([SC, SH, CT, RP, IL].map(f => [f, read(f).split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(SC, 30, 'export const SCHEDULE_NAME_MAX = 80;'); expect(SC, 32, 'const SCRIPT_URL_MAX = 4000;'); expect(SC, 33, 'const SCRIPT_PROFILE_MAX = 128;');
expect(SC, 202, 'export function joinCardLines('); expect(SC, 209, '}'); expect(SC, 212, 'function clipValue(text: string, max = 300)'); expect(SC, 214, '}');
expect(SC, 220, 'export function scheduleSaveProblem('); expect(SC, 222, '}');
expect(SC, 229, 'export function scheduleSaveDetails('); expect(SC, 277, '}');
expect(SC, 280, 'export function taskImportDetails('); expect(SC, 291, '}');
expect(SC, 297, 'export function scheduleLinkDetails('); expect(SC, 302, '}');
expect(SC, 305, 'function describeChat('); expect(SC, 311, '}'); expect(SC, 317, 'function describeScriptChat('); expect(SC, 328, '}');
expect(SC, 405, 'export function checkScheduleInput('); expect(SC, 473, '}');
expect(SC, 496, 'export function checkScheduleSaveInput('); expect(SC, 531, '}');
expect(SC, 593, 'export function checkScheduleChat('); expect(SC, 611, '}');
expect(SH, 9, 'export const SCHEDULE_PROMPT_MAX = 20_000;'); expect(SH, 11, 'export const PRECHECK_COMMAND_MAX = 2000;');
expect(SH, 18, 'export const LOCAL_TIMEOUT_DEFAULT = 60;'); expect(SH, 21, 'export const SCHEDULE_MODEL_TIERS = MODEL_TIERS;');
expect(CT, 466, 'export const ENGINE_IDS'); expect(RP, 103, "export const MODEL_TIERS = ['cheap', 'mid', 'strong'] as const;");
expect(IL, 3, 'export const PATH_MAX = 8192;');
const CUTS = [[SC, 30, 33], [SC, 202, 214], [SC, 220, 222], [SC, 229, 302], [SC, 305, 311], [SC, 317, 328], [SC, 405, 473], [SC, 496, 531],
  [SC, 593, 611], [SH, 9], [SH, 11], [SH, 18], [RP, 103], [SH, 21], [CT, 466], [IL, 3]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

// ---- host stubs ----
class WireError extends Error { constructor(text, message) { super(message ?? ''); this.text = text; } }
const wire = (key, args) => ({key, args: args ?? {}});
const wireOf = e => (e instanceof WireError ? e.text : undefined);
const workText = {in: (lang, key) => key};
const scheduleStartReason = (ko, en, code) => ({key: code, args: {label: ko}});
const S = {};
const stubThrow = key => { throw new WireError({key, args: {}}); };
const FREE = {WireError, wire, wireOf, workText, scheduleStartReason,
  checkRepeat: raw => (S.repeatBad ? stubThrow('stub.repeat') : {kind: raw?.kind ?? 'daily'}),
  checkPrecheck: () => (S.precheck === 'bad' ? stubThrow('stub.precheck') : S.precheck === 'set' ? {command: 'p'} : undefined),
  checkScheduleStop: () => (S.stopBad ? stubThrow('stub.stop') : undefined),
  checkScriptTrigger: () => (S.triggerBad ? stubThrow('stub.trigger') : {source: 'task', id: 't'}),
  checkLocalInput: (v, name) => (v.local?.command === 'script'
    ? (S.scriptLocalBad ? stubThrow('stub.local') : {name, local: {command: 'script'}})
    : (S.localBad ? stubThrow('stub.local') : {name, local: {command: 'c'}})),
  repeatText: () => 'REPEAT', describeStop: stop => (stop ? ['STOP'] : undefined), fillEditOmitted: raw => raw};
const consts = CUTS.slice(9).map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const body = CUTS.slice(0, 9).map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
// KD-16 spec lane: every UTF-16 cut becomes a char-boundary cut
const specBody = body.replace('text.slice(0, max)', 'cutUnits(text, max)').replace(/([\w.]+)\.slice\(0, 8\)/g, 'cutUnits($1, 8)');
if (body.split('slice(0, 8)').length !== 5 || specBody.includes('slice(0, 8)') || specBody === body) throw new Error('spec lane cut changed');
const cutUnits = (t, max) => { let units = 0, out = ''; for (const ch of t) { units += ch.length; if (units > max) break; out += ch; } return out; };
const EXPORTS = 'return {checkScheduleInput, checkScheduleSaveInput, scheduleSaveProblem, scheduleSaveDetails, taskImportDetails, scheduleLinkDetails, sameChatUsable};';
const lane = code => new Function('cutUnits', ...Object.keys(FREE), `${stripTypeScriptTypes(`${consts}\n${code}`)}\n${EXPORTS}`)(cutUnits, ...Object.values(FREE));
const LAIR = lane(body), SPEC = lane(specBody);
const caught = f => { try { return {value: f()}; } catch (e) { if (e instanceof WireError) return {wire: e.text}; throw e; } };

// ---- packet / answer tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined ? '-' : T(v));
const has = v => (v === undefined ? 'Missing' : v === null ? 'Null' : typeof v === 'object' && !Array.isArray(v) ? 'Value' : 'Other');
const str = v => (typeof v === 'string' ? v : undefined);

const BAD = {'wireGithub.schedule.inputShape': 'Input', 'wireGithub.schedule.nameLength': 'NameLength', 'schedule-engine-any-shape': 'AnyShape',
  'schedule-engine-any-task': 'AnyTask', 'wireWork.schedule.scriptWithLocal': 'ScriptWithLocal', 'wireWork.schedule.scriptUrl': 'ScriptUrl',
  'wireWork.schedule.scriptProfile': 'ScriptProfile', 'stub.trigger': 'Trigger', 'stub.local': 'Local', 'wireGithub.schedule.chatShape': 'ChatShape',
  'wireWork.schedule.scriptChatNone': 'ScriptChatNone', 'wireGithub.schedule.notifyNeedsSameChat': 'NotifyNeedsSame',
  'wireWork.schedule.localNoChat': 'LocalNoChat', 'wireGithub.schedule.promptLength': 'PromptLength', 'wireGithub.schedule.engine': 'Engine',
  'wireGithub.schedule.modelMissing': 'ModelMissing', 'wireGithub.schedule.model': 'Model', 'wireGithub.schedule.projectPath': 'ProjectPath',
  'wireWork.schedule.engineAnyAccount': 'AnyAccount', 'stub.repeat': 'Repeat', 'stub.precheck': 'Precheck',
  'wireGithub.schedule.precheckInvalid': 'PrecheckInvalid', 'stub.stop': 'Stop', 'schedule-engine-any-same-chat': 'AnySameChat'};
const FIELD = {startFallback: 'FallbackShape', script: 'ScriptShape', account: 'AccountShape'};
const badOf = text => {
  const name = text.key === 'wireWork.schedule.fieldShape' ? FIELD[text.args.field] : BAD[text.key];
  if (!name) throw new Error('unmapped wire ' + JSON.stringify(text));
  return name;
};

// ---- raw input as the host reads it (Raw field order) ----
function rawText(value, editing) {
  const o = !!value && typeof value === 'object';
  const v = o ? value : {};
  const any = v.engineAny, script = v.script, chat = v.chat, iso = v.isolation;
  const sc = has(script) === 'Value' ? script : {};
  const url = str(sc.url), trimmedUrl = url?.trim();
  let urlOk = false;
  if (trimmedUrl) { const a = URL.parse(trimmedUrl); urlOk = !!a && (a.protocol === 'http:' || a.protocol === 'https:'); }
  const ch = has(chat) === 'Value' ? chat : {};
  const sid = ch.sessionId;
  const fallback = v.startFallback === undefined ? 'Missing' : v.startFallback === null ? 'Null' : typeof v.startFallback === 'boolean' ? 'Value' : 'Other';
  const notify = v.notifyParent === undefined ? 'Unset' : typeof v.notifyParent === 'boolean' ? 'Bool' : 'Other';
  const clear = v.precheckClear === undefined ? 'Missing' : v.precheckClear === true ? 'True' : 'Other';
  return [B(o), OT(typeof v.name === 'string' ? v.name.normalize('NFC') : undefined), has(any), OT(any != null ? str(any.tier) : undefined), fallback,
    has(script), OT(url), B(sc.url !== undefined), B(urlOk), OT(str(sc.profile)), B(sc.profile !== undefined), B(sc.on != null && S.triggerBad),
    has(v.local), B(v.repeat?.kind === 'every'), B(S.scriptLocalBad), B(S.localBad),
    has(chat), OT(str(ch.kind)), OT(str(sid)), B(sid !== undefined && sid !== null && typeof sid !== 'string'), notify, B(v.notifyParent === true),
    OT(str(v.prompt)), OT(str(v.engine)), OT(str(v.model)), B(v.model !== undefined), OT(str(v.projectPath)), OT(str(v.account)), B(v.account !== undefined),
    B(S.repeatBad), B(S.precheck === 'bad'), B(S.precheck === 'set'), B(v.precheck === null), clear, B(S.stopBad),
    OT(iso != null ? str(iso.kind) : undefined), B(editing)].join(' ');
}
const checkOut = r => {
  if (r.wire) return `bad ${badOf(r.wire)}`;
  const input = r.value;
  const kind = input.script ? 'Script' : input.local ? 'Local' : 'Ai';
  const iso = kind !== 'Ai' || !input.isolation ? '-' : input.isolation.kind === 'worktree' ? 'Worktree' : 'Copy';
  return `ok ${kind} ${T(input.name)} ${iso} ${B(kind === 'Ai' && input.precheckClear === true)}`;
};
function checkRun(L, c) {
  Object.assign(S, c.flags);
  return checkOut(caught(() => L.checkScheduleInput(c.value, 0, true, c.editing)));
}
function saveRun(L, c) {
  Object.assign(S, c.flags);
  const text = L.scheduleSaveProblem({schedule: c.value, ...(c.editing ? {id: 'e'} : {})}, c.existing);
  return text === undefined ? 'ok' : `bad ${badOf(text)}`;
}

// ---- card parts -> lines ----
const KEY = {'wireWork.appActionCard.scheduleNew': ['New', 'name'], 'wireWork.appActionCard.scheduleEdit': ['Edit', 'name', 'id'],
  'wireWork.appActionCard.scheduleFolder': ['Folder', 'path'], 'wireWork.appActionCard.scheduleFolderWorktree': ['FolderWorktree', 'path'],
  'wireWork.appActionCard.scheduleFolderCopy': ['FolderCopy', 'path'], 'wireWork.appActionCard.scheduleScriptUrl': ['ScriptUrl', 'url'],
  'wireWork.appActionCard.scheduleScriptProfile': ['ScriptProfile', 'profile'], 'wireWork.appActionCard.scheduleScriptChatHere': ['ScriptChatHere'],
  'wireWork.appActionCard.scheduleScriptChatSame': ['ScriptChatSame', 'title'], 'wireWork.appActionCard.scheduleScriptChatNew': ['ScriptChatNew'],
  'wireWork.appActionCard.scheduleScriptChatNextNew': ['ScriptChatNextNew'], 'wireGithub.schedule.cardNotifyParentOn': ['NotifyOn'],
  'wireGithub.schedule.cardNotifyParentOff': ['NotifyOff'], 'wireWork.appActionCard.scheduleLocalCommand': ['LocalCommand', 'command', 'seconds'],
  'wireWork.appActionCard.scheduleEngineAccount': ['EngineAccount', 'engine', 'account'], 'wireWork.appActionCard.scheduleEngine': ['Engine', 'engine'],
  'wireWork.appActionCard.schedulePrecheckCommand': ['PrecheckCommand', 'command'], 'wireWork.appActionCard.schedulePrecheckClear': ['PrecheckClear'],
  'wireWork.appActionCard.schedulePrompt': ['Prompt', 'prompt'], 'wireGithub.schedule.cardChatEveryNew': ['ChatEveryNew'],
  'wireGithub.schedule.cardChatNone': ['ChatNone'], 'wireGithub.schedule.cardChatNextNew': ['ChatNextNew'],
  'wireGithub.schedule.cardChatSame': ['ChatSame', 'title'], 'wireGithub.schedule.cardLinkHead': ['LinkHead', 'id']};
const lineOf = parts => {
  const [p] = parts;
  if (typeof p === 'string' && p.startsWith('$ ') && parts.length === 1) return ['Shell', p, ''];
  if (p === 'STOP' && parts.length === 1) return ['Stop', '', ''];
  if (p.key === 'wireWork.appActionCard.scheduleRepeatLabel' && parts.length === 2 && parts[1] === 'REPEAT') return ['Repeat', '', ''];
  if (parts.length !== 1) throw new Error('unexpected line ' + JSON.stringify(parts));
  if (p.key === 'schedule-engine-any') return ['EngineAny', /workPanels\.schedule\.tier\.(\w+)/.exec(p.args.label)[1], ''];
  const k = KEY[p.key];
  if (!k) throw new Error('unmapped line ' + JSON.stringify(p));
  return [k[0], k[1] ? String(p.args[k[1]]) : '', k[2] ? String(p.args[k[2]]) : ''];
};
const linesOut = parts => {
  if (parts === undefined) return '0';
  const lines = [[]];
  for (const p of parts) { if (p === '\n') lines.push([]); else lines.at(-1).push(p); }
  return [String(lines.length), ...lines.map(lineOf).map(([k, a, b]) => `${k} ${T(a)} ${T(b)}`)].join(' ');
};
// the card cut with checkScheduleInput as the gate the host already passed: it sees the checked input as is
const CARD_GATE = 'input = checkScheduleInput(args.schedule, 0, true, args.id !== undefined);';
if (body.split(CARD_GATE).length !== 2) throw new Error('card gate cut changed');
const CARD = new Map([[LAIR, lane(body.replace(CARD_GATE, 'input = args.__input;'))], [SPEC, lane(specBody.replace(CARD_GATE, 'input = args.__input;'))]]);
function cardRun(L, c) {
  const titleOf = c.titles ? id => c.titles[id] : undefined;
  return linesOut(CARD.get(L).scheduleSaveDetails({...c.args, __input: c.input}, titleOf, c.caller));
}
const linkRun = (L, c) => linesOut(L.scheduleLinkDetails(c.args, c.titles ? id => c.titles[id] : undefined));
const importRun = (L, c) => {
  const parts = L.taskImportDetails(c.args);
  if (parts === undefined) return '0';
  // every import line is one string part, so the parts are line, '\n', line, ...: a name '\n' stays a line
  if (parts.length % 2 !== 1 || parts.some((p, i) => typeof p !== 'string' || (i % 2 === 1 && p !== '\n'))) throw new Error('bad import line');
  const lines = parts.filter((_, i) => i % 2 === 0);
  return [String(lines.length), ...lines.map(T)].join(' ');
};

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = xs => xs[Math.floor(rnd() * xs.length)];
const chance = p => rnd() < p;
const int = n => Math.floor(rnd() * n);
const many = (n, f) => Array.from({length: n}, f);

const ASTRAL = ['😀', '𝄞', '🀄'];
const CH = ['a', 'b', ' ', '가', 'é', 'é', '\t', '\n', ' ', ' ', '﻿', '\u0085', '\u0001', '\u007f', '😀', '　', 'Z'];
const text = (n = pick([0, 1, 3, 8, 20])) => many(n, () => pick(CH)).join('');
// a text of about `units` UTF-16 units, an astral char straddling the cut when `astral`
const edge = (units, astral = chance(0.5)) => {
  const head = 'a'.repeat(Math.max(0, units - 1 - int(2)));
  return head + (astral ? pick(ASTRAL) : pick(['가', 'b'])) + many(int(3), () => pick(['c', '😀', '나'])).join('');
};
const NAMES = ['n', ' 이름 ', '\u0001x\u0085y ', '\t\n', '', '   ', 'é', 'a'.repeat(80), 'a'.repeat(81), '😀'.repeat(40), '😀'.repeat(41), ' ' + 'b'.repeat(80) + '\u0000',
  '\u001fq\u001f', 'a\u009fb\u009e', '\u0001\u0002', '\u0001' + 'a'.repeat(80)];
const PROMPTS = ['p', '  ', '', '\t', '\u000b', '　', 'x'.repeat(20000), 'x'.repeat(20001), ' 한 글\n줄 ', '😀'.repeat(10000), '😀'.repeat(10001)];
const URLS = ['https://a.b/c', ' http://x ', 'ftp://x', 'notaurl', '', '   ', 'https://a\u0000b', 'https://' + 'a'.repeat(3992), 'https://' + 'a'.repeat(3993), 'http://[::1]:80/', 'https://ü.de/'];
const PROFILES = ['p', ' p ', '', ' ', 'a'.repeat(128), 'a'.repeat(129), 'x\u0000', '😀'.repeat(64), '😀'.repeat(65)];
const MODELS = [undefined, '', ' ', 'gpt', 'a'.repeat(128), 'a'.repeat(129), null, 5];
const ENGINES = ['codex', 'claude', 'cursor', 'gemini', 'nope', '', undefined, 3, 'Codex'];
const ACCOUNTS = [undefined, 'auto', '', 'me', 'a'.repeat(128), 'a'.repeat(129), '😀'.repeat(64), '😀'.repeat(65), null, 7];
const PATHS = ['/p', '', 'p', 'a'.repeat(8192), 'a'.repeat(8193), undefined, 1];
const ANYS = [undefined, undefined, undefined, null, {tier: 'cheap'}, {tier: 'mid'}, {tier: 'strong'}, {tier: 'x'}, {}, 'cheap', [], {tier: 3}, Object.assign([], {tier: 'mid'})];
const CHATS = [undefined, undefined, null, {kind: 'new'}, {kind: 'none'}, {kind: 'same'}, {kind: 'same', sessionId: 's1'}, {kind: 'same', sessionId: ''},
  {kind: 'same', sessionId: null}, {kind: 'same', sessionId: 5}, {kind: 'same', sessionId: 'a'.repeat(128)}, {kind: 'same', sessionId: 'a'.repeat(129)},
  {kind: 'same', sessionId: '😀'.repeat(64)}, {kind: 'same', sessionId: '😀'.repeat(65)}, {kind: 'x'}, {kind: 3}, {}, 'same', []];
const NOTIFY = [undefined, undefined, true, false, 'yes', null];
const flags = () => ({repeatBad: chance(0.08), precheck: pick(['none', 'none', 'none', 'set', 'bad']), stopBad: chance(0.06), triggerBad: chance(0.1),
  scriptLocalBad: chance(0.08), localBad: chance(0.1)});
const put = (o, k, v) => { if (v !== undefined || chance(0.2)) o[k] = v; return o; };
function rawValue() {
  if (chance(0.03)) return pick([null, undefined, 'x', 5, []]);
  const kind = pick(['ai', 'ai', 'ai', 'script', 'local', 'every']);
  const v = {};
  put(v, 'name', chance(0.9) ? pick(NAMES.concat([text(), text()])) : pick([undefined, 3, null]));
  put(v, 'engineAny', pick(ANYS));
  put(v, 'startFallback', pick([undefined, undefined, true, false, null, 'yes']));
  if (kind === 'script') {
    v.script = chance(0.9) ? {} : pick([null, 'x', []]);
    if (typeof v.script === 'object' && v.script && !Array.isArray(v.script)) {
      put(v.script, 'url', pick([undefined, ...URLS, 3]));
      put(v.script, 'profile', pick([undefined, undefined, ...PROFILES, null]));
      put(v.script, 'on', pick([undefined, undefined, null, {source: 'task'}]));
    }
    if (chance(0.1)) v.local = pick([{command: 'c'}, null, 'x']);
  }
  if (kind === 'local') v.local = chance(0.9) ? {command: 'c'} : pick(['x', []]);
  if (kind === 'every' || chance(0.1)) v.repeat = {kind: 'every'};
  else put(v, 'repeat', pick([undefined, {kind: 'daily'}, {kind: 'github'}, 'every']));
  put(v, 'chat', pick(CHATS));
  put(v, 'notifyParent', pick(NOTIFY));
  put(v, 'prompt', pick([...PROMPTS, text(), undefined, 4]));
  put(v, 'engine', pick(ENGINES));
  put(v, 'model', pick(MODELS));
  put(v, 'projectPath', pick(PATHS));
  put(v, 'account', pick(ACCOUNTS));
  put(v, 'precheck', pick([undefined, undefined, null, {command: 'x'}]));
  put(v, 'precheckClear', pick([undefined, undefined, true, false, 'true']));
  put(v, 'isolation', pick([undefined, {kind: 'worktree'}, {kind: 'copy'}, {kind: 'none'}, 'worktree', null]));
  put(v, 'effort', pick([undefined, 'high', '']));
  return v;
}
const savedText = e => [B(!!e?.engineAny), OT(e?.account), B(e?.chat?.kind === 'same')].join(' ');
const existing = () => (chance(0.15) ? undefined : {engineAny: pick([undefined, null, {tier: 'cheap'}]), account: pick([undefined, 'auto', 'me', '']),
  chat: pick([undefined, {kind: 'same'}, {kind: 'new'}, {kind: 'same', sessionId: 's'}])});

function make(kind, c, packet) {
  const run = {check: checkRun, save: saveRun, card: cardRun, link: linkRun, import: importRun}[kind];
  const spec = run(SPEC, c), lair = run(LAIR, c);
  const tag = spec === lair ? '-' : 'KD-16';
  return {spec, lair, tag, packet: `${kind} ${packet}`};
}
const checkCase = (...a) => {
  const value = a.length > 0 ? a[0] : rawValue(), editing = a.length > 1 ? a[1] : chance(0.4), f = a.length > 2 ? a[2] : flags();
  Object.assign(S, f);
  return make('check', {value, editing, flags: f}, rawText(value, editing));
};
const saveCase = (...a) => {
  const value = a.length > 0 ? a[0] : rawValue(), editing = a.length > 1 ? a[1] : chance(0.6), f = a.length > 2 ? a[2] : flags(), ex = a.length > 3 ? a[3] : existing();
  Object.assign(S, f);
  return make('save', {value, editing, flags: f, existing: ex}, `${rawText(value, editing)} ${savedText(ex)}`);
};

// ---- checked inputs for the card ----
const KINDW = {new: 'New', none: 'Off', same: 'Same'};
function cardInput() {
  const kind = pick(['ai', 'ai', 'script', 'local']);
  const long = () => (chance(0.3) ? edge(pick([300, 300, 301, 80, 2000])) : text());
  const input = {name: chance(0.2) ? edge(300) : text(int(12) + 1), prompt: chance(0.3) ? edge(pick([300, 301])) + ' \t x' : pick(PROMPTS.slice(0, 7).concat([text()])),
    repeat: {kind: pick(['daily', 'github', 'weekly'])}, projectPath: long()};
  if (kind === 'script') {
    input.script = {};
    if (chance(0.7)) input.script.url = pick(['https://a.b', '', edge(300)]);
    if (chance(0.5)) input.script.profile = pick(['p', '', edge(300)]);
    if (chance(0.5)) input.script.on = chance(0.6) ? {source: 'connector', command: pick(['run x', ' sp ', edge(2000)])} : {source: 'task', id: 't'};
    const chat = pick([undefined, {kind: 'new'}, {kind: 'same'}, {kind: 'same', sessionId: pick(['s1', 'abcdefghij', edge(8)])}]);
    if (chat) input.chat = chat;
  } else if (kind === 'local') {
    input.local = {command: chance(0.3) ? edge(2000) : text() || 'c', ...(chance(0.6) ? {timeoutSeconds: pick([0, 1, 60, 86400, 9007199254740991])} : {})};
  } else {
    input.engine = pick(['codex', 'claude', edge(300)]);
    input.model = pick(['', 'gpt', edge(300)]);
    if (chance(0.5)) input.effort = pick(['', 'high', edge(300)]);
    const tier = pick([undefined, undefined, 'cheap', 'mid', 'strong']);
    if (tier) input.engineAny = {tier}; else if (chance(0.1)) input.engineAny = null;
    if (chance(0.6)) input.account = pick(['', 'auto', 'me', edge(300)]);
    if (chance(0.4)) input.isolation = {kind: pick(['worktree', 'copy'])};
    if (chance(0.3)) input.precheck = {command: pick(['ls', edge(2000)])}; else if (chance(0.3)) input.precheckClear = true;
    if (chance(0.3)) input.stop = {maxRuns: 3};
    const chat = pick([undefined, {kind: 'new'}, {kind: 'none'}, {kind: 'same'}, {kind: 'same', sessionId: pick(['s1', 'abcdefghij', edge(8)])}]);
    if (chat) input.chat = chat;
  }
  if (input.chat?.kind === 'same' && chance(0.5)) input.notifyParent = chance(0.5);
  return input;
}
const caller = () => pick([undefined, {id: 's1'}, {id: 's1', temporary: true}, {id: 's2'}, {id: 's2', terminal: true}, {id: 'abcdefghij', runAs: 'x'}]);
function cardText(c) {
  const i = c.input;
  const kind = i.script ? 'Script' : i.local ? 'Local' : 'Ai';
  const sid = i.chat?.kind === 'same' ? i.chat.sessionId : undefined;
  const title = sid !== undefined && c.titles ? c.titles[sid] : undefined;
  const connector = i.script?.on?.source === 'connector' ? i.script.on.command : undefined;
  return [kind, T(i.name), T(i.projectPath), B(i.repeat.kind === 'github'), B(!!i.stop), OT(i.script?.url), OT(i.script?.profile), OT(connector),
    T(i.local?.command ?? ''), i.local?.timeoutSeconds === undefined ? '-' : String(i.local.timeoutSeconds), T(i.engine ?? ''), T(i.model ?? ''), OT(i.effort),
    i.engineAny?.tier ? i.engineAny.tier[0].toUpperCase() + i.engineAny.tier.slice(1) : '-', OT(i.account),
    i.isolation ? (i.isolation.kind === 'worktree' ? 'Worktree' : 'Copy') : '-', OT(i.precheck?.command), B(i.precheckClear === true), T(i.prompt),
    i.chat ? KINDW[i.chat.kind] : '-', OT(i.chat?.sessionId), typeof i.notifyParent === 'boolean' ? B(i.notifyParent) : '-',
    OT(str(c.args.id)), OT(str(c.args.command)), OT(title), OT(c.caller?.id), B(LAIR.sameChatUsable(c.caller, false))].join(' ');
}
const titlesFor = () => pick([undefined, {}, {s1: 'Title one'}, {s1: edge(80), abcdefghij: '😀'.repeat(41)}]);
function cardCase(input = cardInput()) {
  const args = {};
  if (chance(0.5)) args.id = pick(['abcdefghij', 'short', '', edge(8), 'a😀b😀c😀d😀', 5]);
  if (chance(0.4)) args.command = pick(['  ls -la  ', '', edge(2000), ' ' + edge(2000) + ' ']);
  const c = {input, args, titles: titlesFor(), caller: caller()};
  return make('card', c, cardText(c));
}
function linkCase() {
  const args = {};
  if (chance(0.9)) args.id = pick(['abcdefghij', 'x', '', edge(8), 5]);
  const chat = pick([undefined, null, 'same', {kind: 'new'}, {kind: 'none'}, {kind: 'same'}, {kind: 'same', sessionId: 's1'}, {kind: 'same', sessionId: ''},
    {kind: 'other', sessionId: 'abcdefghij'}, {kind: 'same', sessionId: edge(8)}, {}]);
  if (chat !== undefined) args.chat = chat;
  const c = {args, titles: titlesFor()};
  const o = chat !== null && typeof chat === 'object';
  const sid = o ? chat.sessionId : undefined;
  const title = o && sid !== undefined && c.titles ? c.titles[sid] : undefined;
  const k = o ? (chat.kind === 'new' ? 'New' : chat.kind === 'none' ? 'Off' : 'Same') : '-';
  return make('link', c, [OT(str(args.id)), k, OT(sid), OT(title)].join(' '));
}
function importCase(n = pick([0, 1, 2, 5])) {
  const cmd = () => pick([undefined, undefined, 'ls', ' x ', '', edge(2000), ' ' + edge(2000), 3, null]);
  const tasks = many(n, () => {
    if (chance(0.08)) return null;
    const t = {};
    put(t, 'name', pick(['task', '', edge(300), 4, undefined, '\n']));
    if (chance(0.7)) t.action = {command: cmd()};
    if (chance(0.6)) t.definition = {local: chance(0.5) ? {command: cmd()} : undefined, precheck: chance(0.5) ? {command: cmd()} : undefined,
      script: chance(0.5) ? {on: {source: pick(['connector', 'task']), command: cmd()}} : undefined};
    return t;
  });
  const args = chance(0.05) ? pick([{}, {bundle: {tasks: 'x'}}]) : {bundle: {tasks}};
  const list = Array.isArray(args.bundle?.tasks) ? args.bundle.tasks : undefined;
  const texts = list === undefined ? '-' : [String(list.length), ...list.map(t => {
    const s = c => (typeof c === 'string' ? T(c) : '-');
    const on = t?.definition?.script?.on;
    return [T(typeof t?.name === 'string' ? t.name : ''), s(t?.action?.command), s(t?.definition?.local?.command), s(t?.definition?.precheck?.command),
      on?.source === 'connector' ? s(on.command) : '-'].join(' ');
  })].join(' ');
  return make('import', {args}, texts);
}

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// fixed boundaries first
const okAi = (over = {}) => ({name: 'n', prompt: 'p', engine: 'codex', projectPath: '/p', ...over});
const NO = {repeatBad: false, precheck: 'none', stopBad: false, triggerBad: false, scriptLocalBad: false, localBad: false};
for (const name of NAMES) emit(checkCase(okAi({name}), false, NO));
for (const prompt of PROMPTS) emit(checkCase(okAi({prompt}), false, NO));
for (const engine of [...ENGINES, 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'copilot']) emit(checkCase(okAi({engine}), false, NO));
for (const model of MODELS) emit(checkCase(okAi({model}), false, NO));
for (const projectPath of PATHS) emit(checkCase(okAi({projectPath}), false, NO));
for (const engineAny of ANYS) for (const account of ACCOUNTS) for (const editing of [false, true]) emit(checkCase(okAi({engineAny, account}), editing, NO));
for (const engineAny of ANYS.slice(3, 6)) for (const extra of [{script: {}}, {local: {command: 'c'}}, {repeat: {kind: 'every'}}, {local: null}, {script: null}])
  emit(checkCase(okAi({engineAny, account: 'auto', ...extra}), false, NO));
for (const startFallback of [true, false, null, 'x', 0]) emit(checkCase(okAi({startFallback}), false, NO));
for (const chat of CHATS) for (const notifyParent of NOTIFY.slice(1)) for (const engineAny of [undefined, {tier: 'mid'}])
  emit(checkCase(okAi({chat, notifyParent, engineAny, account: 'auto'}), false, NO));
for (const url of [...URLS, undefined, 5]) for (const profile of [...PROFILES, undefined]) emit(checkCase(okAi({script: {url, profile}}), false, NO));
for (const chat of CHATS) for (const notifyParent of [undefined, true]) {
  emit(checkCase(okAi({script: {}, chat, notifyParent}), false, NO));
  emit(checkCase(okAi({local: {command: 'c'}, chat, notifyParent}), false, NO));
}
for (const precheck of [undefined, null, {command: 'x'}]) for (const precheckClear of [undefined, true, false, 'x']) for (const pf of ['none', 'set'])
  emit(checkCase(okAi({precheck, precheckClear}), false, {...NO, precheck: pf}));
for (const isolation of [undefined, {kind: 'worktree'}, {kind: 'copy'}, {kind: 'x'}, 'copy', null]) emit(checkCase(okAi({isolation}), false, NO));
for (const k of Object.keys(NO).filter(k => k !== 'precheck')) for (const kind of ['ai', 'script', 'local']) {
  const v = kind === 'ai' ? okAi() : kind === 'script' ? okAi({script: {on: {source: 'task'}}}) : okAi({local: {command: 'c'}});
  emit(checkCase(v, false, {...NO, [k]: true}));
}
for (const v of [null, undefined, 'x', [], 5]) emit(checkCase(v, false, NO));
// two host verdicts at once: Lair order decides which rule reports
emit(checkCase(okAi({script: {on: {source: 'task'}}}), false, {...NO, triggerBad: true, scriptLocalBad: true}));
emit(checkCase(okAi(), false, {...NO, repeatBad: true, precheck: 'bad'}));
for (const engineAny of [undefined, null, {tier: 'cheap'}]) for (const account of [undefined, 'auto', 'me']) for (const chat of [undefined, {kind: 'same'}, {kind: 'new'}])
  for (const ex of [undefined, {engineAny: {tier: 'mid'}, account: 'auto', chat: {kind: 'same'}}, {engineAny: {tier: 'mid'}, account: 'me'}, {account: 'auto', chat: {kind: 'same'}}])
    for (const editing of [false, true]) emit(saveCase(okAi({engineAny, account, chat}), editing, NO, ex));
for (const kind of ['script', 'local']) emit(saveCase(okAi(kind === 'script' ? {script: {}} : {local: {command: 'c'}}), true, NO, {engineAny: {tier: 'mid'}, account: 'me'}));
for (const n of [298, 299, 300, 301]) for (const tail of ['', ...ASTRAL]) {
  const input = {name: 'a'.repeat(n - tail.length) + tail + 'zz', prompt: 'p', repeat: {kind: 'daily'}, projectPath: '/p', engine: 'codex', model: ''};
  emit(cardCase(input));
}
for (const kind of ['new', 'none', 'same']) for (const sid of [undefined, 's1', 'abcdefg😀z']) for (const id of [undefined, 'abcdefghij']) {
  const chat = kind === 'same' && sid !== undefined ? {kind, sessionId: sid} : {kind};
  const c = {input: {name: 'n', prompt: 'p', repeat: {kind: 'github'}, projectPath: '/p', engine: 'codex', model: '', chat}, args: id ? {id} : {}, titles: {s1: 'T'}, caller: {id: 's1'}};
  emit(make('card', c, cardText(c)));
  const s = {input: {name: 'n', prompt: 'p', repeat: {kind: 'daily'}, projectPath: '/p', script: {}, ...(kind === 'none' ? {} : {chat})}, args: id ? {id} : {}, titles: undefined,
    caller: pick([{id: 's1'}, {id: 's2', temporary: true}])};
  emit(make('card', s, cardText(s)));
}
for (let i = 0; i < 30; i++) emit(linkCase());
for (const n of [0, 1, 3]) emit(importCase(n));
const kinds = [[0.40, () => checkCase()], [0.60, () => saveCase()], [0.85, () => cardCase()], [0.93, linkCase], [1.01, () => importCase()]];
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  emit(kinds.find(([p]) => r < p)[1]());
}
process.stdout.write(rows.join('\n') + '\n');
