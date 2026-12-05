import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const file = 'src/remote/phone-push.ts';
const pieces = [
  [22,"const BODY: Record<string, string> = {\n  approval: '승인이 필요해', question: '질문에 답해 줘', failed: '요청이 실패했어', unknown: '결과를 확인해 줘', result: '답이 끝났어',\n  held: '대기 요청이 멈췄어', delegation: '위임이 명령 승인을 기다려', ended: '터미널이 끝났어', plan: '계획 승인이 필요해',\n  budget: /* i18n-keep: 언어를 보내지 않는 옛 폰용 고정 글, 다국어는 wireRemote.push.budget */ '예산 한도에 닿았어',\n};\n/** 검사 알림 본문. 실패만 보낸다(prefs를 보낸 폰만). */\nconst CHECKS_BODY = '검사가 실패했어';\ntype CheckOutcome = 'pass' | 'fail';\n/** 폰 언어로 그릴 때 쓰는 종류별 전송 키. BODY 에 없는 종류는 other 다. */\nconst BODY_KEYS = {\n  approval: 'wireRemote.push.approval', question: 'wireRemote.push.question', failed: 'wireRemote.push.failed', unknown: 'wireRemote.push.unknown',\n  result: 'wireRemote.push.result', held: 'wireRemote.push.held', delegation: 'wireRemote.push.delegationApproval', ended: 'wireRemote.push.ended',\n  plan: 'wireRemote.push.plan', budget: 'wireRemote.push.budget',\n} as const;\nconst URGENT = new Set(['approval', 'question']);"],
  [67,"export function groupOf(kind: string): PushGroup {\n  if (kind === 'approval' || kind === 'question' || kind === 'plan' || kind === 'delegation') return 'act';\n  if (kind === 'result' || kind === 'ended') return 'done';\n  return 'issue';\n}"],
  [74,"function clip(text: string): string { return [...text.trim()].slice(0, 80).join(''); }"],
  [80,"export function replyLine(text: string | undefined): string {\n  if (!text) return '';\n  let inFence = false;\n  for (const raw of text.split(/\\r?\\n/)) {\n    if (/^\\s*(```|~~~)/.test(raw)) { inFence = !inFence; continue; }\n    if (inFence) continue;\n    const line = raw\n      .replace(/!?\\[([^\\]]*)\\]\\([^)]*\\)/g, '$1')\n      .replace(/^\\s*(?:#{1,6}\\s+|>+\\s*|[-*+]\\s+|\\d+[.)]\\s+)+/, '')\n      .replace(/[`*~|]+|_{2,}/g, '')\n      .replace(/\\s+/g, ' ')\n      .trim();\n    if (/[\\p{L}\\p{N}]/u.test(line)) return clip(line);\n  }\n  return '';\n}"],
  [98,"export function errorLine(text: string | undefined): string {\n  for (const raw of (text ?? '').split(/\\r?\\n/)) { const line = raw.trim(); if (line) return clip(line); }\n  return '';\n}"],
  [104,"export function doneKey(hostId: string, sessionId: string, suffix: 'done' | 'checks' = 'done'): string {\n  const head = `lair:${hostId.slice(0, 8)}:`;\n  const full = `${head}${sessionId}:${suffix}`;\n  return Buffer.byteLength(full, 'utf8') <= 64 ? full : `${head}${createHash('sha256').update(sessionId).digest('hex').slice(0, 16)}:${suffix}`;\n}"],
  [114,"export function passesPrefs(kind: string, prefs: PushPrefs, participated: boolean): boolean {\n  if (kind === 'approval' && prefs.approvals === false) return false;\n  if (kind === 'question' && prefs.questions === false) return false;\n  if (kind === 'checks') return prefs.issues;\n  if ((kind === 'failed' || kind === 'unknown' || kind === 'budget') && !prefs.issues) return false;\n  if ((kind === 'held' || kind === 'ended') && !prefs.minor) return false;\n  if (kind === 'result') return prefs.result === 'all' || (prefs.result === 'participated' && participated);\n  return true;\n}"],
  [125,"function bodyKey(kind: string, hasPrefs: boolean) {\n  if (kind === 'checks' && hasPrefs) return 'wireRemote.push.checksFail';\n  return BODY[kind] ? BODY_KEYS[kind as keyof typeof BODY_KEYS] : 'wireRemote.push.other';\n}"],
  [153,"export function buildPushMessage(input: BuildInput): Json {\n  const { token, hostId, kind, target, title, prefs } = input;\n  const koBody = kind === 'checks' && prefs ? CHECKS_BODY : BODY[kind] ?? '확인할 일이 있어';\n  const body = input.language ? wireLocal(wire(bodyKey(kind, prefs !== undefined)), koBody, input.language) : koBody;\n  if (!prefs) {\n    // 옛 폰 메시지는 바이트 그대로다: checks 짝짓기 칸(checksNumber)은 싣지 않는다.\n    const { checksNumber: _checksNumber, ...oldTarget } = target as PushTarget;\n    const data = { v: 1, pc: hostId, kind, target: oldTarget };\n    return { to: token, title: input.includeTitle && title ? title.slice(0, 80) : 'Lair', body, data, sound: 'default', channelId: 'default',\n      priority: URGENT.has(kind) ? 'high' : 'default' };\n  }\n  const group = groupOf(kind);\n  const sessionId = (target as PushTarget).sessionId;\n  const data = { v: 1, pc: hostId, ...(input.eventId ? { eventId: input.eventId } : {}), kind, ...(kind === 'checks' && input.outcome ? { outcome: input.outcome } : {}), target };\n  const shownTitle = prefs.content === 'kind' ? 'Lair' : clip(title.slice(0, 80)) || 'Lair';\n  const shownBody = prefs.content === 'preview' && input.line ? input.line : body;\n  const channelId = prefs.channels === 1 ? (group === 'act' ? 'lair-urgent' : group === 'issue' ? 'lair-issue' : 'lair-done') : 'default';\n  const key = group === 'done' && sessionId ? doneKey(hostId, sessionId, kind === 'checks' ? 'checks' : 'done') : undefined;\n  return { to: token, title: shownTitle, body: shownBody, data, ...(group === 'done' ? {} : { sound: 'default' }), channelId,\n    priority: group === 'done' ? 'normal' : 'high', interruptionLevel: group === 'done' ? 'passive' : 'active', threadId: hostId,\n    ...(key ? { tag: key, collapseId: key } : {}) };\n}"],
  [181,"export function buildProgressMessage(input: ProgressInput): Json {\n  const data = { kind: 'progress', hostId: input.hostId, sessionId: input.sessionId, turnId: input.turnId, state: input.state, startedAt: input.startedAt, updatedAt: input.updatedAt,\n    ...(input.steps !== undefined ? { steps: input.steps } : {}), ...(input.step ? { step: input.step } : {}) };\n  return { to: input.token, data, priority: 'high' };\n}"],
];

const [source, work, action, output, lane = '1'] = process.argv.slice(2);
const modulePath = join(work, 'lair.ts');
if (action === 'prepare') {
  const lines = readFileSync(join(source, file), 'utf8').split(/\r?\n/);
  for (const [first, excerpt] of pieces) {
    excerpt.split('\n').forEach((line, i) => assert.equal(lines[first + i - 1], line, file + ':' + (first + i)));
  }
  const fixtures = "import { createHash } from 'node:crypto';\nconst wire = key => key;\nconst wireLocal = (key, ko, lang) => ({ key, ko, lang });\n";
  writeFileSync(modulePath, fixtures + pieces.map(([, excerpt]) => excerpt).join('\n')
    + '\nexport { clip, bodyKey };\n');
}

const lair = await import(pathToFileURL(modulePath).href);
const keys = ['approval', 'question', 'failed', 'unknown', 'result', 'held', 'delegationApproval',
  'ended', 'plan', 'budget', 'checksFail', 'other'].map(key => 'wireRemote.push.' + key);
const ko = ['승인이 필요해', '질문에 답해 줘', '요청이 실패했어', '결과를 확인해 줘', '답이 끝났어',
  '대기 요청이 멈췄어', '위임이 명령 승인을 기다려', '터미널이 끝났어', '계획 승인이 필요해',
  '예산 한도에 닿았어', '검사가 실패했어', '확인할 일이 있어'];
const proto = kind => Object.hasOwn(Object.prototype, kind);
const digest = id => createHash('sha256').update(id).digest('hex');
const whole = (text, units) => {
  let prefix = '';
  for (const char of text) {
    if (prefix.length + char.length > units) break;
    prefix += char;
  }
  return prefix;
};
const replyWith = (text, qualifies) => {
  let fenced = false;
  for (const raw of text.split(/\r?\n/)) {
    if (/^\s*(```|~~~)/.test(raw)) { fenced = !fenced; continue; }
    if (fenced) continue;
    const line = raw.replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
      .replace(/^\s*(?:#{1,6}\s+|>+\s*|[-*+]\s+|\d+[.)]\s+)+/, '')
      .replace(/[`*~|]+|_{2,}/g, '').replace(/\s+/g, ' ').trim();
    if (qualifies.test(line)) return lair.clip(line);
  }
  return '';
};

const commands = [];
let differences = 0;
const answers = action === 'check' ? readFileSync(output, 'utf8').trimEnd().split('\n') : [];
const token = v => typeof v === 'string' ? Buffer.from(v).toString('hex') || '-' : String(+v);
const request = (name, args, expected, decode = JSON.parse) => {
  const i = commands.length;
  commands.push([name, ...args.map(token)].join(' '));
  if (action !== 'check') return expected;
  const word = answers[i]?.split('\t')[Number(lane)];
  assert.notEqual(word, undefined, 'missing answer ' + i);
  return decode(word);
};
const string = word => Buffer.from(word, 'hex').toString();
function compare(actual, expected) {
  try {
    assert.deepEqual(actual, expected);
  } catch (err) {
    if (++differences <= 8) console.error(commands.at(-1), err.message);
  }
}
function check(name, args, expected, decode) {
  const actual = request(name, args, expected, decode);
  compare(actual, expected);
  return actual;
}

for (const c of JSON.parse(readFileSync(join(work, 'cases.json'), 'utf8'))) {
  if (c.text !== undefined) {
    const {text} = c;
    check('clip_chars', [text], lair.clip(text), string);
    check('error_line', [text], lair.errorLine(text), string);
    const port = replyWith(text, /[a-zA-Z0-9\u0080-\u{10ffff}]/u);
    if (c.reply !== undefined) assert.equal(port, c.reply, 'KD-2 fixture');
    assert.equal(lair.replyLine(text), replyWith(text, /[\p{L}\p{N}]/u), 'pinned reply cleanup');
    check('reply_line', [text], port, string);
    continue;
  }
  const {kind, host, session, title, suffix, hasPrefs, includeTitle, content, channels,
    approvalsOff, questionsOff, issues, minor, resultMode, participated, line, eventId, outcome,
    hasSteps, step, language} = c;
  const group = ['act', 'issue', 'done'].indexOf(lair.groupOf(kind));
  check('group_code', [kind], group);
  const prefs = {
    ...(approvalsOff ? {approvals: false} : {}),
    ...(questionsOff ? {questions: false} : {}),
    issues, minor, result: ['all', 'participated', 'off'][resultMode],
    channels, content: ['kind', 'title', 'preview'][content],
  };
  check('passes_prefs', [kind, approvalsOff, questionsOff, issues, minor, resultMode, participated],
    lair.passesPrefs(kind, prefs, participated), v => v === '1');

  const hostPrefix = whole(host, 8);
  const digestHex = digest(session);
  const tail = ['done', 'checks'][suffix];
  const full = ['lair', hostPrefix, session, tail].join(':');
  const fits = Buffer.byteLength(full) <= 64;
  check('done_key_fits', [host, session, suffix], fits, v => v === '1');
  const key = fits ? full : ['lair', hostPrefix, digestHex.slice(0, 16), tail].join(':');
  assert.equal(lair.doneKey(hostPrefix, session, tail), key);
  if (hostPrefix === host.slice(0, 8)) assert.equal(lair.doneKey(host, session, tail), key);
  else assert.equal(host.slice(0, 8), hostPrefix + host.at(hostPrefix.length), 'KD-1 host split');
  check('done_key', [host, session, suffix, fits ? '0000000000000000' : digestHex], key, string);

  const rawKey = lair.bodyKey(kind, hasPrefs);
  if (proto(kind)) assert.equal(rawKey, ({})[kind], 'KD-3 prototype lookup');
  const body = proto(kind) ? 11 : keys.indexOf(rawKey);
  assert(body >= 0);
  const bodyCode = check('body_key_code', [kind, hasPrefs], body);
  const expected = hasPrefs ? (content === 0 ? '' : lair.clip(whole(title, 80)))
    : (includeTitle ? whole(title, 80) : '');
  const shown = check('push_title', [title, hasPrefs, includeTitle, content], expected, string);
  if (whole(title, 80) !== title.slice(0, 80)) {
    const prefix = whole(title, 80);
    assert.equal(title.slice(0, 80), prefix + title.at(prefix.length), 'KD-1 title split');
  }

  const target = { ...(session ? {sessionId: session} : {}), checksNumber: 7, turnId: 'turn',
    queueItemId: 'queue', approvalId: 'approval', delegationId: 'delegation', terminal: true };
  const input = { token: 'token', hostId: host, kind, title, target, includeTitle, line, eventId, outcome,
    language, ...(hasPrefs ? {prefs} : {}) };
  const message = lair.buildPushMessage(input);
  if (whole(title, 80) !== title.slice(0, 80)) {
    const rawTitle = hasPrefs ? (content === 0 ? 'Lair' : lair.clip(title.slice(0, 80)) || 'Lair')
      : (includeTitle ? title.slice(0, 80) : 'Lair');
    assert.equal(message.title, rawTitle);
    message.title = expected || 'Lair';
  }
  if ('tag' in message && hostPrefix !== host.slice(0, 8)) {
    assert.equal(message.tag, lair.doneKey(host, session));
    assert.equal(message.collapseId, message.tag);
    message.tag = message.collapseId = lair.doneKey(hostPrefix, session);
  }
  const usesLine = hasPrefs && content === 2 && Boolean(line);
  if (proto(kind) && !usesLine) {
    assert.deepEqual(message.body, language ? {key: rawKey, ko: ({})[kind], lang: language}
      : ({})[kind]);
    message.body = language ? {key: keys[11], ko: ko[11], lang: language} : ko[11];
  }
  const priorities = ['high', 'default', 'normal'];
  const channelsList = ['default', 'lair-urgent', 'lair-issue', 'lair-done'];
  const levels = [undefined, 'passive', 'active'];
  const expectedPlan = [priorities.indexOf(message.priority), channelsList.indexOf(message.channelId),
    levels.indexOf(message.interruptionLevel), +('sound' in message), +('threadId' in message),
    +('tag' in message), +usesLine, body, +('eventId' in message.data), +('outcome' in message.data),
    +!('checksNumber' in message.data.target)];
  const plan = check('push_plan', [kind, hasPrefs, content, channels === 1, Boolean(session),
    Boolean(line), Boolean(eventId), Boolean(outcome)], expectedPlan);
  const [priority, channel, level, sound, thread, tag, preview, bodyCell, event, checkOutcome, drop] = plan;
  const outputTarget = {...target};
  if (drop) delete outputTarget.checksNumber;
  const tagKey = tag ? lair.doneKey(hostPrefix, session, tag === 2 ? 'checks' : 'done') : undefined;
  compare(bodyCode, bodyCell);
  compare({
    to: 'token', title: shown || 'Lair',
    body: preview ? line : language ? {key: keys[bodyCell], ko: ko[bodyCell], lang: language} : ko[bodyCell],
    data: {v: 1, pc: host, kind, target: outputTarget, ...(event ? {eventId} : {}),
      ...(checkOutcome ? {outcome} : {})},
    priority: priorities[priority], channelId: channelsList[channel],
    ...(level ? {interruptionLevel: levels[level]} : {}), ...(sound ? {sound: 'default'} : {}),
    ...(thread ? {threadId: host} : {}), ...(tag ? {tag: tagKey, collapseId: tagKey} : {}),
  }, message);

  const progressInput = {token: 'token', hostId: host, sessionId: session, turnId: 'turn',
    state: 'running', startedAt: 'start', updatedAt: 'updated', ...(hasSteps ? {steps: 0} : {}), step};
  const progress = lair.buildProgressMessage(progressInput);
  const fields = check('progress_fields', [hasSteps, step], +('steps' in progress.data) + 2 * +('step' in progress.data));
  const {token: to, steps, step: stepValue, ...progressData} = progressInput;
  compare({to, priority: 'high', data: {kind: 'progress', ...progressData,
    ...(fields & 1 ? {steps} : {}), ...(fields & 2 ? {step: stepValue} : {})}}, progress);
}
if (action === 'prepare') writeFileSync(join(work, 'cases.txt'), commands.join('\n') + '\n');
if (action === 'check') assert.equal(answers.length, commands.length);
console.log(commands.length + ' calls, ' + differences + ' unexplained differences');
process.exitCode = differences ? 1 : 0;
