// AI 가 자기 요청 안에서 확정한 프로젝트 폴더 위치·이름 바꾸기를 요청이 끝난 뒤로 미루는 예약(docs/notes/b794-b795-rename-defer-card-args-2026-11-11.md B-794 설계).
// 작업 폴더 옮기기 예약(session-relocation.ts)과 같은 꼴이다. 서비스·app-actions 를 import 하지 않는다(타입만 받는다).
import type { Project, Session, Snapshot } from '../../shared/contracts';
import { WireError, wire, wireLocal, type WireText } from '../../shared/i18n/wire';
import type { RelocatePlan, RelocateProjectRequest, RenameProjectRequest } from '../../shared/requests/project-relocate';
import { samePath } from '../path-compare';
import { wireReason } from '../wire-reason';
import { planRenameTarget } from './rename';
import { checkRelocateInside, planIdOf, relocateBlocks, relocateScope, validateRelocateTarget, type RelocateBlockDeps, type RelocateScopeDeps } from './scope';

/** 요청 끝 재검사·확정이 읽는 칸(requests/project-relocate.ts 의 ProjectRelocateDeps 가 그대로 맞는다. 순환 import 를 피해 여기서 따로 정한다). */
export interface DeferredRelocationDeps extends RelocateScopeDeps, RelocateBlockDeps {
  project(id: string): Project | undefined;
  projects(): Iterable<Project>;
  workspaceRoot(): string | null | undefined;
  dataDirectory(): string;
  commit(plan: RelocatePlan, options?: { rename: true }): Snapshot | Promise<Snapshot>;
  notify(text: string, i18n: WireText): void;
}

/** 예약 하나. plan 은 확정 때 계산한 계획이고 gitTops 는 그때 조회한 Git 최상위다(요청 끝에서는 Git 을 다시 조회하지 않는다). */
export interface DeferredRelocation {
  kind: 'relocate' | 'rename';
  /** 예약한 요청 번호. 그 요청이 끝난 자리에서만 꺼낸다. */
  turnId: string;
  request: RelocateProjectRequest | RenameProjectRequest;
  plan: RelocatePlan;
  gitTops: string[];
}

/** 대화 번호 → 예약(대화마다 하나). 메모리에만 있어 앱을 끄면 사라진다. */
const reserved = new Map<string, DeferredRelocation>();

/** 이 대화의 자기 요청 끝으로 예약한다. 같은 대화가 이미 예약했거나 같은 프로젝트를 다른 대화가 예약했으면 거절한다. */
export function reserveProjectRelocation(sessionId: string, entry: DeferredRelocation): void {
  if (reserved.has(sessionId)) throw new WireError(wire('wireWork.relocate.alreadyScheduled'), '이 프로젝트의 폴더 위치·이름 바꾸기가 이미 요청이 끝난 뒤 하도록 예약되어 있습니다.');
  for (const held of reserved.values()) {
    if (held.plan.projectId === entry.plan.projectId) throw new WireError(wire('wireWork.relocate.alreadyScheduled'), '이 프로젝트의 폴더 위치·이름 바꾸기가 이미 요청이 끝난 뒤 하도록 예약되어 있습니다.');
  }
  reserved.set(sessionId, entry);
}

/** 예약을 지금 상태로 동기 재검사하고 통과한 계획을 돌려준다(await 없음). 실패하면 던진다. */
function recheck(deps: DeferredRelocationDeps, held: DeferredRelocation): RelocatePlan {
  const project = deps.project(held.plan.projectId);
  if (!project) throw new WireError(wire('wireWork.relocate.noProject'), '폴더 위치를 바꿀 프로젝트를 찾을 수 없습니다.');
  const { request } = held;
  if (request.expectFrom === undefined || !samePath(project.path, request.expectFrom)) {
    throw new WireError(wire('wireWork.relocate.changed'), '미리보기 뒤에 프로젝트 폴더 경로가 바뀌어서 위치를 바꾸지 않았습니다. 다시 미리보기를 해 주세요.');
  }
  let to: string;
  let rename: { fromName: string; toName: string } | undefined;
  if (request.kind === 'rename-project') {
    const target = planRenameTarget({ workspaceRoot: deps.workspaceRoot(), dataDirectory: deps.dataDirectory(), projects: deps.projects() }, project, request.name);
    to = target.to;
    rename = { fromName: target.fromName, toName: target.toName };
  } else {
    to = validateRelocateTarget({ projectId: project.id, from: project.path, path: request.path, trust: request.trust === true, broad: request.broad === true },
      { workspaceRoot: deps.workspaceRoot(), dataDirectory: deps.dataDirectory(), projects: deps.projects() });
  }
  const scope = relocateScope(deps, project, to);
  if (request.kind === 'relocate-project') checkRelocateInside(deps, project, scope, { dataDirectory: deps.dataDirectory() });
  const blocks = relocateBlocks(deps, scope, held.gitTops, held.kind);
  if (blocks.length) throw new WireError(wire('wireWork.relocate.blocked'), '지금은 폴더 위치를 바꿀 수 없는 일이 진행 중입니다. 끝난 뒤 다시 시도해 주세요.');
  const planId = planIdOf({ from: scope.from, to, sessionIds: scope.sessionIds, counts: scope.counts, unmanagedWorktrees: held.plan.unmanagedWorktrees, unmanagedUnknown: held.plan.unmanagedUnknown, ...(rename ? { rename } : {}) });
  if (planId !== held.plan.planId) throw new WireError(wire('wireWork.relocate.planChanged'), '미리보기 뒤에 바뀔 내용이 달라져서 위치를 바꾸지 않았습니다. 다시 미리보기를 해 주세요.');
  return { ...held.plan, from: scope.from, to, oldExists: scope.oldExists, counts: scope.counts, sessionIds: scope.sessionIds, blocks, ...(rename ? { rename } : {}) };
}

/**
 * 요청이 끝난 자리에서 이 대화의 예약을 꺼내 동기로 다시 검사하고 곧바로 commit 을 부른다(commit 이 첫 await 전에 관리 점유를 건다).
 * 예약한 요청(turnId)이 끝난 자리에서만 꺼낸다. proceed 가 거짓이면 예약만 버린다. 던지지 않는다. 동기 실패와 commit 의 거절은 대화 제목과 까닭을 앱 알림으로 낸다.
 */
export function afterTurnProjectRelocation(deps: DeferredRelocationDeps, session: Session, turnId: string, proceed: boolean): void {
  const held = reserved.get(session.id);
  if (!held || held.turnId !== turnId) return;
  reserved.delete(session.id);
  if (!proceed) return;
  const fail = (error: unknown): void => {
    const why = wireReason(error);
    const i18n = wire('wireWork.relocate.scheduledFailed', { title: session.title, ...why });
    deps.notify(wireLocal(i18n, why.reason, 'ko'), i18n);
  };
  try {
    const current = recheck(deps, held);
    Promise.resolve(deps.commit(current, held.kind === 'rename' ? { rename: true } : undefined)).catch(fail);
  } catch (error) {
    fail(error);
  }
}
