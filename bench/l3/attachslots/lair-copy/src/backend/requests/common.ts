// ---- 처리 모듈과 서비스가 같이 쓰는 정의(docs/notes/refactor-phase3-schedules-2026-10-15.md 이동 커밋). service.ts 에서 옮겼다. ----
import type { Turn, TurnStatus } from '../../shared/contracts';
import { redactProviderKeys } from '../provider-accounts';
import { logText } from '../runtime-log';
import { wire, wireLocal, wireOf, WireError, type WireText } from '../../shared/i18n/wire';

/** 서버 갱신 중 유지보수 상태가 새 실행을 거절할 때의 문장. */
export const MAINTENANCE_TEXT = '서버를 갱신하는 중이라 지금은 새 요청을 받지 않습니다. 끝나면 다시 보내세요.';
export const TEMPORARY_UNAVAILABLE = '임시 대화에서는 쓸 수 없습니다.';

export const message = (error: unknown): string => error instanceof Error ? error.message : String(error);

export const RUNNING = new Set<TurnStatus>(['running', 'waiting-approval', 'stopping']);
const ENDED = new Set<TurnStatus>(['completed', 'failed', 'unknown', 'interrupted']);

/** 중지를 포함한 가장 최근 끝난 요청. 변경 알림마다 모든 대화를 훑으므로 목록을 복사하지 않고 뒤에서부터 찾는다(service.ts 에서 옮김). */
export function latestEnded(turns: Turn[]): Turn | undefined {
  for (let index = turns.length - 1; index >= 0; index--) if (ENDED.has(turns[index].status)) return turns[index];
  return undefined;
}

/**
 * 기록 저장 막힘 글(빈 글이면 막힘 없음). 서비스가 하나 들고 처리 모듈은 읽기 함수로 받는다(docs/notes/refactor-phase7-2026-10-16.md 로그 설계 3).
 * 처음 막히거나 까닭이 바뀌거나 풀릴 때만 로그에 한 줄(같은 까닭이 되풀이돼도 줄이 늘지 않음).
 */
export class StorageFault {
  private text = '';
  private i18n: WireText | undefined;
  get error(): string { return this.text; }
  get errorI18n(): WireText | undefined { return this.i18n; }
  /** 영어 화면용 까닭. 전송 키가 실려 있으면 영어로 그리고, 아니면 error 그대로. */
  get errorEn(): string { return this.i18n ? wireLocal(this.i18n, this.text, 'en') : this.text; }
  set(fault: unknown): void {
    const text = typeof fault === 'string' ? fault : message(fault);
    this.i18n = text && typeof fault !== 'string' ? wireOf(fault) : undefined;
    if (text === this.text) return;
    this.text = text;
    if (text) console.warn(`기록 저장 막힘 · ${logText(text)}`);
    else console.log('기록 저장 막힘 풀림');
  }
}

/**
 * 저장 다시 시도를 막을 대화가 있으면 그 제목을 담아 던진다(B-239, docs/notes/b239-retry-save-2026-10-20.md).
 * 다시 시도는 보관 결과의 대화 객체를 보관 사본으로 바꾸므로, 그 대화에 살아 있는 실행·끝 처리·보내기 준비가 있을 때만 막는다.
 * 다른 대화의 실행·질문 대기는 막지 않는다. 거절은 다시 시도의 try 밖에서 불러야 전송 키가 그대로 간다.
 */
export function refuseBusyRetrySave(pending: Iterable<{ session: { id: string; title: string } }>, busy: (sessionId: string) => boolean, titleOf: (sessionId: string) => string | undefined): void {
  for (const saved of pending) if (busy(saved.session.id)) throw new WireError(wire('wireWork.retrySave.busy', { title: titleOf(saved.session.id) ?? saved.session.title }));
}

/** 목록에 보일 첫 줄. 마크다운 제목·목록 표시는 뗀다. */
export function firstLine(text: string | undefined, maximum = 200): string {
  // 연결 계정 키는 자르기 전에 가린다. 자른 뒤 가리면 키 앞부분이 남는다(docs/notes/provider-accounts-2026-10-03.md 고침 확인 3).
  const line = redactProviderKeys(text ?? '').split('\n').map(item => item.trim()).find(Boolean) ?? '';
  const plain = line.replace(/^(#{1,6}\s+|[-*>]\s+|\d+\.\s+)/, '').replace(/\*\*/g, '').trim();
  return plain.length > maximum ? `${plain.slice(0, maximum)}…` : plain;
}

/** 새 대화 제목 자르기(B-722). 공백을 한 칸으로 줄이고, 넘으면 단어 사이에서 자른다. 공백이 앞쪽 절반이면 글자 수에서 자르되 서로게이트 쌍은 가르지 않는다. 말줄임표는 없다. */
export function cutTitle(text: string, max = 48): string {
  const plain = text.replace(/\s+/g, ' ').trim();
  if (plain.length <= max) return plain;
  const space = plain.slice(0, max + 1).lastIndexOf(' ');
  if (space > max / 2) return plain.slice(0, space).trimEnd();
  const last = plain.charCodeAt(max - 1);
  return plain.slice(0, last >= 0xd800 && last <= 0xdbff ? max - 1 : max).trimEnd();
}

/** 대화·프로젝트·요청 번호의 모양(randomUUID 형식). 서비스와 처리 모듈의 입력 검사가 같이 쓴다. */
export const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;

/** 요청 일부 읽기(session-turns)의 입력 검사. turnIds 가 없으면 무엇이 빠졌는지, 모양이 틀리면 잘못된 요청으로 알린다. */
export function assertTurnsRequest(sessionId: unknown, turnIds: unknown): asserts sessionId is string {
  if (turnIds === undefined || turnIds === null) throw new WireError(wire('wireRequests.comments.turnIdsMissing'), 'turnIds(요청 번호 목록)가 필요해. 번호는 history.find-in-session 으로 찾을 수 있어.');
  if (typeof sessionId !== 'string' || !identifier.test(sessionId) || !Array.isArray(turnIds) || !turnIds.length || turnIds.length > 1000
    || turnIds.some(id => typeof id !== 'string' || !identifier.test(id))) throw new WireError(wire('wireRequests.comments.badRequest'), '잘못된 요청이야.');
}
