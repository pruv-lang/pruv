import type { Session } from '../shared/contracts';
import { logLine } from './app-log';

/** 이어 가기를 delay 뒤로 미룬다. 미룬 시각도 저장해 카드가 지난 시각을 보이지 않게 한다. 저장하지 못해도 타이머는 건다. */
export function postponeRecovery(deps: { save(session: Session): void; changed(): void; arm(delay: number): void }, session: Session, pendingId: string, delay: number): undefined {
  const dueAt = new Date(Date.now() + delay).toISOString();
  const next = structuredClone(session);
  if (next.recovery?.id === pendingId) {
    next.recovery.dueAt = dueAt;
    try { deps.save(next); session.recovery!.dueAt = dueAt; deps.changed(); }
    catch (error) { logLine('backend', `미룬 이어 가기 시각을 저장하지 못했어. ${error instanceof Error ? error.message : String(error)}`); }
  }
  deps.arm(delay);
  return undefined;
}
