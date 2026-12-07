// Lair 0e7fe6e4b. Runs the exact source lines of src/backend/attention.ts (quietAutoResults, promptLine, clippedKey,
// delegationRequest, endedDetailI18n, the notice key tables, noticeTextI18n, attentionOf) without loading the services.
// Usage: node judge.mjs <cases|perf> <lair copy dir or ''> <seed> <random count>
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '0e7fe6e4b';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 300);
const FILE = 'src/backend/attention.ts';
const SHA = 'b2963b3dc9a85968469c8355535a63bd29745a202ae2d63f532d4642223b2dbd';
const text = copy
  ? readFileSync(posix.join(copy, FILE), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${FILE}`], { encoding: 'utf8', maxBuffer: 1 << 26 });
if (createHash('sha256').update(text).digest('hex') !== SHA) throw Error(`Expected ${FILE} at ${commit}`);
const lines = text.split('\n');
function cut(first, last, starts) {
  const block = lines.slice(first - 1, last).join('\n');
  if (!block.trimStart().startsWith(starts)) throw Error(`Lair ${commit} ${FILE} cut changed at ${first}`);
  return block.replace(/^export /gm, '');
}
const lair = {
  quiet: cut(20, 51, 'export function quietAutoResults'),
  rest: cut(64, 284, 'function promptLine'),
};

// Host callees the piece does not own (not ported): the app-text tables, firstLine, livePending, openWaits, writeApplyWaiting,
// appActionHumanName, autoOrigin, syncConflictAttention. Each answers from marker fields the cases put on the fake data.
const fake = `
  const wire = (key, args) => args === undefined ? { key } : { key, args };
  const wireKo = text => 'ko:' + text.key;
  const firstLine = (text) => String(text ?? '').split('\\n').map(item => item.trim()).find(Boolean) ?? '';
  const asyncReplyDisplay = text => text;
  const appActionHumanName = (action, language) => action === 'named' ? 'H' : undefined;
  const livePending = session => session.pending;
  const openWaits = () => hostWaits;
  const writeApplyWaiting = item => item.apply;
  const autoOrigin = turn => turn.origin;
  const syncConflictAttention = (session, items) => items;
  const RUNNING = new Set(['running', 'waiting-approval', 'stopping']);
  let hostWaits = [];
`;
const { quietAutoResults, noticeTextI18n, attentionOf, clippedKey, setWaits } = eval(stripTypeScriptTypes(`
  ${fake}
  ${lair.quiet}
  ${lair.rest}
  ({ quietAutoResults, noticeTextI18n, attentionOf, clippedKey, setWaits: waits => { hostWaits = waits; } })
`));

// ---- packet writers (the harness reads the same words) ----
const hex = v => Buffer.from(v).toString('hex');
const str = v => 'x' + hex(v);
const opt = v => v == null ? '-' : 'x' + hex(v);
const optInt = v => v == null ? '-' : String(v);
const flag = v => v ? 1 : 0;
const stamp = v => v === 'a' || v === 'b' ? v : String(v);
const cases = [];
function emit(name, fields, answer) { cases.push({ name, packet: [name, ...fields].join(' '), answer, kd: '' }); }
const iso = ms => ms == null ? 'bad' : new Date(ms).toISOString();
const T0 = 1700000000000;


// ---- deterministic random ----
let state = seed >>> 0;
function rnd() { state = (state + 0x6D2B79F5) >>> 0; let t = state; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }
const pick = n => Math.floor(rnd() * n);
const one = list => list[pick(list.length)];
const chance = p => rnd() < p;
const many = (max, make) => Array.from({ length: pick(max + 1) }, make);

// ---- quiet ----
// items: {kind, session, mode: 'ok'|'noid'|'nosession'|'noturn', origin 0..2}; sessions: {id, scheduleId ('' = not scheduled), created}
const AKINDS = ['result', 'plan', 'failed', 'unknown', 'held', 'approval', 'question', 'delegation', 'checks', 'budget', 'browser-wait', 'schedule', 'sync'];
const ORIGINS = ['other', 'delivery', 'schedule'];
function quietCase(items, sessions, name = 'quiet') {
  const map = new Map();
  for (const s of sessions) map.set(s.id, { createdAt: iso(s.created), scheduled: s.scheduleId === '' ? undefined : { scheduleId: s.scheduleId }, turns: [{ id: 'first', origin: 'other' }] });
  const found = [];
  const input = items.map((it, i) => {
    const object = { kind: AKINDS[it.kind], sessionId: it.mode === 'nosession' ? 'ghost' : it.session, key: 'k' + i };
    const session = map.get(object.sessionId);
    let turnFound = false;
    if (it.mode === 'ok') { session.turns.push({ id: 't' + i, origin: ORIGINS[it.origin] }); object.turnId = 't' + i; turnFound = true; }
    else if (it.mode === 'noturn') object.turnId = 'zz';
    else if (it.mode === 'nosession') object.turnId = 'zz';
    found.push(turnFound);
    return object;
  });
  const kept = quietAutoResults(input, map).map(item => input.indexOf(item));
  const scheduleOf = id => (sessions.find(s => s.id === id) ?? { scheduleId: '' }).scheduleId;
  emit(name, [items.length, ...items.flatMap((it, i) => [it.kind, str(it.mode === 'nosession' ? 'ghost' : it.session), flag(found[i]), it.origin, str(it.mode === 'ok' ? scheduleOf(it.session) : '')]),
    sessions.length, ...sessions.flatMap(s => [str(s.id), str(s.scheduleId), optInt(s.created)])], kept.join(','));
}

// ---- notice keys ----
const TITLE = ['result', 'plan', 'failed', 'unknown', 'held', 'approval', 'question', 'delegation', 'checks', 'budget'];
const BODY_KEYS = ['wireWork.attention.finishedNotice', 'wireWork.attention.failedNotice', 'wireWork.attention.heldNotice', 'wireWork.attention.approvalNotice',
  'wireWork.attention.questionNotice', 'wireWork.attention.elicitationNotice', 'wireWork.attention.mcpApproval'];
const BODY_NAMES = ['finished', 'failed', 'held', 'approval', 'question', 'elicitation', 'mcpApproval'];
function noticeCase(kind, planPending, bodyKey) {
  const event = { kind: AKINDS[kind], planPending, bodyI18n: bodyKey == null ? undefined : { key: bodyKey } };
  const got = noticeTextI18n('title', event);
  const answer = got.titleI18n
    ? 'T' + TITLE.indexOf(got.titleI18n.key.split('.').pop()) + ',D' + BODY_NAMES.indexOf(got.detailI18n.key.split('.').pop()) : '-';
  emit('notice', [kind, flag(planPending), opt(bodyKey)], answer);
}

// ---- clip ----
function clipCase(value, name = 'clip') {
  const key = { key: 'k', args: { a: value } };
  const got = clippedKey(key);
  emit(name, [str(value)], got === key ? '-' : 'x' + hex(got.args.a));
}

// ---- one chat through attentionOf ----
// Marker texts: the cases put 'P' (prompt), 'D' (deliverable), 'T' (task), 'A' (attachment name), 'C' (command), 'N' (target name), 'O' (browser
// origin), 'TT' (app title), 'Q' (question), 'Rp' (reply), 'Er' (error), 'PL' (plan line), 'HR' (held reason), 'H' (queue text) on the fake data;
// every text the host owns comes back as one of them, and the signature maps it to the source enum the entry returns.
const KINDS_ROW = ['Checks', 'TerminalAsk', 'TerminalDone', 'Elicitation', 'Question', 'Approval', 'EndedResult', 'EndedUnknown', 'EndedFailed',
  'DelegationApproval', 'DelegationApply', 'RestartFailed', 'Plan', 'Budget', 'Held', 'BrowserWait'];
const REQ = ['NoReq', 'Prompt', 'AttachmentName', 'Delivery', 'AttachmentsOnly', 'Task', 'DefaultTask', 'Deliverable', 'Terminal'];
const DETAIL = ['Checks', 'TerminalAsking', 'TerminalDone', 'Elicitation', 'Question', 'QuestionFallback', 'BrowserOrigin', 'BrowserHandoff', 'BrowserActionName',
  'BrowserActionOrigin', 'BrowserActionEmpty', 'AppActionTitle', 'AppActionFallback', 'Command', 'FileChangeFallback', 'RunCommandFallback', 'EndedLine',
  'NoReplyFallback', 'UnknownFallback', 'FailedFallback', 'DelegationApproval', 'ApplyWaiting', 'RestartFailed', 'PlanLine', 'PlanFallback', 'BudgetHalted',
  'HeldReason', 'HeldDefault', 'BrowserWaitHandoff', 'BrowserWaitTakeover'];
const I18N = ['NoKey', 'ChecksFailed', 'ElicitationRow', 'ElicitationRowEmpty', 'QuestionFallback', 'BrowserAction', 'CommandI18n', 'BrowserOrigin', 'BrowserHandoff',
  'AppAction', 'FileChange', 'RunCommand', 'NoReply', 'ErrorKeyClipped', 'ProgressUnknown', 'ProgressFailed', 'DelegationApprovalCommand', 'ApplyWaiting',
  'RestartFailed', 'RestartFailedUnknown', 'PlanWaiting', 'BudgetHalted', 'HeldReason', 'HeldDefault', 'BrowserWait', 'BrowserWaitTakeover'];
const idx = (list, name) => { const at = list.indexOf(name); if (at < 0) throw Error('unmapped ' + name); return at; };
// Rows whose request is promptLine(last.prompt): the entry always answers Prompt (the host reads the empty line itself).
const PROMPT_ROWS = new Set(['Elicitation', 'Question', 'Approval', 'RestartFailed', 'Plan', 'BrowserWait']);

function requestOf(kind, item) {
  const r = item.request;
  if (PROMPT_ROWS.has(kind)) { if (r !== 'P' && r !== '') throw Error('request ' + r); return 'Prompt'; }
  if (r === undefined || r === '') return 'NoReq';
  if (r === 'P' || r === 'H') return 'Prompt';
  if (r === 'A') return 'AttachmentName';
  if (r === 'T') return 'Task';
  if (r === 'D') return 'Deliverable';
  if (r === 'TP') return 'Terminal';
  if (r === '위임') return 'DefaultTask';
  if (r === '(첨부만)') return 'AttachmentsOnly';
  if (r.startsWith('위임 결과 ')) return 'Delivery';
  throw Error('request ' + r);
}
function detailOf(item) {
  const d = item.detail;
  const table = { '터미널에서 승인을 기다려.': 'TerminalAsking', '터미널에서 턴이 끝났어.': 'TerminalDone', Q: 'Question', 질문: 'QuestionFallback',
    N: 'BrowserActionName', O: 'BrowserActionOrigin', TT: 'AppActionTitle', '앱 동작': 'AppActionFallback', C: 'Command', '파일 변경': 'FileChangeFallback',
    '명령 실행': 'RunCommandFallback', Rp: 'EndedLine', Er: 'EndedLine', '답 없이 끝났어.': 'NoReplyFallback', '실행 결과를 확인하지 못했어.': 'UnknownFallback',
    '실행에 실패했어.': 'FailedFallback', 'ko:wireWork.attention.delegationApplyWaiting': 'ApplyWaiting', 'ko:budget.attention.halted': 'BudgetHalted',
    PL: 'PlanLine', '계획 승인을 기다려.': 'PlanFallback', HR: 'HeldReason', '멈춰 뒀어.': 'HeldDefault', '넘겨받은 브라우저 탭을 돌려주길 기다려': 'BrowserWaitTakeover' };
  if (d === '') return 'BrowserActionEmpty';
  if (table[d]) return table[d];
  if (d.startsWith('검사 실패')) return 'Checks';
  if (d.startsWith('도구 ')) return 'Elicitation';
  if (d.startsWith('바깥 주소 열기')) return 'BrowserOrigin';
  if (d.startsWith('브라우저 넘겨받기')) return 'BrowserHandoff';
  if (d.startsWith('AT · ')) return 'DelegationApproval';
  if (d.startsWith('자동 새로 시작을 하지 못했어')) return 'RestartFailed';
  if (d.startsWith('브라우저 탭을 돌려주길')) return 'BrowserWaitHandoff';
  throw Error('detail ' + d);
}
const I18N_BY_KEY = { 'wireWork.attention.checksFailed': 'ChecksFailed', 'wireWork.attention.elicitationRow': 'ElicitationRow',
  'wireWork.attention.elicitationRowEmpty': 'ElicitationRowEmpty', 'wireWork.attention.questionFallback': 'QuestionFallback', 'wireWork.attention.browserAction': 'BrowserAction',
  CI: 'CommandI18n', 'wireWork.attention.browserOrigin': 'BrowserOrigin', 'wireWork.attention.browserHandoff': 'BrowserHandoff', 'wireWork.attention.appAction': 'AppAction',
  'wireWork.attention.fileChange': 'FileChange', 'wireWork.attention.runCommand': 'RunCommand', 'wireWork.attention.noReply': 'NoReply', EK: 'ErrorKeyClipped',
  'wireWork.progress.unknown': 'ProgressUnknown', 'wireWork.progress.failed': 'ProgressFailed', 'wireWork.attention.delegationApprovalCommand': 'DelegationApprovalCommand',
  'wireWork.attention.delegationApplyWaiting': 'ApplyWaiting', 'wireWork.attention.restartFailed': 'RestartFailed', 'wireWork.attention.restartFailedUnknown': 'RestartFailedUnknown',
  'wireWork.attention.planWaiting': 'PlanWaiting', 'budget.attention.halted': 'BudgetHalted', HK: 'HeldReason', 'wireWork.held.default': 'HeldDefault',
  'wireWork.attention.browserWait': 'BrowserWait', 'wireWork.attention.browserWaitTakeover': 'BrowserWaitTakeover' };
function signature(item) {
  const colon = item.key.indexOf(':');
  const prefix = item.key.slice(0, colon), rest = item.key.slice(colon + 1);
  let kind, index = 0;
  if (prefix === 'checks') { kind = 'Checks'; index = Number(rest); }
  else if (prefix === 'terminal-ask') kind = 'TerminalAsk';
  else if (prefix === 'terminal-done') kind = 'TerminalDone';
  else if (prefix === 'question') kind = item.detail.startsWith('도구 ') ? 'Elicitation' : 'Question';
  else if (prefix === 'approval') kind = 'Approval';
  else if (prefix === 'result') kind = 'EndedResult';
  else if (prefix === 'unknown') kind = 'EndedUnknown';
  else if (prefix === 'failed') kind = 'EndedFailed';
  else if (prefix === 'delegation-approval') { kind = 'DelegationApproval'; index = Number(rest.slice(1)); }
  else if (prefix === 'delegation-apply') { kind = 'DelegationApply'; index = Number(rest.slice(1)); }
  else if (prefix === 'restart-failed') { kind = 'RestartFailed'; index = Number(rest.slice(1)); }
  else if (prefix === 'plan') { kind = 'Plan'; index = Number(rest.slice(2)); }
  else if (prefix === 'budget') kind = 'Budget';
  else if (prefix === 'held') { kind = 'Held'; index = Number(item.queueItemId.slice(1)); }
  else if (prefix === 'browser-wait') { kind = 'BrowserWait'; index = Number(rest.slice(1)); }
  else throw Error('key ' + item.key);
  const i18n = item.detailI18n === undefined ? 'NoKey' : I18N_BY_KEY[item.detailI18n.key];
  if (!i18n) throw Error('i18n ' + item.detailI18n.key);
  const count = kind === 'Held' ? item.count : kind === 'DelegationApply' ? Number(item.detailI18n.args.count) : 0;
  const whole = kind === 'Approval' && item.approval !== undefined ? 1 : 0;
  return [idx(KINDS_ROW, kind), index, idx(REQ, requestOf(kind, item)), idx(DETAIL, detailOf(item)), idx(I18N, i18n), count, whole].join(',');
}

const APR = ['command', 'file-change', 'browser-origin', 'browser-handoff', 'browser-action', 'app-action', 'mcp-tool', 'elicitation', 'question'];
const STATUS = ['completed', 'unknown', 'interrupted', 'failed'];
const CSTAT = ['completed', 'failed', 'other'];
const APR_FLAGS = ['whole', 'line', 'i18n', 'name', 'origin', 'title', 'hasApp', 'plan', 'human', 'message', 'question'];
const COMP_FLAGS = a => [flag(a.summary), a.status, a.restart, str(a.after), flag(a.hasAfter), optInt(a.created), optInt(a.completed), flag(a.completedBad), flag(a.errorLine), flag(a.errorI18n)];
const QUEUE_FLAGS = q => [flag(q.held), str(q.budgetId), flag(q.hasBudget), flag(q.line), flag(q.delivery), flag(q.reason)];
function approvalOf(a, commandText, reasonText) {
  const approval = { id: 'ap', attemptId: 'at', kind: APR[a.kind], createdAt: 'now', cwd: '/', reason: reasonText ?? (a.whole ? 'R' : ' '.repeat(1001)),
    command: commandText ?? (a.line ? 'C' : ''), origin: 'AO', url: 'u', tabId: 1 };
  if (a.i18n) approval.commandI18n = { key: 'CI' };
  if (a.kind === 4) approval.browserAction = { target: a.name ? { name: 'N' } : undefined, origin: a.origin ? 'O' : '' };
  if (a.kind === 5 && a.hasApp) approval.appAction = { action: a.plan ? 'plan' : a.human ? 'named' : 'plain', title: a.title ? 'TT' : '' };
  if (a.kind === 7) approval.elicitation = { serverName: 'srv', message: a.message ? 'M' : '' };
  if (a.kind === 8) approval.questions = [{ question: a.question ? 'Q' : '' }];
  return approval;
}
const stampTime = v => v === 'a' ? undefined : v === 'b' ? 'bad' : iso(v);
function rowsOf(c) {
  const turns = c.plans.map((p, i) => ({ id: 'tp' + i, prompt: 'P', status: 'completed', plan: { status: p.pending ? 'pending' : 'done', text: p.line ? 'PL' : '', createdAt: 'pt' } }));
  const last = c.lastId == null ? undefined : { id: c.lastId, prompt: c.lastPrompt ? 'P' : '', status: c.lastRunning ? 'running' : 'completed' };
  if (last) turns.push(last);
  const ended = c.ended == null ? undefined : { id: 'te', status: STATUS[c.ended.status], interruption: c.ended.appExit ? 'app-exit' : undefined,
    completedAt: iso(c.ended.at), prompt: c.ended.prompt ? 'P' : '', attachments: c.ended.attachment ? [{ name: 'A' }] : undefined,
    reply: c.ended.line ? 'Rp' : '', error: c.ended.line ? 'Er' : '', errorI18n: c.ended.errorI18n ? { key: 'EK' } : undefined,
    delivery: c.ended.delivery ? { delegationIds: ['x', 'y'] } : undefined };
  const session = {
    id: 'S', title: ' Title ', updatedAt: 'upd', seenAt: stampTime(c.seen), turns,
    terminal: c.term == null ? undefined : { state: c.term.asking ? 'asking' : 'idle', stateAt: 'sa', lastPrompt: 'TP', doneAt: stampTime(c.term.done) },
    delegations: c.dels.map((d, i) => ({ id: 'd' + i, task: d.task ? 'T' : '', turnId: 'tt', apply: d.apply, pendingAnswer: d.pending, completedAt: d.doneOk ? iso(d.done) : 'bad', createdAt: 'bad' })),
    compactions: c.comps.map((k, i) => ({ id: 'c' + i, kind: k.summary ? 'summary' : 'other', status: CSTAT[k.status],
      restart: k.restart === 2 ? { auto: true } : k.restart === 1 ? { auto: false } : undefined, afterTurnId: k.hasAfter ? k.after : undefined,
      createdAt: iso(k.created), completedAt: k.completedBad ? 'bad' : k.completed == null ? undefined : iso(k.completed),
      error: k.errorLine ? 'E' : '', errorI18n: k.errorI18n ? { key: 'EK' } : undefined })),
    budget: c.budget == null ? undefined : { state: 'halted', id: c.budget, card: { deliverable: c.budgetDeliverable ? 'D' : '' } },
    queue: c.queue.map((q, i) => ({ id: 'q' + i, state: q.held ? 'held' : 'pending', budget: q.hasBudget ? { budgetId: q.budgetId } : undefined,
      text: q.line ? 'H' : '', delivery: q.delivery ? ['x', 'y'] : undefined, heldReason: q.reason ? 'HR' : undefined, heldReasonI18n: q.reason ? { key: 'HK' } : undefined, createdAt: 'qc' })),
    pending: { last, approval: c.approval == null ? undefined : approvalOf(c.approval) },
  };
  setWaits(c.waits.map((w, i) => ({ id: 'w' + i, kind: w.handoff ? 'handoff' : 'takeover', reason: 'rs', at: 'wa' })));
  const deps = {
    githubCheckEvents: () => Array.from({ length: c.checks }, (_, i) => ({ id: String(i), record: { number: 1, title: 't', folder: 'f' } })),
    delegationPending: id => session.delegations.find(d => d.id === id).pendingAnswer ? { command: 'cmd', at: 'dp' } : undefined,
    latestEnded: () => ended, delegationApprovalText: 'AT',
  };
  return attentionOf(session, deps).map(signature);
}
const rowWords = c => [
  c.term == null ? '-' : ['t', flag(c.term.asking), stamp(c.term.done)].join(' '),
  c.checks, stamp(c.seen), opt(c.lastId), flag(c.lastPrompt), flag(c.lastRunning),
  c.approval == null ? '-' : ['p', c.approval.kind, ...APR_FLAGS.map(k => flag(c.approval[k]))].join(' '),
  c.ended == null ? '-' : ['e', c.ended.status, flag(c.ended.appExit), optInt(c.ended.at), ...['line', 'prompt', 'attachment', 'delivery', 'errorI18n'].map(k => flag(c.ended[k]))].join(' '),
  c.dels.length, ...c.dels.map(d => [flag(d.pending), flag(d.task), d.apply, d.done, flag(d.doneOk)].join(' ')),
  c.comps.length, ...c.comps.map(k => COMP_FLAGS(k).join(' ')),
  c.plans.length, ...c.plans.map(p => [flag(p.pending), flag(p.line)].join(' ')),
  opt(c.budget), flag(c.budgetDeliverable),
  c.queue.length, ...c.queue.map(q => QUEUE_FLAGS(q).join(' ')),
  c.waits.length, ...c.waits.map(w => flag(w.handoff)),
];
const blank = () => ({ term: null, checks: 0, seen: 'a', lastId: null, lastPrompt: false, lastRunning: false, approval: null, ended: null, dels: [], comps: [], plans: [],
  budget: null, budgetDeliverable: false, queue: [], waits: [] });
function rowsCase(c, name = 'rows') { emit(name, rowWords(c), rowsOf(c).join(';')); }
// flags the host could not set (a title without an app action) are normalised the way the host would
const fixApproval = a => ({ ...a, title: a.kind === 5 && a.hasApp && a.title });
const aprDefault = (kind, extra = {}) => fixApproval({ kind, whole: true, line: false, i18n: false, name: false, origin: false, title: false, hasApp: false, plan: false, human: false, message: false, question: false, ...extra });
const endedDefault = (status, extra = {}) => ({ status, appExit: false, at: T0 + 5000, line: false, prompt: false, attachment: false, delivery: false, errorI18n: false, ...extra });
const delDefault = (extra = {}) => ({ pending: false, task: false, apply: 0, done: T0, doneOk: true, ...extra });
const compDefault = (extra = {}) => ({ summary: true, status: 1, restart: 2, after: 'L', hasAfter: true, created: T0, completed: null, completedBad: false, errorLine: false, errorI18n: false, ...extra });
const queueDefault = (extra = {}) => ({ held: true, budgetId: '', hasBudget: false, line: false, delivery: false, reason: false, ...extra });

function endedCase(status, appExit, at, seen) {
  const rows = rowsOf({ ...blank(), seen, ended: endedDefault(status, { appExit, at }) });
  emit('ended', [status, flag(appExit), optInt(at), stamp(seen)], rows.length ? String(Number(rows[0].split(',')[0]) - 6) : '-');
}
function wholeCase(command, reason) {
  const a = aprDefault(0, { line: true });
  const session = { id: 'S', title: 't', updatedAt: 'u', seenAt: undefined, turns: [], pending: { last: { id: 'L', prompt: 'P', status: 'completed' }, approval: approvalOf(a, command, reason) } };
  setWaits([]);
  const got = attentionOf(session, { githubCheckEvents: () => [], delegationPending: () => undefined, latestEnded: () => undefined, delegationApprovalText: 'AT' });
  emit('whole', [str(command), str(reason)], got[0].approval !== undefined ? '1' : '0');
}
function adetailCase(a) {
  const rows = rowsOf({ ...blank(), lastId: 'L', approval: a });
  const parts = rows[0].split(',');
  emit('adetail', [a.kind, ...APR_FLAGS.map(k => flag(a[k]))], parts[3] + ',' + parts[4]);
}
function failedCase(comps, lastId) {
  const rows = rowsOf({ ...blank(), lastId, comps });
  const row = rows.find(r => r.split(',')[0] === '11');
  emit('failed', [comps.length, ...comps.map(k => COMP_FLAGS(k).join(' ')), opt(lastId)], row ? row.split(',')[1] : '-');
}
function heldCase(queue, budget) {
  const rows = rowsOf({ ...blank(), queue, budget });
  const row = rows.find(r => r.split(',')[0] === '14');
  emit('held', [queue.length, ...queue.map(q => QUEUE_FLAGS(q).join(' ')), opt(budget)], row ? row.split(',')[1] + ',' + row.split(',')[5] : '-,0');
}

const randomStamp = () => one(['a', 'b', T0 - 5000, T0, T0 + 5000]);
const randomTime = () => one([null, T0 - 1000, T0, T0 + 1000, T0 + 9000]);
const randomApproval = () => fixApproval({ kind: pick(9), whole: chance(0.7), line: chance(0.5), i18n: chance(0.4), name: chance(0.5), origin: chance(0.5), title: chance(0.5),
  hasApp: chance(0.7), plan: chance(0.3), human: chance(0.5), message: chance(0.5), question: chance(0.5) });
const randomComp = () => ({ summary: chance(0.8), status: one([0, 1, 1, 1, 2]), restart: one([0, 1, 2, 2, 2]), after: one(['L', 'L', 'M', '']), hasAfter: chance(0.85),
  created: randomTime(), completed: chance(0.5) ? null : randomTime(), completedBad: chance(0.1), errorLine: chance(0.5), errorI18n: chance(0.4) });
const randomQueue = () => ({ held: chance(0.7), budgetId: one(['', 'B1', 'B2']), hasBudget: chance(0.5), line: chance(0.5), delivery: chance(0.5), reason: chance(0.5) });
function randomChat() {
  const c = {
    term: chance(0.12) ? { asking: chance(0.5), done: randomStamp() } : null,
    checks: chance(0.2) ? 1 + pick(3) : 0, seen: randomStamp(), lastId: chance(0.8) ? one(['L', 'M']) : null, lastPrompt: false, lastRunning: chance(0.3),
    approval: chance(0.5) ? randomApproval() : null,
    ended: chance(0.6) ? { status: pick(4), appExit: chance(0.4), at: randomTime(), line: chance(0.5), prompt: chance(0.5), attachment: chance(0.5), delivery: chance(0.5), errorI18n: chance(0.5) } : null,
    dels: many(3, () => ({ pending: chance(0.4), task: chance(0.5), apply: one([0, 0, 1, 2, 5]), done: one([T0 - 1000, T0, T0 + 1000]), doneOk: chance(0.85) })),
    comps: many(4, randomComp), plans: many(3, () => ({ pending: chance(0.7), line: chance(0.5) })),
    budget: chance(0.3) ? one(['B1', 'B2', '']) : null, budgetDeliverable: chance(0.5), queue: many(4, randomQueue), waits: many(3, () => ({ handoff: chance(0.5) })),
  };
  c.lastPrompt = c.lastId != null && chance(0.7);
  return c;
}
const tiny = n => Array.from({ length: n }, (_, i) => i);

function allCases() {
  // quiet: every kind / mode / origin on one session, then schedules
  for (const kind of [0, 2, 8]) for (const mode of ['ok', 'noid', 'nosession', 'noturn']) for (const origin of [0, 1, 2]) for (const sched of ['', 'S1']) {
    quietCase([{ kind, session: 's', mode, origin }], [{ id: 's', scheduleId: sched, created: T0 }]);
  }
  quietCase([], []);
  const rs = (session, origin = 2, kind = 0) => ({ kind, session, mode: 'ok', origin });
  // newest round per schedule id; NaN times never win and never lose their slot; ties keep the first
  for (const times of [[T0, T0 + 1, T0 + 2], [T0 + 2, T0 + 1, T0], [T0, T0, T0], [null, T0, T0 + 1], [T0, null, T0 + 1], [T0 + 1, T0, null], [null, null, null], [T0, T0 + 1, null]]) {
    const ids = ['a', 'b', 'c'];
    quietCase(ids.map(id => rs(id)), ids.map((id, i) => ({ id, scheduleId: 'S', created: times[i] })));
    quietCase(ids.map(id => rs(id)), ids.map((id, i) => ({ id, scheduleId: i === 1 ? 'T' : 'S', created: times[i] })));
    quietCase([rs('a'), rs('b', 1), rs('c', 0, 1)], ids.map((id, i) => ({ id, scheduleId: 'S', created: times[i] })));
  }
  quietCase([rs('a'), rs('a')], [{ id: 'a', scheduleId: 'S', created: T0 }, { id: 'z', scheduleId: 'S', created: T0 - 5 }]);
  quietCase([rs('a'), rs('z')], [{ id: 'a', scheduleId: 'S', created: T0 }, { id: 'z', scheduleId: 'S', created: T0 - 5 }]);
  quietCase([rs('a', 1), rs('a', 1, 4), rs('b', 0)], [{ id: 'a', scheduleId: '', created: T0 }, { id: 'b', scheduleId: '', created: T0 }]);
  for (let i = 0; i < count; i++) {
    const sessions = many(6, (_, k) => k).map((_, k) => ({ id: 's' + k, scheduleId: one(['', 'S1', 'S2', 'S1']), created: randomTime() }));
    if (!sessions.length) sessions.push({ id: 's0', scheduleId: 'S1', created: T0 });
    quietCase(many(8, () => ({ kind: one([0, 0, 0, 0, 2, 8]), session: one(sessions).id, mode: one(['ok', 'ok', 'ok', 'noid', 'nosession', 'noturn']), origin: one([0, 1, 2, 2]) })), sessions);
  }
  // notice keys
  for (let kind = 0; kind < 13; kind++) for (const plan of [false, true]) for (const key of [null, ...BODY_KEYS, 'wireWork.attention.other', '']) noticeCase(kind, plan, key);
  // clip: 200-unit boundary, surrogate pairs at 199 / 200, empty, args that are not long
  const unit = (ch, n) => ch.repeat(n);
  for (const value of ['', 'a', unit('a', 199), unit('a', 200), unit('a', 201), unit('a', 5000), unit('가', 200), unit('가', 201), unit('😀', 100), unit('😀', 101),
    unit('a', 199) + '😀', unit('a', 198) + '😀', unit('a', 200) + '😀', unit('a', 198) + '😀' + 'b', unit('a', 197) + '😀😀', unit('é', 200) + 'x', unit('😀', 8192),
    unit('a', 199) + '가' + 'b', unit('a', 197) + '가😀']) clipCase(value);
  for (let i = 0; i < count; i++) clipCase(Array.from({ length: pick(300) }, () => one(['a', 'é', '가', '😀', 'ab'])).join(''));
  // ended
  for (const status of [0, 1, 2, 3]) for (const appExit of [false, true]) for (const at of [null, T0 - 1000, T0, T0 + 1000]) for (const seen of ['a', 'b', T0]) endedCase(status, appExit, at, seen);
  // whole approval card: command up to 2000 and reason up to 1000 UTF-16 units
  for (const [cmd, why] of [['', ''], ['c', 'r'], ['a'.repeat(2000), ''], ['a'.repeat(2001), ''], ['', 'a'.repeat(1000)], ['', 'a'.repeat(1001)], ['a'.repeat(2000), 'a'.repeat(1000)],
    ['a'.repeat(2000), 'a'.repeat(1001)], ['😀'.repeat(1000), ''], ['😀'.repeat(1001), ''], ['a'.repeat(1999) + '😀', ''], ['', '😀'.repeat(500)], ['', '😀'.repeat(501)],
    ['', 'a'.repeat(999) + '😀'], ['가'.repeat(2000), '가'.repeat(1000)], ['가'.repeat(2001), '']]) wholeCase(cmd, why);
  for (let i = 0; i < count; i++) wholeCase(one(['', 'a', '😀', '가']).repeat(pick(2200)), one(['', 'a', '😀', '가']).repeat(pick(1100)));
  // approval detail through every kind and flag
  // kinds 7 / 8 (elicitation, question) never reach the approval detail text; the chats below cover their rows
  for (let kind = 0; kind < 7; kind++) for (let mask = 0; mask < 1024; mask++) {
    adetailCase(fixApproval({ kind, whole: true, line: !!(mask & 1), i18n: !!(mask & 2), name: !!(mask & 4), origin: !!(mask & 8), title: !!(mask & 16), hasApp: !!(mask & 32),
      plan: !!(mask & 64), human: !!(mask & 128), message: !!(mask & 256), question: !!(mask & 512) }));
  }
  adetailCase(aprDefault(0)); adetailCase(aprDefault(0, { whole: false }));
  // failed restart: the newest failing auto summary of the last turn, superseded by a later completed restart
  const F = (extra = {}) => compDefault(extra);
  for (const lastId of ['L', 'M', null]) {
    failedCase([], lastId); failedCase([F()], lastId); failedCase([F(), F({ after: 'M' })], lastId); failedCase([F({ after: 'M' }), F()], lastId);
    failedCase([F(), F({ status: 0, created: T0 + 1000, completed: T0 + 2000 })], lastId);
    failedCase([F(), F({ status: 0, created: T0 - 1000, completed: T0 })], lastId);
    failedCase([F({ completed: T0 + 500 }), F({ status: 0, created: T0 + 400, restart: 1 })], lastId);
    failedCase([F({ completed: T0 + 500 }), F({ status: 0, created: T0 + 600, restart: 0 })], lastId);
    failedCase([F({ completedBad: true }), F({ status: 0, created: T0 + 1000 })], lastId);
    failedCase([F({ created: null }), F({ status: 0, created: T0 + 1000 })], lastId);
    failedCase([F({ restart: 1 }), F({ summary: false }), F({ hasAfter: false }), F({ status: 0 })], lastId);
  }
  for (let i = 0; i < count; i++) failedCase(many(5, randomComp), chance(0.8) ? one(['L', 'M']) : null);
  // held pick
  for (const budget of [null, 'B1', '']) {
    heldCase([], budget); heldCase([queueDefault()], budget); heldCase([queueDefault({ held: false }), queueDefault({ line: true })], budget);
    heldCase([queueDefault({ hasBudget: true, budgetId: 'B1' }), queueDefault({ delivery: true }), queueDefault({ hasBudget: true, budgetId: '' })], budget);
    heldCase([queueDefault({ hasBudget: true, budgetId: 'B2' }), queueDefault({ held: false, hasBudget: true, budgetId: 'B1' })], budget);
  }
  for (let i = 0; i < count; i++) heldCase(many(6, randomQueue), chance(0.5) ? one(['B1', 'B2', '']) : null);
  // chats: each row kind alone, then the combinations the order depends on
  const one0 = extra => rowsCase({ ...blank(), ...extra });
  one0({}); one0({ checks: 2 }); one0({ lastId: 'L' }); one0({ lastId: 'L', approval: aprDefault(0, { line: true }) }); one0({ approval: aprDefault(0) });
  for (let kind = 0; kind < 9; kind++) for (const lastRunning of [false, true]) one0({ lastId: 'L', lastRunning, approval: aprDefault(kind, { line: true, name: true, message: true, question: true }), waits: [{ handoff: true }, { handoff: false }] });
  for (const asking of [false, true]) for (const done of ['a', 'b', T0 - 1, T0, T0 + 1]) for (const seen of ['a', 'b', T0]) one0({ term: { asking, done }, seen, checks: 1, lastId: 'L', approval: aprDefault(0), ended: endedDefault(0) });
  for (let i = 0; i < count * 8; i++) rowsCase(randomChat());
  for (let i = 0; i < 30; i++) {
    const c = randomChat(); c.dels = many(40, () => ({ pending: chance(0.4), task: chance(0.5), apply: one([0, 1, 3]), done: T0, doneOk: true })); c.queue = many(40, randomQueue);
    c.plans = many(40, () => ({ pending: chance(0.7), line: chance(0.5) })); c.waits = many(40, () => ({ handoff: chance(0.5) })); rowsCase(c);
  }
}

function perfCases() {
  const big = (name, c) => { const before = cases.length; rowsCase(c, 'rows'); cases[before].name = name; };
  const chat = (turns, dels, queue, comps) => ({ ...blank(), term: null, checks: 20, seen: T0, lastId: 'L', lastPrompt: true, approval: aprDefault(0, { line: true }),
    ended: endedDefault(0, { line: true, prompt: true }), budget: 'B1', budgetDeliverable: true,
    plans: Array.from({ length: turns }, (_, i) => ({ pending: i % 2 === 0, line: i % 3 === 0 })),
    dels: Array.from({ length: dels }, (_, i) => delDefault({ pending: i % 3 === 0, task: i % 2 === 0, apply: i % 4, done: T0 + (i % 5) * 1000 })),
    queue: Array.from({ length: queue }, (_, i) => queueDefault({ held: i % 4 !== 0, hasBudget: i % 5 === 0, budgetId: 'B1', line: i % 2 === 0 })),
    comps: Array.from({ length: comps }, (_, i) => compDefault({ after: i % 3 === 0 ? 'L' : 'M', status: i % 2, created: T0 + i * 10, completed: i % 2 ? null : T0 + i * 20 })),
    waits: Array.from({ length: 5 }, (_, i) => ({ handoff: i % 2 === 0 })) });
  const tinyChat = { ...blank(), lastId: 'L', approval: aprDefault(0, { line: true }), ended: endedDefault(0, { line: true, prompt: true }) };
  big('rows_S', tinyChat); big('rows_M', chat(200, 100, 50, 20)); big('rows_L', chat(2000, 1000, 500, 200));
  const quietChat = (items, sessions, name) => {
    const ss = Array.from({ length: sessions }, (_, i) => ({ id: 's' + i, scheduleId: i % 7 === 0 ? '' : 'S' + (i % 50), created: T0 + i * 3 }));
    const its = Array.from({ length: items }, (_, i) => ({ kind: 0, session: 's' + i, mode: 'ok', origin: i % 3 })).filter(it => true);
    const before = cases.length; quietCase(its, ss); cases[before].name = name;
  };
  quietChat(5, 5, 'quiet_S'); quietChat(500, 2000, 'quiet_M'); quietChat(5000, 20000, 'quiet_L');
  const clipOf = (value, name) => { const before = cases.length; clipCase(value); cases[before].name = name; };
  clipOf('a'.repeat(100), 'clip_S'); clipOf('가😀'.repeat(8000), 'clip_M'); clipOf('가😀'.repeat(300000), 'clip_L');
  const wholeOf = (cmd, why, name) => { const before = cases.length; wholeCase(cmd, why); cases[before].name = name; };
  wholeOf('c', 'r', 'whole_S'); wholeOf('a'.repeat(1900), '가'.repeat(900), 'whole_M'); wholeOf('😀'.repeat(990), '가'.repeat(990), 'whole_L');
  const failedOf = (comps, name) => { const before = cases.length; failedCase(comps, 'L'); cases[before].name = name; };
  failedOf([compDefault()], 'failed_S');
  failedOf(Array.from({ length: 200 }, (_, i) => compDefault({ status: i % 2, created: T0 + i, completed: T0 + i + 5 })), 'failed_M');
  failedOf(Array.from({ length: 2000 }, (_, i) => compDefault({ status: i % 2, created: T0 + i, completed: T0 + i + 5, after: i % 2 ? 'L' : 'M' })), 'failed_L');
}

if (mode === 'perf') perfCases(); else allCases();
process.stdout.write(JSON.stringify(cases));
