import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [tree, fixture, ...outputs] = process.argv.slice(2);
const pinned = [
  [
    "src/backend/attention-order.ts",
    5,
    "const ATTENTION_RANK: Record<AttentionItem['kind'], number> = { approval: 0, question: 0, failed: 1, unknown: 1, held: 2, delegation: 2.5, result: 3, plan: 1.5, checks: 1, schedule: 1, sync: 1, budget: 1, 'browser-wait': 0 };"
  ],
  [
    "src/backend/attention-order.ts",
    8,
    "export function sortAttention(items: AttentionItem[], extra: AttentionItem[] = []): AttentionItem[] {\n  items = extra.length ? [...items, ...extra] : items;\n  return items.sort((a, b) => ATTENTION_RANK[a.kind] - ATTENTION_RANK[b.kind]\n    || (ATTENTION_RANK[a.kind] === 0 || a.kind === 'delegation' ? Date.parse(a.at) - Date.parse(b.at) : Date.parse(b.at) - Date.parse(a.at)));\n}"
  ],
  [
    "src/logic/screen-command-visibility.ts",
    6,
    "export function screenCommandWorksWhileHidden(command: string): boolean {\n  const spec: ScreenAiCommand | undefined = Object.hasOwn(SCREEN_AI_COMMANDS, command) ? SCREEN_AI_COMMANDS[command as ScreenAiCommandId] : undefined;\n  const grade = spec?.ai ?? (Object.hasOwn(COMMAND_INFO, command) ? COMMAND_INFO[command as CommandId].ai : undefined);\n  return (spec?.windowVisibility ?? (grade === 'read' || grade === 'setting' ? 'background' : 'visible')) === 'background';\n}"
  ],
  [
    "src/backend/participant-send.ts",
    6,
    "export function assertParticipantSend(session: Session, request: Extract<AppRequest, { kind: 'send' }>, busy: () => boolean): void {\n  const participant = request.participant;\n  if (!session.runAs) {\n    if (participant !== undefined) throw new WireError(wire('wireRequests.service.participantCannotSend'), '참여자는 이 대화에 보낼 수 없습니다.');\n    return;\n  }\n  if (!participant || !participant.personId || participant.personId !== session.runAs.personId || !session.projectId || !participant.projectIds.includes(session.projectId)) {\n    throw new WireError(wire('wireRequests.service.participantOnlyOwn'), '참여자 대화에는 그 참여자만 보낼 수 있습니다.');\n  }\n  if (request.attachmentIds?.length || request.preparedRequestId || request.planRevision || request.draftRevision !== undefined || request.mode !== undefined) {\n    throw new WireError(wire('wireRequests.service.participantTextOnly'), '참여자 보내기에는 글만 쓸 수 있습니다.');\n  }\n  if (busy()) throw new WireError(wire('wireDoor.participant.sendBusy'), '앞 요청이 끝난 뒤 다시 보내 주세요.');\n}"
  ],
  [
    "src/backend/schedule-credit-stop.ts",
    20,
    "export function fromScheduleRun(deps: ScheduleOriginDeps, sessionId: string, turnId: string, seen: Set<string> = new Set()): boolean {\n  const key = `${sessionId}:${turnId}`;\n  if (seen.has(key)) return false;\n  seen.add(key);\n  if (deps.isRunTurn(turnId)) return true;\n  const session = deps.session(sessionId);\n  const turn = session?.turns.find(item => item.id === turnId);\n  if (turn?.budget && deps.budgetOrigin(turn.budget) === 'schedule') return true;\n  if (turn?.recovery && turn.recovery.origin !== turnId && fromScheduleRun(deps, sessionId, turn.recovery.origin, seen)) return true;\n  if (turn?.sentFrom?.via === 'ai' && fromScheduleRun(deps, turn.sentFrom.sessionId, turn.sentFrom.turnId, seen)) return true;\n  return (session?.delegations ?? []).some(item => item.deliveredTurnId === turnId && fromScheduleRun(deps, sessionId, item.turnId, seen));\n}"
  ]
];
function lines([path, start, expected]) {
    const source = readFileSync(join(tree, path), 'utf8').split(/\r?\n/);
    return expected.split('\n').map((line, offset) => {
        assert.equal(source[start + offset - 1], line, `${path}:${start + offset}`);
        return source[start + offset - 1];
    }).join('\n');
}

class WireError extends Error {
    constructor(code, message) {
        super(message);
        this.code = code;
    }
}

const COMMAND_INFO = Object.create(null);
const SCREEN_AI_COMMANDS = Object.create(null);
const [rank, sort, hidden, participant, schedule] = pinned.map(lines);
const ts = new Function('COMMAND_INFO', 'SCREEN_AI_COMMANDS', 'wire', 'WireError', `
${rank.replace(": Record<AttentionItem['kind'], number>", '')}
${sort.replace('export ', '').replaceAll(': AttentionItem[]', '')}
${hidden.replace('export ', '').replace('command: string): boolean', 'command)')
    .replace(': ScreenAiCommand | undefined', '').replace(/ as (ScreenAiCommandId|CommandId)/g, '')}
${participant.replace("export function assertParticipantSend(session: Session, request: Extract<AppRequest, { kind: 'send' }>, busy: () => boolean): void",
    'function assertParticipantSend(session, request, busy)')}
${schedule.replace('export function fromScheduleRun(deps: ScheduleOriginDeps, sessionId: string, turnId: string, seen: Set<string> = new Set()): boolean',
    'function fromScheduleRun(deps, sessionId, turnId, seen = new Set())')}
return { ATTENTION_RANK, sortAttention, screenCommandWorksWhileHidden, assertParticipantSend, fromScheduleRun };
`)(COMMAND_INFO, SCREEN_AI_COMMANDS, key => key, WireError);

const kinds = ['approval', 'question', 'failed', 'unknown', 'held', 'delegation', 'result',
    'plan', 'checks', 'schedule', 'sync', 'budget', 'browser-wait'];
const grades = [undefined, 'read', 'setting', 'action'];
const visibilityNames = [undefined, 'visible', 'background'];
const errors = new Map([
    ['wireRequests.service.participantCannotSend', 1],
    ['wireRequests.service.participantOnlyOwn', 2],
    ['wireRequests.service.participantTextOnly', 3],
    ['wireDoor.participant.sendBusy', 4],
]);

function scheduleAnswer(nodes, root) {
    const sessions = new Map();
    const sid = i => String(nodes[i][0]);
    const tid = i => String(i);
    for (const [i, [, , budget, recovery, ai, delegations, human]] of nodes.entries()) {
        if (!sessions.has(sid(i))) sessions.set(sid(i), { turns: [], delegations: [] });
        const session = sessions.get(sid(i));
        const turn = { id: tid(i) };
        if (budget) turn.budget = { node: i };
        if (recovery !== null) {
            assert.equal(sid(i), sid(recovery));
            turn.recovery = { origin: tid(recovery) };
        }
        if (ai !== null) turn.sentFrom = { via: 'ai', sessionId: sid(ai), turnId: tid(ai) };
        if (human !== null) turn.sentFrom = { via: 'human', sessionId: sid(human), turnId: tid(human) };
        for (const target of delegations) {
            assert.equal(sid(i), sid(target));
            session.delegations.push({ deliveredTurnId: tid(i), turnId: tid(target) });
        }
        session.turns.push(turn);
    }
    return ts.fromScheduleRun({
        session: id => sessions.get(id),
        isRunTurn: turn => nodes[Number(turn)][1] !== 0,
        budgetOrigin: ref => nodes[ref.node][2] !== 0 ? 'schedule' : undefined,
    }, sid(root), tid(root));
}

function oracle([op, ...args]) {
    switch (op) {
    case 'attention_rank':
        return 2 * ts.ATTENTION_RANK[kinds[args[0]]];
    case 'sort_attention': {
        const [kindCodes, times, split] = args;
        const items = kindCodes.map((code, i) => ({ kind: kinds[code], at: new Date(times[i]).toISOString(), i }));
        return ts.sortAttention(items.slice(0, split), items.slice(split)).map(item => item.i);
    }
    case 'hidden_ok': {
        const [visibility, grade, screenGrade] = args;
        const name = 'constructor';
        delete SCREEN_AI_COMMANDS[name];
        delete COMMAND_INFO[name];
        if (grade && !screenGrade) COMMAND_INFO[name] = { ai: grades[grade] };
        if (screenGrade) COMMAND_INFO[name] = { ai: grade === 1 ? 'action' : 'read' };
        if (visibility || screenGrade) {
            SCREEN_AI_COMMANDS[name] = { windowVisibility: visibilityNames[visibility], ai: screenGrade ? grades[grade] : undefined };
        }
        return ts.screenCommandWorksWhileHidden(name);
    }
    case 'participant_code': {
        const [runAs, participant, personId, runPerson, projectId, projectIds, attachments,
            prepared, plan, draft, mode, busy] = args;
        const session = { runAs: runAs ? { personId: runPerson } : undefined, projectId };
        const request = { participant: participant ? { personId, projectIds } : undefined,
            attachmentIds: attachments ? ['a'] : [], preparedRequestId: prepared ? 'prepared' : '',
            planRevision: plan ? 1 : 0, draftRevision: draft ? 0 : undefined, mode: mode ? '' : undefined };
        let calls = 0;
        let code = 0;
        try {
            ts.assertParticipantSend(session, request, () => { calls++; return busy; });
        } catch (error) {
            if (!(error instanceof WireError) || !errors.has(error.code)) throw error;
            code = errors.get(error.code);
            assert.equal(calls, code === 4 ? 1 : 0);
        }
        assert.ok(calls <= 1);
        return calls ? 4 : code;
    }
    case 'from_schedule':
        return scheduleAnswer(...args);
    default:
        throw new Error(`unknown entry ${op}`);
    }
}

const cases = JSON.parse(readFileSync(fixture, 'utf8'));
const answers = cases.map(oracle);
console.log(JSON.stringify(outputs.map(path => {
    const raw = readFileSync(path, 'utf8').trim();
    const got = raw ? raw.split('\n').map(line => JSON.parse(line)) : [];
    assert.equal(got.length, cases.length, path);
    const examples = [];
    let differences = 0;
    for (const [i, expected] of answers.entries()) {
        if (JSON.stringify(got[i]) !== JSON.stringify(expected)) {
            differences++;
            if (examples.length < 5) examples.push({ case: cases[i], expected, got: got[i] });
        }
    }
    return { differences, known: {}, examples };
})));
