// 위임 규칙 블록(docs/notes/delegation-bundle1-2026-10-21.md D8): 요청 앞 앱 문맥에 요청마다 한 번, 그 요청에 delegate 가 붙을 때만 넣는다(붙일지는 호출자가 판정).
// 해석된 정책(ResolvedPolicy)을 늘 쓴다. policy.active 는 읽지 않는다(정책이 저장되지 않아도 같은 글이 나온다, D9).
import type { EngineId } from '../../shared/core-types';
import { ENGINE_IDS, ENGINE_LABELS, type RequestMode } from '../../shared/contracts';
import { isAcpEngine } from '../../logic/engines';
import { FOLLOWUP_LIMIT } from '../../shared/delegation-types';
import { engineText, type EngineTextEntry, type InstructionLanguage } from '../../shared/engine-text';
import { DEV_RULES_MARKER, ROLE_IDS, roleDefaultMode, type ResolvedPolicy, type RoleId, type RoleTarget, type WorkerModeId } from '../../shared/role-policy';
import type { WorkerCapabilities } from '../../shared/worker-capabilities';
import { abilityLine, effectiveCapabilities } from './capabilities';
import { DELEGATION_TEXT } from './texts';
import { appToolName } from '../app-tool-names';

/**
 * 이 요청의 엔진에 delegate 도구가 실제로 붙는가(어댑터가 앱 도구를 거르는 조건과 같은 규칙, 2026-10-21 시점 파일).
 * - Codex: 조사·계획 모드, 임시 대화, 참여자 실행이면 앱 MCP 도구 목록이 빈다(codex-app-server.ts:163·169). 다만 조사 모드 새 thread 의 동적 도구 예외(READ_MODE_DYNAMIC_APP_TOOLS)에 delegate 가 들어 있어,
 *   동적 도구는 thread 를 시작할 때만 붙으므로 이어 갈 thread 가 아직 없는 요청(newThread)에서만 읽기 모드에도 붙는다. 이어 가는 옛 thread 의 읽기 모드 요청에는 붙지 않는다.
 * - ACP 엔진(opencode·kiro·qwen): 엔진이 그 요청의 initialize 에서 HTTP MCP 를 지원한다고 답해야 붙는다(acp/engine.ts). 호출 시점엔 모르므로 여기서는 붙을 수 있다고 보고, 글은 요청 문맥이 아니라 엔진 입력 appToolsContext 로 가서 엔진 연결이 붙인 때만 쓴다.
 * - Claude·Grok: 앱 도구가 있으면 모드와 상관없이 붙는다(claude-cli.ts:242, grok-acp.ts:671·685 — 조사·계획에서도 앱 도구를 쓴다는 문구가 grok-acp.ts:747). 참여자 실행만 제외(claude-cli.ts:241).
 * - 그 밖의 엔진(agy 등)은 앱 도구를 받지 않는다(service.ts appToolsFor 가 엔진을 거른다).
 * 임시 대화·참여자 실행은 어느 엔진이든 호출자가 앱 도구를 비워 보내므로 여기서도 막는다.
 */
export function delegateOffered(input: { engine: EngineId; mode: RequestMode; temporary?: boolean; participantRun?: boolean; newThread?: boolean }): boolean {
  if (input.temporary || input.participantRun) return false;
  if (input.engine === 'claude' || input.engine === 'grok') return true;
  if (input.engine === 'codex') return input.mode === 'execute' || input.newThread === true;
  // ACP 엔진은 그 요청의 initialize 응답을 본 뒤에야 안다. 글은 만들어 두고 엔진 연결이 앱 도구를 붙일 때만 쓴다(appToolsContext).
  if (isAcpEngine(input.engine)) return true;
  return false;
}

/**
 * 요청 앞에 넣을 위임 규칙 블록. 앱 도구에 delegate 가 있고 그 엔진에 실제로 붙을 때만 만들고, 정책을 읽지 못한 대화(policyInvalid)는 만들지 않는다.
 * 비용은 정책 해석(resolve)과 글 조립뿐이다. 서비스 객체를 받지 않고 필요한 값만 받는다.
 */
export function requestRulesBlock(input: { appTools: { name: string }[] | undefined; mode: RequestMode; requestEngine?: EngineId; temporary?: boolean; policyInvalid: boolean;
  /** 그 대화에 이어 갈 Codex thread 가 아직 없다(새 thread). 읽기 모드 Codex 요청은 이때만 delegate 동적 도구를 받는다. */
  newThread?: boolean;
  main?: { engine: EngineId; model: string; effort?: string }; resolve: () => ResolvedPolicy; language: InstructionLanguage; speedLabel?: SpeedLabel;
  /** 엔진이 실제로 여는 작업자 모드(EngineCapabilities.workerModes, ai_targets 와 같은 값) */
  workerModesOf?: (engine: EngineId) => readonly WorkerModeId[] | undefined }): string | undefined {
  const { main, requestEngine } = input;
  if (!main || !requestEngine || input.policyInvalid || !input.appTools?.some(tool => tool.name === 'delegate')) return undefined;
  if (!delegateOffered({ engine: requestEngine, mode: input.mode, temporary: input.temporary, newThread: input.newThread })) return undefined;
  // Codex 읽기 모드(조사·계획) 요청은 research 로 맡길 수 있는 역할만 싣는 읽기 판 글을 받는다(F7).
  const readOnly = requestEngine === 'codex' && input.mode !== 'execute';
  return delegationRulesBlock({ policy: input.resolve(), main, language: input.language, capabilitiesOf: effectiveCapabilities, engine: requestEngine, ...(readOnly ? { readOnly: true as const } : {}), ...(input.speedLabel ? { speedLabel: input.speedLabel } : {}), ...(input.workerModesOf ? { workerModesOf: input.mode === 'execute' ? input.workerModesOf : (engine: EngineId) => input.workerModesOf!(engine)?.filter(mode => mode !== 'write' && mode !== 'check') } : {}) });
}

// 모델에게만 가는 글(읽기 모드 위임 제한). 정본 texts.ts 가 아니라 이 판정 옆에 둔다.
// verify·high 는 읽기 판 전용 짧은 글이다: 역할 설명의 실제 확인(mode "check") 안내와 빈도 안내의 구현 지시를 뺀다. 쓰기 판 글(texts.ts)은 그대로 쓴다.
const READ_MODE_TEXT: EngineTextEntry<{ line: string; refuse: string; verify: string; high: string }> = {
  ko: { line: /* i18n-keep: 모델에게만 가는 위임 규칙 글 */ '이 요청은 읽기 모드라 research 만 맡길 수 있다.', refuse: /* i18n-keep: 모델에게만 가는 위임 거절 글 */ '이 요청은 읽기 모드라 research 만 맡길 수 있다. mode 를 research 로 하거나 직접 처리한다.',
    verify: /* i18n-keep: 모델에게만 가는 위임 규칙 글(읽기 판 역할 설명) */ '코드 검토(읽어서 하는 검토)',
    high: /* i18n-keep: 모델에게만 가는 위임 규칙 글(읽기 판 빈도 안내) */ '맡길지 정하는 기준: 맡길 수 있는 역할의 일은 크기와 상관없이 먼저 맡기고 메인은 설계·판단·검증을 한다. 여러 파일을 훑거나 10번 넘게 읽을 일은 반드시 맡긴다' },
  en: { line: 'This request is in read mode, so only research can be delegated.', refuse: 'This request is in read mode, so only research can be delegated. Use mode research or do it yourself.',
    verify: 'code review (a review done by reading)',
    high: 'How to decide whether to delegate: delegate work of the delegated roles first regardless of size, and main does design, judgment and verification. Always delegate anything that scans many files or needs more than 10 reads' },
};

/**
 * 읽기 모드(조사·계획) Codex 요청이 research 가 아닌 모드로 맡기려 하면 모델에게 돌려줄 거절 글, 아니면 undefined.
 * 요청한 요청의 실제 실행 엔진·모드(turn.execution)로 판정한다. 사람이 직접 맡긴 위임·사람 재시도는 부르는 쪽이 건너뛴다.
 */
export function readModeDelegationRefusal(input: { engine?: EngineId; requestMode?: RequestMode; delegateMode: string; language: InstructionLanguage }): string | undefined {
  if (input.engine !== 'codex' || (input.requestMode !== 'research' && input.requestMode !== 'plan') || input.delegateMode === 'research') return undefined;
  return engineText(READ_MODE_TEXT, input.language).refuse;
}

/** 역할 대상의 속도 id 를 그 대상 계정 모델 목록의 label 로 바꾼다(못 찾으면 undefined). 계정 해석에 쓰도록 정책의 대표 위임 계정 맵을 같이 준다. */
type SpeedLabel = (target: RoleTarget, delegationAccounts: Partial<Record<EngineId, string | null>> | undefined) => string | undefined;

/** "엔진라벨 모델 강도 · 속도" (계정은 생략, 빈 칸은 건너뛴다) */
function targetLabel(engine: EngineId, model: string, effort?: string, speed?: string): string {
  const base = [ENGINE_LABELS[engine], model, effort].filter(Boolean).join(' ');
  return speed ? `${base} · ${speed}` : base;
}

export function delegationRulesBlock(input: {
  policy: ResolvedPolicy;
  main: { engine: EngineId; model: string; effort?: string };
  language: InstructionLanguage;
  capabilitiesOf: (engine: EngineId, mode: WorkerModeId) => WorkerCapabilities;
  /** 이 글을 읽는 엔진(요청 엔진). 없으면 메인 선택 엔진. 도구 호출 이름을 엔진에 맞춘다. */
  engine?: EngineId;
  speedLabel?: SpeedLabel;
  /** 읽기 모드 요청용 판: research 로 맡길 수 있는 역할만 싣고 쓰기 허용·구현 역할·명령·실제 확인·메인 적용 안내와 개발 프리셋 글을 뺀다. */
  readOnly?: true;
  workerModesOf?: (engine: EngineId) => readonly WorkerModeId[] | undefined;
}): string {
  const { policy, main, language } = input;
  const readerEngine = input.engine ?? main.engine;
  const text = engineText(DELEGATION_TEXT.rules, language);
  const rolesWith = (use: string): RoleId[] => ROLE_IDS.filter(role => policy.roles[role].use === use && (!input.readOnly || roleDefaultMode(role) === 'research'));
  const readText = engineText(READ_MODE_TEXT, language);
  // 읽기 판은 verify 역할 설명에서 실제 확인(mode "check") 안내를 뺀다.
  const names = input.readOnly ? { ...text.names, verify: readText.verify } : text.names;
  const named = (use: string): string => rolesWith(use).map(role => `${role}: ${names[role]}`).join(', ') || text.none;

  // 맡기는 역할마다 대상(비면 자동 = 메인과 같음)을 정한다. 능력 줄이 같은 대상을 보도록 엔진·라벨도 함께 둔다.
  const delegated = rolesWith('delegate').map(role => {
    const targets = policy.roles[role].targets;
    const first = targets[0]?.target;
    const engine = first?.engine ?? main.engine;
    const label = first ? targetLabel(first.engine, first.model, first.effort, first.speed ? input.speedLabel?.(first, policy.rules.delegationAccounts) ?? first.speed : undefined) : targetLabel(main.engine, main.model, main.effort);
    const shown = first ? label + (targets.length > 1 ? text.more(targets.length - 1) : '') : text.auto(label);
    return { role, engine, workerLabel: targetLabel(engine, first ? first.model : main.model), line: `- ${text.roleTarget(role, names[role], shown)}`, mode: roleDefaultMode(role) };
  });

  const lines = [
    text.head,
    input.readOnly && policy.rules.frequency === 'high' ? readText.high : text.frequency[policy.rules.frequency],
    text.contractHow,
    text.receiveHow(appToolName(readerEngine, 'delegate')),
    text.followupHow(FOLLOWUP_LIMIT, appToolName(readerEngine, 'delegate')),
    delegated.length ? `${text.delegateRoles}:\n${delegated.map(item => item.line).join('\n')}` : `${text.delegateRoles}: ${text.none}`,
    `${text.mainRoles}: ${named('main')}`,
    `${text.offRoles}: ${named('off')}`,
    ...(input.readOnly ? [] : [`${text.reviewRounds}: ${policy.rules.reviewRounds} (${text.reviewRoundsMeaning(policy.rules.reviewRounds)})`,
      `${text.writeDelegation}: ${policy.rules.allowWrite ? text.allow : text.deny}`]),
  ];
  if (input.readOnly) lines.push(engineText(READ_MODE_TEXT, language).line);
  if (policy.rules.mainApplies && !input.readOnly) lines.push(text.mainApplies(appToolName(readerEngine, 'apply_delegation')));
  // 개발 프리셋 글(옛 lair-dev·dev-rules)은 구현·쓰기 위임을 안내하므로 읽기 판에는 싣지 않는다. 사용자가 직접 쓴 규칙은 싣는다.
  if (policy.rules.notes && !(input.readOnly && (policy.rules.notes === 'lair-dev' || policy.rules.notes === DEV_RULES_MARKER))) lines.push(`${text.userRules}: ${policy.rules.notes === 'lair-dev' ? text.lairDevRules : policy.rules.notes === DEV_RULES_MARKER ? text.devRules : policy.rules.notes}`);
  if (policy.rules.allowedTargets !== 'all') lines.push(text.targetsLimited);

  // 같은 (엔진·모델 라벨, 능력) 이면 모드를 합쳐 한 줄로 낸다.
  const merged = new Map<string, { label: string; modes: WorkerModeId[]; caps: WorkerCapabilities }>();
  for (const item of delegated) {
    const caps = input.capabilitiesOf(item.engine, item.mode);
    const key = `${item.workerLabel}\n${JSON.stringify(caps)}`;
    const entry = merged.get(key);
    if (!entry) merged.set(key, { label: item.workerLabel, modes: [item.mode], caps });
    else if (!entry.modes.includes(item.mode)) entry.modes.push(item.mode);
  }
  if (merged.size) {
    lines.push(`${text.workers}:`);
    for (const entry of merged.values()) lines.push(`- ${abilityLine(entry, language)}`);
  }
  // 허용된 엔진마다 실제로 맡길 수 있는 모드를 한 줄로(정책 역할 대상 밖의 엔진도 보인다). 읽기 판은 research 만, 쓰기 금지면 write 를 뺀다.
  const modeNames = engineText(DELEGATION_TEXT.ability, language).modeNames;
  const allowed = policy.rules.allowedTargets;
  const engineLines = input.workerModesOf ? ENGINE_IDS.flatMap(engine => {
    if (allowed !== 'all' && !allowed.some(matcher => matcher.engine === engine)) return [];
    const modes = (input.workerModesOf!(engine) ?? []).filter(mode => input.readOnly ? mode === 'research' : mode !== 'write' || policy.rules.allowWrite);
    return modes.length ? [`- ${ENGINE_LABELS[engine]}: ${modes.map(mode => modeNames[mode]).join(', ')}`] : [];
  }) : [];
  if (engineLines.length) lines.push(`${text.engineModes}:`, ...engineLines);
  return lines.join('\n');
}
