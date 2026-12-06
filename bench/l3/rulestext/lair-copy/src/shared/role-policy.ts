/**
 * 역할별 위임 정책의 모양·병합·프리셋(docs/notes/role-policy-2026-10-05.md 설계 1~4절, 논쟁 3·4번).
 * 순수 함수만 둔다. 대상이 지금 쓸 수 있는지 판정하고 고르는 일은 실행부(src/backend/role-policy-resolve.ts)가 한다.
 * 화면 글은 사전(src/shared/i18n/policy.ts)에 있고 이 파일에는 번호만 둔다.
 */
import type { EngineId } from './core-types';

/** 기본 6 + 선택 3(설계 1절). 순서는 화면 표 순서다. */
export const ROLE_IDS = ['research', 'design', 'implement', 'verify', 'review', 'chores', 'debate', 'docs', 'translate'] as const;
export type RoleId = typeof ROLE_IDS[number];
export const OPTIONAL_ROLES: ReadonlySet<RoleId> = new Set<RoleId>(['debate', 'docs', 'translate']);

/** delegate 맡김, main 메인이 직접(위임 도구가 그 역할을 받으면 거절), off 끔(선택 역할). */
export type RoleUse = 'delegate' | 'main' | 'off';
export const ROLE_USES: readonly RoleUse[] = ['delegate', 'main', 'off'];

/** 작업자 모드. 실행부 WorkerMode 와 같은 글자다. */
export type WorkerModeId = 'research' | 'generate' | 'write' | 'check';

/** 대상 하나. 엔진·모델·강도는 한 묶음으로 바뀐다(논쟁 3번: 아래 층이 대상을 적으면 통째로 교체). account 는 그 엔진의 추가 계정 번호이고 대상과 한 묶음이다(없으면 기본 계정, 실행부 기본값 규칙은 role-policy-resolve). */
export interface RoleTarget { engine: EngineId; model: string; effort?: string; account?: string; /** 속도 등급 id(그 계정 모델이 알린 speeds 의 id). 허용 대상(TargetMatcher)에는 넣지 않는다. 없으면 엔진 기본 속도. */ speed?: string }

/** 역할 한 칸. 칸이 없으면(undefined) 위 층을 물려받고, null 이면 그 층에서 명시로 비운다(논쟁 3번). */
/** targets 는 순서가 넘김 차례다(개수 상한 없음). 아래 층이 적으면 통째로 교체, null 은 명시로 비움. */
/** 위임 정책 하나의 직렬화 크기 상한(바이트). 목록 개수는 제한하지 않는다. set-role-policy 는 넘는 요청을 거절하고, 로더는 자르지 않고 그 정책 전체를 읽기 실패로 둔다. */
export const ROLE_POLICY_MAX_BYTES = 256 * 1024;

/** 허용 대상 한 줄. engine 만 필수이고 적은 칸만 일치를 본다(model·effort·account 생략 = 그 칸은 아무 값). */
export interface TargetMatcher { engine: EngineId; model?: string; effort?: string; account?: string }
export interface RoleEntry {
  use?: RoleUse;
  // AI 앱 동작 인자 형식은 깊이 상한 때문에 이 배열의 항목 모양이 비어 나온다(scripts/build-app-actions.mjs MAX_DEPTH). 그래서 문서 주석에 항목 칸을 적는다(RoleTarget).
  /** 넘김 차례의 대상 목록; 한 줄은 {engine, model, effort?, account?, speed?} */
  targets?: RoleTarget[] | null;
  /**
   * 옛 저장 형식(1순위·2순위 칸). 칸이 없으면 위 층을 물려받고 null 이면 그 칸만 비우며 값이 있으면 그 칸만 바꾼다.
   * 읽기만 하고 되돌려 쓰지 않는다: resolvePolicy 가 층을 위에서부터 칸별로 풀고, 편집기에서 그 층을 저장하면 targets 로만 저장된다. targets 가 있으면 무시한다.
   */
  first?: RoleTarget | null;
  second?: RoleTarget | null;
}

/** 한 층이 적은 대상 칸: targets 는 통째 교체, first·second 는 옛 칸(undefined 상속, null 그 자리 비움). */
export interface LayerSlots<T> { targets?: readonly T[] | null; first?: T | null; second?: T | null }

/**
 * 층들을 위에서부터 자리(빈 자리 포함)를 유지한 채 병합하고, 마지막에 빈 자리를 빼 목록으로 바꾼다. 실행부 resolvePolicy 와 편집기 변환이 함께 쓴다.
 * targets 를 적은 층은 자리를 통째로 바꾸고, 옛 칸만 적은 층은 0번·1번 자리만 덮는다.
 */
export function mergeRoleSlots<T>(base: readonly T[], layers: readonly LayerSlots<T>[]): T[] {
  let slots: (T | null)[] = [...base];
  for (const layer of layers) {
    if (layer.targets !== undefined) { slots = [...(layer.targets ?? [])]; continue; }
    if (layer.first !== undefined) slots[0] = layer.first;
    if (layer.second !== undefined) slots[1] = layer.second;
  }
  for (let index = 0; index < slots.length; index++) slots[index] ??= null;
  return Array.from(slots).filter((slot): slot is T => slot !== null && slot !== undefined);
}

export type DelegationFrequency = 'low' | 'normal' | 'high';
export interface RoleRules {
  /** 위임 빈도. 메인에게 주는 안내 문장의 세기만 정한다(설계 6절). */
  frequency: DelegationFrequency;
  /** 묶음당 감사 횟수. 2 는 감사 1 + 고침 확인 1. 안내 문장에만 쓴다. */
  reviewRounds: 0 | 1 | 2;
  /** 쓰기 위임 허용. 끄면 실행부가 쓰기 위임을 거절한다. */
  allowWrite: boolean;
  /** 메인 대화가 apply_delegation 으로 쓰기 위임 후보 적용을 예약할 수 있나(기본 끔, 일반 개발 프리셋도 켜지 않음). */
  mainApplies: boolean;
  /** 위임으로 고를 수 있는 대상. 'all' 전부, 빈 배열 전부 금지, 목록이면 그 중 하나와 맞는 대상만(생략 = 위 층을 물려받음). */
  allowedTargets: 'all' | TargetMatcher[];
  /** 사용자 규칙 문장. 메인 안내에 그대로 붙는다. */
  notes: string;
  /**
   * 엔진별 대표 위임 계정(docs/notes/delegation-account-2026-10-14.md 7절). 키 없음 = 위 층을 물려받음, null = 위 층 대표를 끊고 기존 규칙,
   * 'default' = 엔진 기본 로그인 고정, 계정 번호 = 그 계정. 엔진 단위로 덮는다(키 단위가 아니다). 대상 줄에 계정을 적었으면 그 줄이 먼저다.
   */
  delegationAccounts?: Partial<Record<EngineId, string | null>>;
}
export const RULE_KEYS: readonly (keyof RoleRules)[] = ['frequency', 'reviewRounds', 'allowWrite', 'mainApplies', 'allowedTargets', 'notes', 'delegationAccounts'];
export const NOTES_MAX = 2000;

export type PresetId = 'save' | 'balanced' | 'best' | 'lair-dev';
export const PRESET_IDS: readonly PresetId[] = ['save', 'balanced', 'best', 'lair-dev'];

/** 한 범위(전역·프로젝트·대화)에 저장하는 정책. 적은 칸만 그 층의 값이다. */
export interface RolePolicy {
  /** 마지막으로 채운 프리셋(표시만). 칸을 손으로 고치면 custom. */
  preset?: PresetId | 'custom';
  roles: Partial<Record<RoleId, RoleEntry>>;
  rules: Partial<RoleRules>;
}

export type PolicyLayer = 'app' | 'global' | 'project' | 'session';
export interface ResolvedSlot { target: RoleTarget; source: PolicyLayer }
export interface ResolvedRole { use: RoleUse; useSource: PolicyLayer; targets: ResolvedSlot[] }
export interface ResolvedPolicy {
  /** 저장된 층이 있음(표시용). 실행·글은 이 값으로 갈리지 않는다. */
  active: boolean;
  roles: Record<RoleId, ResolvedRole>;
  rules: RoleRules;
  ruleSources: Record<keyof RoleRules, PolicyLayer>;
  /** 엔진별 대표 위임 계정을 정한 층(null 로 끊은 층 포함). rules.delegationAccounts 와 같은 엔진 키만 있다. */
  accountSources: Partial<Record<EngineId, PolicyLayer>>;
}

export interface PolicyLayers { global?: RolePolicy | null; project?: RolePolicy | null; session?: RolePolicy | null }

/** 앱 기본 규칙(층 'app'). */
export const APP_RULES: RoleRules = { frequency: 'normal', reviewRounds: 0, allowWrite: true, mainApplies: false, allowedTargets: 'all', notes: '', delegationAccounts: {} };

/** 앱 기본 쓰임(층 'app'): 설계·실제 확인은 메인, 선택 역할은 끔, 나머지는 맡김. 실제 확인은 작업자(Claude·Codex)도 명령 승인을 받아 돌릴 수 있어 편집기에서 맡김으로 고를 수 있고, 앱 기본만 메인 몫으로 둔다. */
export function appUse(role: RoleId): RoleUse {
  if (OPTIONAL_ROLES.has(role)) return 'off';
  return role === 'design' || role === 'verify' ? 'main' : 'delegate';
}

/** 역할을 주고 모드를 안 줬을 때의 모드(설계 4절). */
export function roleDefaultMode(role: RoleId): WorkerModeId {
  if (role === 'implement') return 'write';
  // verify 는 역할만 주면 읽기 검토다. 실제 실행 확인은 mode 'check' 를 명시할 때만이다(delegation-bundle1 D13).
  if (role === 'chores' || role === 'docs' || role === 'translate') return 'generate';
  return 'research';
}

/**
 * 세 층을 앱 기본 위에 차례로 덮는다. 앱 층의 역할 대상은 빈 목록(= auto, 메인과 같은 엔진·계정·모델·강도)이다.
 * 역할은 칸(use·targets) 단위로, 대상은 통째로 덮는다. null 은 그 층에서 비운 것이다.
 */
export function resolvePolicy(layers: PolicyLayers): ResolvedPolicy {
  const order: [PolicyLayer, RolePolicy | null | undefined][] = [['global', layers.global], ['project', layers.project], ['session', layers.session]];
  // 대표 위임 계정만 담은 층은 역할 정책을 켜지 않는다(대표 해석은 active 와 무관하게 적용된다). 빈 정책은 예전처럼 켠다.
  const active = order.some(([, policy]) => Boolean(policy) && !accountsOnly(policy!));
  const roles = {} as Record<RoleId, ResolvedRole>;
  for (const role of ROLE_IDS) {
    const resolved: ResolvedRole = { use: appUse(role), useSource: 'app', targets: [] };
    const steps: LayerSlots<ResolvedSlot>[] = [];
    for (const [layer, policy] of order) {
      const entry = policy?.roles?.[role];
      if (!entry) continue;
      if (entry.use !== undefined) { resolved.use = entry.use; resolved.useSource = layer; }
      const wrap = (value: RoleTarget | null | undefined): ResolvedSlot | null | undefined => value ? { target: { ...value }, source: layer } : value;
      steps.push({ targets: entry.targets === undefined ? undefined : (entry.targets ?? []).map(target => wrap(target)!), first: wrap(entry.first), second: wrap(entry.second) });
    }
    resolved.targets = mergeRoleSlots(resolved.targets, steps);
    roles[role] = resolved;
  }
  const rules = { ...APP_RULES };
  const ruleSources = Object.fromEntries(RULE_KEYS.map(key => [key, 'app'])) as Record<keyof RoleRules, PolicyLayer>;
  // 대표 위임 계정은 엔진 단위로 덮는다. 원본 객체를 고치지 않도록 새 맵을 만든다.
  const delegationAccounts: Partial<Record<EngineId, string | null>> = {};
  const accountSources: Partial<Record<EngineId, PolicyLayer>> = {};
  for (const [layer, policy] of order) {
    for (const key of RULE_KEYS) {
      const value = policy?.rules?.[key];
      if (value === undefined) continue;
      if (key === 'delegationAccounts') {
        for (const [engine, account] of Object.entries(value as Record<string, string | null | undefined>)) {
          if (account === undefined) continue;
          delegationAccounts[engine as EngineId] = account;
          accountSources[engine as EngineId] = layer;
          ruleSources.delegationAccounts = layer;
        }
        continue;
      }
      (rules as unknown as Record<string, unknown>)[key] = Array.isArray(value) ? value.map(item => ({ ...item })) : value;
      ruleSources[key] = layer;
    }
  }
  rules.delegationAccounts = delegationAccounts;
  return { active, roles, rules, ruleSources, accountSources };
}

/** 대표 위임 계정 말고는 아무것도 적지 않은 정책인가(그 층은 역할 정책을 켜지 않는다). 대표 칸이 빈 객체 {} 여도 그렇다(마지막 대표를 지운 뒤). 빈 정책(대표 칸도 없음)은 아니다. */
function accountsOnly(policy: RolePolicy): boolean {
  const rules = policy.rules ?? {};
  if (rules.delegationAccounts === undefined) return false;
  if (Object.keys(policy.roles ?? {}).length) return false;
  return !RULE_KEYS.some(key => key !== 'delegationAccounts' && rules[key] !== undefined);
}

/** 모델 급. 이름으로 짐작한 것이라 화면에 그렇게 적는다(논쟁 12번). */
export type ModelTier = 'cheap' | 'mid' | 'strong';
export function tierOf(model: string): ModelTier {
  const name = model.toLowerCase();
  if (/haiku|luna|mini|flash|fast|terra|small|lite/.test(name)) return 'cheap';
  if (/opus|fable|astra|ultra|max/.test(name)) return 'strong';
  return 'mid';
}

/** 프리셋이 역할마다 정하는 것. 모델은 정하지 않고 급·강도 단계·예시만 둔다(사용자 결정: 템플릿에 모델을 확정하지 않음). */
export interface PresetSlot {
  tier: ModelTier;
  effort?: 'low' | 'medium' | 'high';
  /** 예시(일반 개발 프리셋은 쓰지 않음). 사용자가 이 엔진에서 이름에 pattern 이 든 모델을 쓸 수 있을 때만 그것으로 채운다. */
  example?: { engine: EngineId; pattern: string };
  /** 2순위는 1순위와 다른 엔진에서 고른다. */
  otherEngine?: boolean;
}
export interface PresetRole { use: RoleUse; first?: PresetSlot; second?: PresetSlot }
/** 프리셋은 허용 대상을 정하지 않는다(채워도 아래 층 값을 덮지 않게). */
export interface PresetDef { roles: Record<RoleId, PresetRole>; rules: Omit<RoleRules, 'allowedTargets'> }

const main: PresetRole = { use: 'main' };
const off: PresetRole = { use: 'off' };
/** 새로 고르는 개발 프리셋의 추가 규칙 표식. 엔진 쪽 rules-text 가 지시문 언어 글로 바꾼다. 옛 'lair-dev' 표식은 이미 저장된 정책용으로 남긴다. */
export const DEV_RULES_MARKER = 'dev-rules';

export const PRESETS: Record<PresetId, PresetDef> = {
  save: {
    roles: {
      research: { use: 'delegate', first: { tier: 'cheap', effort: 'low' }, second: { tier: 'cheap', effort: 'low', otherEngine: true } },
      design: main,
      implement: { use: 'delegate', first: { tier: 'mid', effort: 'medium' } },
      verify: { use: 'delegate', first: { tier: 'cheap', effort: 'low' } },
      review: main,
      chores: { use: 'delegate', first: { tier: 'cheap', effort: 'low' } },
      debate: off, docs: off, translate: off,
    },
    rules: { frequency: 'low', reviewRounds: 0, allowWrite: true, mainApplies: false, notes: '' },
  },
  balanced: {
    roles: {
      research: { use: 'delegate', first: { tier: 'cheap', effort: 'low' }, second: { tier: 'mid', effort: 'medium', otherEngine: true } },
      design: main,
      implement: { use: 'delegate', first: { tier: 'mid', effort: 'medium' } },
      verify: { use: 'delegate', first: { tier: 'mid', effort: 'medium' } },
      review: { use: 'delegate', first: { tier: 'strong', effort: 'high' } },
      chores: { use: 'delegate', first: { tier: 'cheap', effort: 'low' } },
      debate: off, docs: off, translate: off,
    },
    rules: { frequency: 'normal', reviewRounds: 1, allowWrite: true, mainApplies: false, notes: '' },
  },
  best: {
    roles: {
      research: { use: 'delegate', first: { tier: 'mid', effort: 'medium' } },
      design: main,
      implement: { use: 'delegate', first: { tier: 'strong', effort: 'high' } },
      verify: { use: 'delegate', first: { tier: 'mid', effort: 'high' } },
      review: { use: 'delegate', first: { tier: 'strong', effort: 'high' }, second: { tier: 'strong', effort: 'high', otherEngine: true } },
      chores: { use: 'delegate', first: { tier: 'cheap', effort: 'low' } },
      debate: { use: 'delegate', first: { tier: 'strong', effort: 'high' }, second: { tier: 'strong', effort: 'high', otherEngine: true } },
      docs: off, translate: off,
    },
    rules: { frequency: 'normal', reviewRounds: 2, allowWrite: true, mainApplies: false, notes: '' },
  },
  // 일반 개발 프리셋(id 는 저장값 호환으로 'lair-dev' 그대로). 규칙 문장은 화면이 사전의 글로 채운다(notes 에 표식만 둔다).
  'lair-dev': {
    roles: {
      research: { use: 'delegate', first: { tier: 'cheap' } },
      design: main,
      implement: { use: 'delegate', first: { tier: 'mid', effort: 'medium' } },
      verify: { use: 'delegate', first: { tier: 'mid', effort: 'medium' } },
      review: { use: 'delegate', first: { tier: 'strong', effort: 'high' } },
      chores: { use: 'delegate', first: { tier: 'cheap', effort: 'low' } },
      debate: { use: 'delegate', first: { tier: 'strong', effort: 'high' } },
      docs: off, translate: off,
    },
    rules: { frequency: 'normal', reviewRounds: 2, allowWrite: true, mainApplies: false, notes: DEV_RULES_MARKER },
  },
};

/** 프리셋 채우기에 쓰는 고를 수 있는 모델 하나. 화면이 엔진의 기본 계정 모델 목록에서 만든다(논쟁 6번). */
export interface AvailableModel { engine: EngineId; model: string; efforts?: string[]; modes: WorkerModeId[] }

/** 강도 단계를 그 모델이 알린 값으로 옮긴다. 모델이 강도를 안 알리면 비운다. */
export function pickEffort(level: 'low' | 'medium' | 'high' | undefined, efforts: string[] | undefined): string | undefined {
  if (!level || !efforts?.length) return undefined;
  if (efforts.includes(level)) return level;
  if (level === 'low') return efforts[0];
  if (level === 'high') return efforts[efforts.length - 1];
  return efforts[Math.floor(efforts.length / 2)];
}

/** 프리셋 한 칸을 고를 수 있는 모델로 채운다. 맞는 모델이 없으면 undefined(화면이 "고를 모델 없음"). */
export function fillSlot(slot: PresetSlot, mode: WorkerModeId, models: AvailableModel[], avoidEngine?: EngineId): RoleTarget | undefined {
  const usable = models.filter(item => item.modes.includes(mode) && (!slot.otherEngine || item.engine !== avoidEngine));
  const example = slot.example
    ? usable.find(item => item.engine === slot.example?.engine && item.model.toLowerCase().includes(slot.example.pattern)) : undefined;
  const chosen = example ?? usable.find(item => tierOf(item.model) === slot.tier)
    ?? (slot.tier === 'cheap' ? usable.find(item => tierOf(item.model) === 'mid') : undefined)
    ?? (slot.tier === 'strong' ? usable.find(item => tierOf(item.model) === 'mid') : undefined);
  if (!chosen) return undefined;
  const effort = pickEffort(slot.effort, chosen.efforts);
  return { engine: chosen.engine, model: chosen.model, ...(effort ? { effort } : {}) };
}

/** 프리셋 전체를 채운 초안. notes 표식 DEV_RULES_MARKER('dev-rules')는 화면이 사전 글로 바꾼다(옛 'lair-dev' 표식도 저장된 정책에 남아 있을 수 있다). 저장 전 미리보기로 보인다. */
export function fillPreset(id: PresetId, models: AvailableModel[], existing?: RolePolicy | null): RolePolicy {
  const def = PRESETS[id];
  const roles: Partial<Record<RoleId, RoleEntry>> = {};
  for (const role of ROLE_IDS) {
    const item = def.roles[role];
    const mode = roleDefaultMode(role);
    const first = item.first ? fillSlot(item.first, mode, models) : undefined;
    const second = item.second ? fillSlot(item.second, mode, models, first?.engine) : undefined;
    const targets = [first, second].filter((target): target is RoleTarget => Boolean(target));
    roles[role] = { use: item.use, targets: item.use === 'delegate' && targets.length ? targets : null };
  }
  // 프리셋은 허용 대상과 대표 위임 계정을 정하지 않으므로 그 층의 기존 값을 복제해 보존한다.
  const rules: Partial<RoleRules> = { ...def.rules };
  const kept = existing?.rules;
  if (kept?.allowedTargets !== undefined) rules.allowedTargets = kept.allowedTargets === 'all' ? 'all' : kept.allowedTargets.map(item => ({ ...item }));
  if (kept?.delegationAccounts !== undefined) rules.delegationAccounts = { ...kept.delegationAccounts };
  return { preset: id, roles, rules };
}
