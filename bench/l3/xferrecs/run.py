"""LMAP-FL runner: generated turns / delegations (boundaries + random) judged by Node on the Lair source lines at d4ba65e3;
the host (this file) reads kinds / members, calls hand Rust and Pruv through the harness and builds the output from the
flags; both are compared with the judge on rs/rust and rs/llvm. Also mutants of root.pruv, the structure check against
hand, and smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'd4ba65e3'
SRC = 'src/backend/transfer/records.ts'
CONTRACTS = 'src/shared/contracts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000, help='random turns and as many random delegations')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} and {CONTRACTS} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'

# The exact source lines judged (asserted once each): records.ts 7-36 checks + pick + ENGINE + activityItem, 38-58 the
# attachment / execution / delivery / autoContinue / steer tables, 60-66 pickEach, 67-115 turn table + transferTurn,
# 117-203 target / requested / direct / prior usage / run / launch / contract / times / delegation tables, withTarget,
# transferDelegation. The ENGINE_IDS line is contracts.ts:472.
LINES = [
    # records.ts 7-36
    ('type Check = (value: unknown) => boolean;\n'
     'type Fields = Readonly<Record<string, Check>>;\n'
     'type Plain = Record<string, unknown>;\n'
     '\n'
     "const isString: Check = value => typeof value === 'string';\n"
     "const isNumber: Check = value => typeof value === 'number' && Number.isFinite(value);\n"
     "const isBoolean: Check = value => typeof value === 'boolean';\n"
     'const isTrue: Check = value => value === true;\n'
     "const isObject: Check = value => typeof value === 'object' && value !== null && !Array.isArray(value);\n"
     'const oneOf = (values: readonly unknown[]): Check => value => values.includes(value);\n'
     'const listOf = (check: Check): Check => value => Array.isArray(value) && value.every(check);\n'
     'const orNull = (check: Check): Check => value => value === null || check(value);\n'
     '\n'
     '/** fields 에 있는 칸만 형이 맞을 때 새 객체로 옮긴다. required 칸이 없거나 형이 틀리면 undefined. */\n'
     'function pick(source: unknown, fields: Fields, required: readonly string[]): Plain | undefined {\n'
     '  if (!isObject(source)) return undefined;\n'
     '  const record = source as Plain;\n'
     '  const out: Plain = {};\n'
     '  for (const [key, check] of Object.entries(fields)) {\n'
     '    const value = Object.hasOwn(record, key) ? record[key] : undefined;\n'
     '    if (value !== undefined && check(value)) out[key] = value;\n'
     '    else if (required.includes(key)) return undefined;\n'
     '  }\n'
     '  return out;\n'
     '}\n'
     '\n'
     'const ENGINE: Check = oneOf(ENGINE_IDS);\n'
     '/** 결과 카드가 기대는 활동 한 줄의 칸 */\n'
     'const activityItem: Check = value => isObject(value) && isString((value as Plain).id) && isString((value as Plain).kind)\n'
     '  && isString((value as Plain).status) && isString((value as Plain).title);'),
    # records.ts 38-58
    ('const ATTACHMENT_FIELDS: Fields = {\n'
     "  id: isString, name: isString, path: isString, mode: oneOf(['reference', 'copy']), size: isNumber, sha256: isString,\n"
     '  createdAt: isString, durationMs: isNumber, scene: isObject,\n'
     '};\n'
     "const ATTACHMENT_REQUIRED = ['id', 'name', 'path', 'mode', 'size', 'createdAt'];\n"
     '/** 실행 고정값. 계정·엔진 로그인 별칭·참여자는 싣지 않는다. */\n'
     'const EXECUTION_FIELDS: Fields = {\n'
     "  engine: ENGINE, model: isString, projectPath: isString, approvalPolicy: oneOf(['on-request']),\n"
     "  sandbox: oneOf(['read-only', 'none', 'workspace-write', 'full-access']), approval: isString, effort: orNull(isString), speed: isString,\n"
     '  mode: isString, requestScoped: isTrue, modeLimits: isString, modeLimitsI18n: isObject, folders: listOf(isString),\n'
     '};\n'
     '// outputFolder 는 이 컴퓨터의 경로라 싣지도 받지도 않는다. 받은 값이 로컬 엔진의 쓰기 범위로 재사용되면 안 된다(B-958).\n'
     "const EXECUTION_REQUIRED = ['engine', 'model', 'projectPath', 'approvalPolicy', 'sandbox'];\n"
     'const TURN_DELIVERY_FIELDS: Fields = { delegationIds: listOf(isString), chars: isNumber, text: isString, childIds: listOf(isString) };\n'
     'const AUTO_CONTINUE_FIELDS: Fields = { of: isString, round: isNumber };\n'
     '/** 추가 지시 한 개. 보낸 기기(sentFrom)는 싣지 않는다. 화면이 delivery·cut 을 배열·객체로 읽으므로 안쪽 형까지 본다. */\n'
     'const STEER_FIELDS: Fields = {\n'
     "  id: isString, text: isString, createdAt: isString, status: oneOf(['sending', 'accepted', 'delivered', 'unknown']),\n"
     '  delivery: listOf(isString), deliveryCut: isBoolean, attachments: listOf(isObject), cut: isObject, cancelled: isTrue,\n'
     '};\n'
     'const STEER_CUT_FIELDS: Fields = { at: isString, reply: isString, messageId: isString };'),
    # records.ts 60-66
    ('/** 목록 칸의 항목마다 허용 목록을 다시 거치고 틀린 항목은 버린다. */\n'
     'function pickEach(list: unknown, fields: Fields, required: readonly string[]): Plain[] {\n'
     '  return (list as unknown[]).flatMap(item => {\n'
     '    const kept = pick(item, fields, required);\n'
     '    return kept ? [kept] : [];\n'
     '  });\n'
     '}'),
    # records.ts 67-115
    ('/** 턴 칸. 엔진 턴 번호·실행 시도 번호·체크포인트·예산·새로 시작 기록 번호·자동 기억 저장 표지·보낸 기기(sentFrom)·엔진 끝 번호는 뺀다. */\n'
     'const TURN_FIELDS: Fields = {\n'
     "  id: isString, status: oneOf(['completed', 'failed', 'interrupted', 'unknown']), prompt: isString, reply: isString, createdAt: isString,\n"
     '  progress: isString, usage: orNull(isObject), completedAt: isString,\n'
     '  error: isString, errorI18n: isObject, progressI18n: isObject,\n'
     "  failure: oneOf(['usage-limit', 'context-window', 'retry-later', 'auth', 'policy', 'sandbox', 'other']), failureCause: oneOf(['overloaded', 'local-input']),\n"
     "  interruption: oneOf(['app-exit']), unknownResolvedAt: isString, persistenceError: isString,\n"
     "  dispatch: oneOf(['pending', 'sent']), dispatchedAt: isString,\n"
     '  approvals: listOf(isObject), appActions: listOf(isObject), asyncQuestions: listOf(isObject), browser: isObject,\n'
     '  attachments: listOf(isObject), resultFiles: listOf(isObject), generated: listOf(isObject), execution: isObject,\n'
     '  restartAsk: isObject, noParentReport: isTrue, answerLanguage: isObject, copiedFrom: isObject, imported: isObject,\n'
     '  plan: isObject, planOf: isString, reviseOf: isString, engineModels: listOf(isString), costUsd: isNumber,\n'
     '  handoff: isObject, relocated: isObject, delivery: isObject, rules: isObject, context: isObject, evidence: isObject,\n'
     '  chatRefs: listOf(isObject), merged: listOf(isObject), steers: listOf(isObject), activity: listOf(activityItem),\n'
     '  nativeAgents: listOf(isObject), activityDropped: isNumber, recovery: isObject, autoContinue: isObject,\n'
     '  recoveryEnd: isString, changes: listOf(isObject), changesDropped: isNumber, suggestions: listOf(isString), report: isObject,\n'
     '  memory: isObject, memoryCandidates: listOf(isObject), settingsTopic: isString,\n'
     '};\n'
     "const TURN_REQUIRED = ['id', 'status', 'prompt', 'reply', 'createdAt'];\n"
     '\n'
     "/** 꾸러미에 싣거나 받는 쪽에 넣을 턴. 필수 칸이 틀리면 'transfer-invalid-record' 로 거절한다. */\n"
     'export function transferTurn(turn: Turn): Turn {\n'
     '  const out = pick(turn, TURN_FIELDS, TURN_REQUIRED);\n'
     "  if (!out) throw new Error('transfer-invalid-record');\n"
     "  if (out.progress === undefined) out.progress = '';\n"
     '  if (out.usage === undefined) out.usage = null;\n'
     '  const execution = out.execution === undefined ? undefined : pick(out.execution, EXECUTION_FIELDS, EXECUTION_REQUIRED);\n'
     '  if (execution) out.execution = execution;\n'
     '  else delete out.execution;\n'
     '  if (Array.isArray(out.attachments)) out.attachments = pickEach(out.attachments, ATTACHMENT_FIELDS, ATTACHMENT_REQUIRED);\n'
     '  // 기억 칸은 디스크에서 읽을 때와 같은 모양 맞추기를 거친다(후보 끝나는 시각을 UTC ISO 하나로, 못 읽는 후보는 버림).\n'
     '  normalizeTurnMemoryFields(out as unknown as Record<string, unknown>);\n'
     '  if (Array.isArray(out.steers)) {\n'
     "    out.steers = pickEach(out.steers, STEER_FIELDS, ['id', 'text', 'createdAt', 'status']).map(steer => {\n"
     '      if (Array.isArray(steer.attachments)) steer.attachments = pickEach(steer.attachments, ATTACHMENT_FIELDS, ATTACHMENT_REQUIRED);\n'
     "      const cut = steer.cut === undefined ? undefined : pick(steer.cut, STEER_CUT_FIELDS, ['at']);\n"
     '      if (cut) steer.cut = cut;\n'
     '      else delete steer.cut;\n'
     '      return steer;\n'
     '    });\n'
     '  }\n'
     "  const delivery = out.delivery === undefined ? undefined : pick(out.delivery, TURN_DELIVERY_FIELDS, ['delegationIds', 'chars']);\n"
     '  if (delivery) out.delivery = delivery;\n'
     '  else delete out.delivery;\n'
     "  const autoContinue = out.autoContinue === undefined ? undefined : pick(out.autoContinue, AUTO_CONTINUE_FIELDS, ['of', 'round']);\n"
     '  if (autoContinue) out.autoContinue = autoContinue;\n'
     '  else delete out.autoContinue;\n'
     '  return structuredClone(out) as unknown as Turn;\n'
     '}'),
    # records.ts 117-203
    ('/** 위임 대상 지정. 계정은 싣지 않는다. */\n'
     'const TARGET_FIELDS: Fields = { engine: ENGINE, model: isString, effort: isString, speed: isString };\n'
     "const WORKER_MODE: Check = oneOf(['research', 'generate', 'write', 'check']);\n"
     'const REQUESTED_FIELDS: Fields = { target: isObject, role: isString, mode: WORKER_MODE, folder: isString, timeoutMinutes: isNumber };\n'
     '/** 직접 요청 기록. 보낸 기기(sentFrom)는 싣지 않는다. */\n'
     'const DIRECT_FIELDS: Fields = {\n'
     '  requestId: isString, clientRequestId: isString, task: isString, at: isString, approval: isString,\n'
     '  target: isObject, role: isString, mode: WORKER_MODE, folder: isString, timeoutMinutes: isNumber, continueOf: isString,\n'
     '};\n'
     "const DIRECT_REQUIRED = ['requestId', 'clientRequestId', 'task', 'at', 'approval'];\n"
     '/** 넘기기 전 실행의 사용량. 계정은 싣지 않는다. */\n'
     'const PRIOR_USAGE_FIELDS: Fields = { engine: ENGINE, model: isString, usage: orNull(isObject), engineModels: listOf(isString), costUsd: isNumber };\n'
     '/** 실행 기록. 계정은 싣지 않고, 실행 시도는 이 컴퓨터 pid 를 뺀 시각·까닭만 싣는다. */\n'
     'const RUN_FIELDS: Fields = {\n'
     "  id: isString, kind: oneOf(['initial', 'followup', 'attempt', 'reassign']), attemptId: isString, turnId: isString, contract: isObject,\n"
     '  engine: ENGINE, model: isString, effort: isString, speed: isString, end: isString, reportState: isString, report: isObject,\n'
     '  contractMet: isBoolean, times: isObject, launches: listOf(isObject), usage: orNull(isObject), subUsage: isObject, usageScope: isString,\n'
     '  costUsd: isNumber, boundary: isObject, rulesLoaded: listOf(isString), modelCalls: isNumber,\n'
     '};\n'
     "const RUN_REQUIRED = ['id', 'kind', 'turnId', 'contract', 'engine', 'model', 'times', 'launches'];\n"
     "const LAUNCH_FIELDS: Fields = { at: isString, reason: oneOf(['start', 'retry-after-refusal']) };\n"
     "const CONTRACT_FIELDS: Fields = { task: isString, done: listOf(isString), doneSource: oneOf(['input', 'task']), returns: isString };\n"
     'const TIMES_FIELDS: Fields = { assignedAt: isString, launchedAt: isString, firstToolAt: isString, endedAt: isString, queuedAt: isString };\n'
     '/**\n'
     ' * 위임 칸. 이 컴퓨터의 출력 파일·감독·작업자 프로세스·pid·예산·전달 이력·대기 승인·쓰기 사본·적용 예약·재시작 표지·계정(account·defaultAccount)과\n'
     ' * 계정 이름이 든 넘기기 기록(handoffs), 보기 전용 칸은 뺀다.\n'
     ' */\n'
     'const DELEGATION_FIELDS: Fields = {\n'
     "  id: isString, turnId: isString, status: oneOf(['completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown']),\n"
     "  mode: oneOf(['research', 'generate', 'command', 'write', 'check']), directory: isString, task: isString, createdAt: isString,\n"
     '  engine: ENGINE, model: isString, command: isString, description: isString, timeoutMinutes: isNumber, exitCode: orNull(isNumber),\n'
     '  outputTruncated: isBoolean, outputFileError: isString, outputFileErrorI18n: isObject, resultFileError: isString,\n'
     "  unknownReason: isString, unknownReasonI18n: isObject, unknownProcess: oneOf(['alive', 'gone', 'unchecked']), unknownReleasedAt: isString,\n"
     '  attempt: isNumber, retryOf: isString, followupOf: isString, followupCount: isNumber,\n'
     "  stopReason: oneOf(['user', 'timeout', 'delete', 'closing']), completedAt: isString,\n"
     '  result: isString, resultTruncated: isBoolean, hasResult: isBoolean, archived: isObject, partialResult: isString,\n'
     '  toolFailures: listOf(isObject), error: isString, errorI18n: isObject, usage: orNull(isObject), engineModels: listOf(isString), costUsd: isNumber,\n'
     '  deliveredTurnId: isString, correctedAt: isString, correctionDeliveredTurnId: isString,\n'
     '  role: isString, policySource: isString, effort: isString, speed: isString, fallback: isString, fallbackI18n: isObject,\n'
     "  requested: isObject, deliveryCanceled: isTrue, interruption: oneOf(['app-exit']), origin: oneOf(['tool', 'direct']), direct: isObject,\n"
     '  deadlineAt: isString, resolved: isObject, priorUsage: listOf(isObject), leftover: isString,\n'
     '  activitySummary: isObject, activity: listOf(isObject), runs: listOf(isObject),\n'
     "  outcome: oneOf(['done', 'partial', 'blocked', 'empty', 'unstructured']),\n"
     '};\n'
     "const DELEGATION_REQUIRED = ['id', 'turnId', 'status', 'mode', 'directory', 'task', 'createdAt'];\n"
     '\n'
     '/** 대상 지정 칸이 있는 기록(requested·direct)을 허용 목록으로 다시 만들고 대상도 계정 없이 다시 만든다. */\n'
     'function withTarget(value: unknown, fields: Fields, required: readonly string[]): Plain | undefined {\n'
     '  const out = pick(value, fields, required);\n'
     '  if (!out) return undefined;\n'
     '  const target = out.target === undefined ? undefined : pick(out.target, TARGET_FIELDS, []);\n'
     '  if (target) out.target = target;\n'
     '  else delete out.target;\n'
     '  return out;\n'
     '}\n'
     '\n'
     "/** 꾸러미에 싣거나 받는 쪽에 넣을 위임. 필수 칸이 틀리면 'transfer-invalid-record' 로 거절한다. */\n"
     'export function transferDelegation(item: Delegation): Delegation {\n'
     '  const out = pick(item, DELEGATION_FIELDS, DELEGATION_REQUIRED);\n'
     "  if (!out) throw new Error('transfer-invalid-record');\n"
     '  const requested = out.requested === undefined ? undefined : withTarget(out.requested, REQUESTED_FIELDS, []);\n'
     '  if (requested) out.requested = requested;\n'
     '  else delete out.requested;\n'
     '  const direct = out.direct === undefined ? undefined : withTarget(out.direct, DIRECT_FIELDS, DIRECT_REQUIRED);\n'
     '  if (direct) out.direct = direct;\n'
     '  else delete out.direct;\n'
     '  if (Array.isArray(out.priorUsage)) {\n'
     '    out.priorUsage = out.priorUsage.flatMap(entry => {\n'
     "      const usage = pick(entry, PRIOR_USAGE_FIELDS, ['engine', 'model']);\n"
     '      return usage ? [usage] : [];\n'
     '    });\n'
     '  }\n'
     '  if (Array.isArray(out.runs)) {\n'
     '    out.runs = out.runs.flatMap(entry => {\n'
     '      const run = pick(entry, RUN_FIELDS, RUN_REQUIRED);\n'
     '      if (!run) return [];\n'
     "      const contract = pick(run.contract, CONTRACT_FIELDS, ['done', 'doneSource']);\n"
     "      const times = pick(run.times, TIMES_FIELDS, ['assignedAt']);\n"
     '      if (!contract || !times) return [];\n'
     '      run.contract = contract;\n'
     '      run.times = times;\n'
     "      run.launches = pickEach(run.launches, LAUNCH_FIELDS, ['at', 'reason']);\n"
     '      return [run];\n'
     '    });\n'
     '  }\n'
     '  return structuredClone(out) as unknown as Delegation;\n'
     '}'),
]
ENGINE_LINE = "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"
# normalizeTurnMemoryFields (common-memory-store.ts) stays in the host: the judge's copy makes it a no-op
EXTRA = 'const normalizeTurnMemoryFields = (_record: Record<string, unknown>): void => {};\n'


def source(rel):
    if args.lair_copy:
        return (Path(args.lair_copy) / rel).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{rel}'], capture_output=True, text=True,
                          check=True).stdout


def once(text, w):
    lines = text.split('\n')
    n = w.count('\n') + 1
    hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
    assert hits == 1, (w[:60], hits)


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    text = source(SRC)
    for w in LINES:
        once(text, w)
    once(source(CONTRACTS), ENGINE_LINE)
    (dst / 'records.ts').write_text(ENGINE_LINE + '\n' + EXTRA + '\n\n'.join(LINES) + '\n')
    return dst, '\n'.join(LINES)


# ---------------------------------------------------------------- tables, read from the copied lines
TABLES = ['ATTACHMENT', 'EXECUTION', 'TURN_DELIVERY', 'AUTO_CONTINUE', 'STEER', 'STEER_CUT', 'TURN', 'TARGET', 'REQUESTED',
          'DIRECT', 'PRIOR_USAGE', 'RUN', 'LAUNCH', 'CONTRACT', 'TIMES', 'DELEGATION']
T = {name: i for i, name in enumerate(TABLES)}
# the required list each table is used with (records.ts 70, 74, 81-83, 89, 92, 104, 112, 114, 117, 122, 128-131, 135)
REQUIRED_OF = {'ATTACHMENT': 'ATTACHMENT_REQUIRED', 'EXECUTION': 'EXECUTION_REQUIRED', 'TURN_DELIVERY': "['delegationIds', 'chars']",
               'AUTO_CONTINUE': "['of', 'round']", 'STEER': "['id', 'text', 'createdAt', 'status']", 'STEER_CUT': "['at']",
               'TURN': 'TURN_REQUIRED', 'TARGET': '[]', 'REQUESTED': '[]', 'DIRECT': 'DIRECT_REQUIRED',
               'PRIOR_USAGE': "['engine', 'model']", 'RUN': 'RUN_REQUIRED', 'LAUNCH': "['at', 'reason']",
               'CONTRACT': "['done', 'doneSource']", 'TIMES': "['assignedAt']", 'DELEGATION': 'DELEGATION_REQUIRED'}
CODE = {'isString': 1, 'isNumber': 2, 'isBoolean': 3, 'isTrue': 4, 'isObject': 5, 'listOf(isString)': 7,
        'listOf(isObject)': 8, 'listOf(activityItem)': 9, 'orNull(isString)': 10, 'orNull(isObject)': 11, 'orNull(isNumber)': 12}
# nested tables the host reads (field -> table, list?)
NESTED = {('TURN', 'execution'): ('EXECUTION', 0), ('TURN', 'attachments'): ('ATTACHMENT', 1), ('TURN', 'steers'): ('STEER', 1),
          ('TURN', 'delivery'): ('TURN_DELIVERY', 0), ('TURN', 'autoContinue'): ('AUTO_CONTINUE', 0),
          ('STEER', 'attachments'): ('ATTACHMENT', 1), ('STEER', 'cut'): ('STEER_CUT', 0),
          ('DELEGATION', 'requested'): ('REQUESTED', 0), ('DELEGATION', 'direct'): ('DIRECT', 0),
          ('DELEGATION', 'priorUsage'): ('PRIOR_USAGE', 1), ('DELEGATION', 'runs'): ('RUN', 1),
          ('REQUESTED', 'target'): ('TARGET', 0), ('DIRECT', 'target'): ('TARGET', 0), ('RUN', 'contract'): ('CONTRACT', 0),
          ('RUN', 'times'): ('TIMES', 0), ('RUN', 'launches'): ('LAUNCH', 1)}


def split_top(s):
    out, d, cur = [], 0, ''
    for ch in s:
        d += ch in '([{'
        d -= ch in ')]}'
        if ch == ',' and d == 0:
            out.append(cur); cur = ''
        else:
            cur += ch
    out.append(cur)
    return [x.strip() for x in out if x.strip()]


def quoted(s):
    return re.findall(r"'([^']*)'", s)


def read_tables(text):
    """{table: [(field, spec word, oneOf values)]} from the copied lines: spec = check + 16 * required + 32 * oneOf size"""
    engines = quoted(ENGINE_LINE)
    modes = quoted(re.search(r"const WORKER_MODE: Check = (oneOf\(\[.*?\]\));", text).group(1))
    tables = {}
    for name in TABLES:
        body = re.search(r'const %s_FIELDS: Fields = \{(.*?)\};' % name, text, re.S).group(1)
        req = REQUIRED_OF[name]
        req = quoted(req if req.startswith('[') else re.search(r'const %s = (\[.*?\]);' % req, text).group(1))
        rows = []
        for item in split_top(body):
            k, v = [x.strip() for x in item.split(':', 1)]
            if v in CODE:
                code, vals = CODE[v], []
            else:
                vals = engines if v == 'ENGINE' else modes if v == 'WORKER_MODE' else quoted(v)
                assert v in ('ENGINE', 'WORKER_MODE') or v.startswith('oneOf(['), v
                code = 6
            rows.append((k, code + 16 * (k in req) + 32 * len(vals), vals))
        assert set(req) <= {r[0] for r in rows}, name
        tables[name] = rows
    return tables


# ---------------------------------------------------------------- host: kinds / members (README.md "Entries")
SENT = ('@@undef', '@@nan', '@@inf', '@@-inf', '@@-0')


def is_str(v):
    return isinstance(v, str) and v not in SENT


def kind(v):
    if v == '@@undef':
        return 0
    if isinstance(v, str):
        return 3 if v in ('@@nan', '@@inf', '@@-inf') else 2 if v == '@@-0' else 1
    if isinstance(v, bool):
        return 4
    if isinstance(v, (int, float)):
        return 2
    return 5 if isinstance(v, dict) else 6 if isinstance(v, list) else 7


def is_activity(v):
    return isinstance(v, dict) and all(is_str(v.get(k)) for k in ('id', 'kind', 'status', 'title'))


def member(word, vals, v):
    code = word % 16
    if code == 4:
        return int(v is True)
    if code == 6:
        return vals.index(v) if is_str(v) and v in vals else -1
    if code in (7, 8, 9) and isinstance(v, list):
        return (all(is_str(x) for x in v) + 2 * all(isinstance(x, dict) for x in v) + 4 * all(is_activity(x) for x in v))
    return 0


def read(name, rec):
    """kinds / members of one record; a non-object comes as all-absent kinds"""
    ks, ms = [], []
    for f, word, vals in TAB[name]:
        v = rec[f] if isinstance(rec, dict) and f in rec else '@@undef'
        ks.append(kind(v)); ms.append(member(word, vals, v))
    return ks, ms


def lst(xs):
    return ','.join(map(str, xs)) if xs else '_'


def enc(v):
    if isinstance(v, dict):
        return '{' + ','.join(json.dumps(k, ensure_ascii=False) + ':' + enc(v[k]) for k in sorted(v)) + '}'
    if isinstance(v, list):
        return '[' + ','.join(enc(x) for x in v) + ']'
    return json.dumps(v, ensure_ascii=False)


class Need(Exception):
    pass


class Host:
    """builds the output of one case from the harness answers of one lane; an answer not yet asked raises Need"""

    def __init__(self, answers, lane):
        self.answers, self.lane, self.missing = answers, lane, set()

    def call(self, line):
        if line not in self.answers:
            self.missing.add(line)
            raise Need
        v = self.answers[line][self.lane]
        return [int(x) for x in v.split(',')] if v else []

    def sub(self, name, rec, flags):
        return {f: rec[f] for (f, _, _), k in zip(TAB[name], flags) if k == 1}

    def mask(self, name, rec):
        r = self.call(' '.join(['M', str(T[name])] + [lst(x) for x in read(name, rec)]))
        if r[0] == -1:
            return None
        assert r[0] == 0 and len(r) == len(TAB[name]) + 1, r
        return self.sub(name, rec, r[1:])

    def each_raw(self, name, items):
        ks, ms = [], []
        for x in items:
            a, b = read(name, x)
            ks += a; ms += b
        r = self.call(' '.join(['E', str(T[name]), lst(ks), lst(ms)]))
        n = len(TAB[name])
        assert len(r) % (n + 1) == 0 and (not r or r[0] >= 0), r
        return [(r[i], self.sub(name, items[r[i]], r[i + 1:i + 1 + n])) for i in range(0, len(r), n + 1)]

    def each(self, name, items):
        return [x for _, x in self.each_raw(name, items)]

    def turn(self, v):
        nested = {f: v.get(f) if isinstance(v, dict) and isinstance(v.get(f), dict) else None
                  for f in ('execution', 'delivery', 'autoContinue')}
        parts = [read('TURN', v), read('EXECUTION', nested['execution']), read('TURN_DELIVERY', nested['delivery']),
                 read('AUTO_CONTINUE', nested['autoContinue'])]
        r = self.call(' '.join(['T'] + [lst(x) for p in parts for x in p]))
        if r[0] == -1:
            return 'ERR'
        assert r[0] == 0, r
        i = 1
        n = len(TAB['TURN'])
        out = self.sub('TURN', v, r[i:i + n]); i += n
        if r[i]:
            out['progress'] = ''
        if r[i + 1]:
            out['usage'] = None
        i += 2
        for f, name in (('execution', 'EXECUTION'), ('delivery', 'TURN_DELIVERY'), ('autoContinue', 'AUTO_CONTINUE')):
            n = len(TAB[name])
            flags, keep = r[i:i + n], r[i + n]; i += n + 1
            if keep:
                out[f] = self.sub(name, nested[f], flags)
            else:
                out.pop(f, None)
        assert i == len(r)
        if isinstance(out.get('attachments'), list):
            out['attachments'] = self.each('ATTACHMENT', out['attachments'])
        if isinstance(out.get('steers'), list):
            steers = self.each('STEER', out['steers'])
            for s in steers:
                if isinstance(s.get('attachments'), list):
                    s['attachments'] = self.each('ATTACHMENT', s['attachments'])
                cut = None if 'cut' not in s else self.mask('STEER_CUT', s['cut'])
                if cut is not None:
                    s['cut'] = cut
                else:
                    s.pop('cut', None)
            out['steers'] = steers
        return enc(out)

    def delegation(self, v):
        obj = lambda x, f: x.get(f) if isinstance(x, dict) and isinstance(x.get(f), dict) else None
        rq, dr = obj(v, 'requested'), obj(v, 'direct')
        rt, dt = obj(rq, 'target'), obj(dr, 'target')
        parts = [read('DELEGATION', v), read('REQUESTED', rq), read('TARGET', rt), read('DIRECT', dr), read('TARGET', dt)]
        r = self.call(' '.join(['D'] + [lst(x) for p in parts for x in p]))
        if r[0] == -1:
            return 'ERR'
        assert r[0] == 0, r
        i = 1
        n = len(TAB['DELEGATION'])
        out = self.sub('DELEGATION', v, r[i:i + n]); i += n
        for f, name, rec, trec in (('requested', 'REQUESTED', rq, rt), ('direct', 'DIRECT', dr, dt)):
            n, m = len(TAB[name]), len(TAB['TARGET'])
            flags, keep = r[i:i + n], r[i + n]
            tflags, tkeep = r[i + n + 1:i + n + 1 + m], r[i + n + 1 + m]
            i += n + m + 2
            if keep:
                g = self.sub(name, rec, flags)
                if tkeep:
                    g['target'] = self.sub('TARGET', trec, tflags)
                else:
                    g.pop('target', None)
                out[f] = g
            else:
                out.pop(f, None)
        assert i == len(r)
        if isinstance(out.get('priorUsage'), list):
            out['priorUsage'] = self.each('PRIOR_USAGE', out['priorUsage'])
        if isinstance(out.get('runs'), list):
            runs = out['runs']
            kept = dict(self.each_raw('RUN', runs))
            ok = [[int(j in kept) for j in range(len(runs))], [], []]
            picked = {}
            for j in range(len(runs)):
                cs = self.mask('CONTRACT', kept[j]['contract']) if j in kept else None
                ts = self.mask('TIMES', kept[j]['times']) if j in kept else None
                ok[1].append(int(cs is not None)); ok[2].append(int(ts is not None))
                picked[j] = (cs, ts)
            out['runs'] = []
            for j in self.call(' '.join(['K'] + [lst(x) for x in ok])):
                run = kept[j]
                run['contract'], run['times'] = picked[j]
                run['launches'] = self.each('LAUNCH', run['launches'])
                out['runs'].append(run)
        return enc(out)


# ---------------------------------------------------------------- cases
STRS = ['a', '', 'x y', '한글', '😀', 'codex', 'Codex', 'research', 'command', 'completed', 'reference', '0']
NUMS = [0, 1, -5, 2.5, '@@-0', 123456789, 0.1]
WRONG = [None, True, False, 0, '@@-0', 7, 1.5, -3, '@@nan', '@@inf', '@@-inf', 'a', '', {}, {'a': 1}, [], ['a'], [{}], [1],
         [None], '@@undef', [{'id': 'i', 'kind': 'k', 'status': 's', 'title': 't'}], [{'id': 'i', 'kind': 'k', 'status': 's'}],
         ['a', 1], [{}, 'a'], ['@@nan']]
ACT_OK = {'id': 'i', 'kind': 'k', 'status': 's', 'title': 't'}


def small_obj(r):
    return r.choice([{}, {'a': 1}, {'k': [1, 'x', None]}, {'n': '@@nan', 'u': '@@undef', 'z': '@@-0'}, {'b': {'c': True}}])


def right(r, table, f, word, vals, depth):
    code = word % 16
    sub = NESTED.get((table, f))
    if code == 1:
        return r.choice(STRS)
    if code == 2:
        return r.choice(NUMS)
    if code == 3:
        return r.random() < 0.5
    if code == 4:
        return True
    if code == 5:
        return record(r, sub[0], depth + 1) if sub and depth < 4 and r.random() < 0.85 else small_obj(r)
    if code == 6:
        return r.choice(vals) if r.random() < 0.92 else r.choice(['Codex', vals[0] + ' ', '', 'x'])
    if code == 7:
        return [r.choice(STRS) for _ in range(r.randint(0, 3))]
    if code == 8:
        if sub and depth < 4:
            xs = [record(r, sub[0], depth + 1) for _ in range(r.choice([0, 1, 2, 3, 4]))]
            if xs and r.random() < 0.08:
                xs.insert(r.randrange(len(xs)), r.choice([None, 'x', [], 3]))
            return xs
        return [small_obj(r) for _ in range(r.randint(0, 2))]
    if code == 9:
        xs = [dict(ACT_OK) for _ in range(r.randint(0, 3))]
        if xs and r.random() < 0.2:
            del xs[0][r.choice(['id', 'kind', 'status', 'title'])]
        return xs
    if code == 10:
        return None if r.random() < 0.4 else r.choice(STRS)
    if code == 11:
        return None if r.random() < 0.4 else (record(r, sub[0], depth + 1) if sub and depth < 4 else small_obj(r))
    return None if r.random() < 0.4 else r.choice(NUMS)


def record(r, table, depth=0, mode=None):
    """mode None: random; 'full': every field right; 'bare': required fields right only"""
    out = {}
    for f, word, vals in TAB[table]:
        req = word // 16 % 2 == 1
        k = r.random()
        if mode == 'full' or (mode == 'bare' and req):
            out[f] = right(r, table, f, word, vals, depth)
        elif mode == 'bare':
            continue
        elif req:
            if k < 0.97:
                out[f] = right(r, table, f, word, vals, depth)
            elif k < 0.99:
                out[f] = r.choice(WRONG)
        elif k < 0.4:
            out[f] = right(r, table, f, word, vals, depth)
        elif k < 0.52:
            out[f] = r.choice(WRONG)
    if r.random() < 0.2:
        out[r.choice(['account', 'pid', 'sentFrom', 'outputFolder'])] = r.choice(STRS + [3])
    keys = list(out)
    if r.random() < 0.3:
        r.shuffle(keys)
    return {k: out[k] for k in keys}


def edge(r, p, table):
    """boundaries: non-objects, empty, bare / full records, each required field absent / undefined / wrong in turn"""
    E = [{'p': p, 'v': v} for v in (None, [], 'x', 5, '@@undef', {}, {'id': 'a'})]
    for mode in ('bare', 'full'):
        for _ in range(5):
            E.append({'p': p, 'v': record(r, table, mode=mode)})
    for f, word, _ in TAB[table]:
        if word // 16 % 2 == 1:
            for bad in ('@@absent', '@@undef', None, 5):
                v = record(r, table, mode='full')
                if bad == '@@absent':
                    del v[f]
                else:
                    v[f] = bad
                E.append({'p': p, 'v': v})
    return E


def gen_cases():
    r = random.Random(args.seed)
    cases = edge(r, 'T', 'TURN') + edge(r, 'D', 'DELEGATION')
    for _ in range(args.random):
        cases.append({'p': 'T', 'v': record(r, 'TURN') if r.random() < 0.97 else r.choice(WRONG)})
        cases.append({'p': 'D', 'v': record(r, 'DELEGATION') if r.random() < 0.97 else r.choice(WRONG)})
    return cases


# raw lines outside what the TS can reach: the run-time guards (bad table, length mismatch), compared hand vs Pruv
GUARDS = ['C', 'M -1 _ _', 'M 16 _ _', 'M 5 1,1,1 1,1', 'M 5 1 0', 'E -1 _ _', 'E 16 _ _', 'E 5 1,1,1 1,1', 'E 5 _ _',
          'E 5 1,1,1,1 0,0,0,0', 'M 12 1,1 0,1', 'M 12 1,1 0,2', 'M 12 1,1 0,-1', 'T _ _ _ _ _ _ _ _', 'D _ _ _ _ _ _ _ _ _ _', 'K 1,1 1 1', 'K _ _ _', 'K 1,0,1 1,1,1 1,1,0']


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'xferrecs', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/xferrecs.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    global TAB
    lair, text = lair_copy()
    TAB = read_tables(text)
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    err = sum(e == 'ERR' for e in expect)
    nest = {k: sum(f'"{k}":[{{' in e for e in expect) for k in ('steers', 'attachments', 'runs', 'launches', 'priorUsage')}
    nest.update({k: sum(f'"{k}":{{' in e for e in expect) for k in ('execution', 'cut', 'requested', 'direct', 'target', 'contract')})
    print(f'judged: {len(cases)} cases ({sum(x["p"] == "T" for x in cases)} turns), {err} ERR (transfer-invalid-record); '
          f'outputs holding a non-empty / kept nested part: {nest}')
    return cases, expect


def ask(exe, lines):
    path = WORK / 'lines.txt'
    path.write_text('\n'.join(lines) + '\n')
    p = subprocess.run([str(exe), 'cases', str(path)], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(lines)
    return {line: dict(zip(('hand', 'pruv'), x.split('\t'))) for line, x in zip(lines, got)}, None


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    """returns ((diffs, calls), err); diffs: (lane, case, want, got); guard lines compare hand with Pruv"""
    answers, err = ask(exe, GUARDS)
    if err:
        return None, err
    diffs = [('guard', {'line': l}, a['hand'], a['pruv']) for l, a in answers.items() if a['hand'] != a['pruv']]
    if 'pruv' in lanes:
        consts = [int(x) for x in answers['C']['pruv'].split(',')]
        want = [10, 4, 16, 0] + [len(TAB[t]) for t in TABLES] + [0]
        if consts != want:
            diffs.append(('pruv', {'line': 'C'}, want, consts))
    for lane in lanes:
        got = [None] * len(cases)
        while True:
            hosts = []
            for i, cs in enumerate(cases):
                if got[i] is None:
                    h = Host(answers, lane)
                    try:
                        got[i] = h.turn(cs['v']) if cs['p'] == 'T' else h.delegation(cs['v'])
                    except Need:
                        hosts.append(h)
                    except (KeyError, IndexError, AssertionError, ValueError, TypeError) as e:
                        got[i] = f'HOST-FAIL {e!r}'  # an answer the host cannot read (only seen with mutants)
            missing = sorted(set().union(*(h.missing for h in hosts))) if hosts else []
            if not missing:
                break
            more, err = ask(exe, missing)
            if err:
                return None, err
            answers.update(more)
        diffs += [(lane, cs, want, v) for cs, want, v in zip(cases, expect, got) if v != want]
    return (diffs, len(answers)), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, calls = res
        print(f'rs/{backend}: {len(cases)} cases + {len(GUARDS)} guard lines ({calls} distinct calls), '
              f'{len(diffs)} unexplained differences')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', str(d[2])[:600], '\n   got', str(d[3])[:600], '\n   case', json.dumps(d[1], ensure_ascii=False)[:1200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('num_takes_nan', 'return kind == 2;\n  }\n  if c == 3', 'return kind == 2 || kind == 3;\n  }\n  if c == 3'),
    ('true_any_bool', 'return kind == 4 && member == 1;', 'return kind == 4;'),
    ('oneof_le', 'member < spec / 32', 'member <= spec / 32'),
    ('oneof_no_lower', 'kind == 1 && member >= 0 && member < spec / 32', 'kind == 1 && member < spec / 32'),
    ('list_obj_bit', 'member >= 0 && member / 2 % 2 == 1', 'member >= 0 && member % 2 == 1'),
    ('activity_bit', 'member / 4 % 2 == 1', 'member / 2 % 2 == 1'),
    ('or_null_str', 'return kind == 7 || kind == 1;', 'return kind == 1;'),
    ('required_type', 'if spec / 16 % 2 == 1 && !check_ok(spec, kinds[base + f], members[base + f])',
     'if spec / 16 % 2 == 1 && kinds[base + f] == 0'),
    ('spec_word', '5, 342, 17, 17, 54', '5, 342, 17, 17, 38'),
    ('flag_no_check', 'if check_ok(field_spec(a + f), kinds[f], members[f]) {', 'if kinds[f] != 0 {'),
    ('mask_no_required', '  if !pick_ok(a, len(kinds), kinds, members, 0) {', '  if false {'),
    ('each_index', 'out = vec_push::<i64>(move out, e);', 'out = vec_push::<i64>(move out, base);'),
    ('each_skip_last', 'while base + n <= len(kinds)', 'while base + n < len(kinds)'),
    ('progress_index', '1 - flag(a, turn_kinds, turn_members, 5)', '1 - flag(a, turn_kinds, turn_members, 4)'),
    ('execution_index', 'flag(a, turn_kinds, turn_members, 25)', 'flag(a, turn_kinds, turn_members, 24)'),
    ('group_no_pick', 'if top == 1 && pick_ok(a, len(kinds), kinds, members, 0) {', 'if top == 1 {'),
    ('direct_index', 'flag(a, d_kinds, d_members, 51)', 'flag(a, d_kinds, d_members, 52)'),
    ('target_index', 'flag(r, r_kinds, r_members, 0) == 1', 'flag(r, r_kinds, r_members, 1) == 1'),
    ('run_keep_times', 'if run_ok[i] && contract_ok[i] && times_ok[i] {', 'if run_ok[i] && contract_ok[i] {'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / push spots)
def run_structure():
    """the same fns in the same order, and per fn the same count of loops, output pushes and helper calls"""
    hand = (HERE / 'hand/xferrecs.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        ends = [x for x in (src.find('\nfn ', i + 1), src.find('\npub fn ', i + 1)) if x > 0]
        return src[i:min(ends) if ends else len(src)]
    helpers = ('check_ok(', 'flag(', 'pick_ok(', 'push_flags(', 'push_group(', 'field_spec(', 'table_start(', 'field_count(')
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        hb, rb = hb[hb.index('{'):], rb[rb.index('{', rb.index(')')):]
        rb = re.sub(r'\n\s*(requires|ensures|invariant|decreases)[^\n]*', '', rb)
        h = (hb.count('while '), hb.count('.push('), *(len(re.findall(r'\b' + re.escape(x), hb)) for x in helpers))
        r = (rb.count('while '), rb.count('vec_push'), *(len(re.findall(r'\b' + re.escape(x), rb)) for x in helpers))
        if h != r:
            print(f'  {f}: hand loops/pushes/helper calls {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
CELLS = {'pick_each': 'L 100,000 attachments', 'turn_plan': 'M 1,000 chats x 200 turns', 'run_keep': 'L 100,000 runs'}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for cell, size in CELLS.items():
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'  {cell}: perf failed {p.stderr[-500:]}'); continue
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            h, s = rows[cell + '_hand'], rows[cell + '_pruv']
            print(f"  {cell:<9} {size:<26} pruv {s['median_ns']:>12} hand {h['median_ns']:>12} "
                  f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']}"
                  f"{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
