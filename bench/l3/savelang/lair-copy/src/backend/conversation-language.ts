// 대화의 언어를 읽는 사람별로 둘로 나눈다.
// text: 사람이 읽는 글(화면·카드·활동 줄·알림·저장돼 화면에 보이는 글·대화 제목·내보내기·공유·가져오기).
// engine: 모델이 읽는 글(앱 지시·도구 설명과 스키마·도구 결과·작업자 지시·요약 프롬프트·거절 사유·문맥 머리말). 화면 언어와 상관없이 영어다.
// Session.instructionLanguage 저장 칸은 이 대화의 글 언어다. 저장 칸에는 text 값만 쓴다.
// 되돌림: 앱 데이터 폴더의 instruction-language 파일 내용이 screen 이면 engine 도 text 를 따른다. 켤 때 한 번 읽으므로 앱을 다시 켜야 바뀐다.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Session } from '../shared/contracts';
import { answerLanguageLine, storedInstructionLanguage, type AppliedAnswerLanguage, type InstructionLanguage } from '../shared/engine-text';

export type LanguageSession = Pick<Session, 'instructionLanguage'> | undefined;

export interface ConversationLanguages {
  textLanguageOf: (session: LanguageSession) => InstructionLanguage;
  engineLanguageOf: (session: LanguageSession) => InstructionLanguage;
  /** 엔진 실행 입력(EngineInput·WorkerInput·SummarizeInput)의 두 언어 칸 */
  ofRun: (session: LanguageSession) => { instructionLanguage: InstructionLanguage; textLanguage: InstructionLanguage };
  /** 위임 작업자에게 넣는 답 언어 줄. 맡긴 요청이 없는 직접 위임은 맡긴 글로 적용 언어를 정한다. */
  workerAnswerLine: (calling: { answerLanguage?: AppliedAnswerLanguage } | undefined, session: Session, task: string, earlierId?: string) => string | undefined;
}

export interface ConversationLanguageHost {
  /** 대화가 없을 때 쓰는 새 대화 언어(지금 화면 언어) */
  screen: () => InstructionLanguage;
  /** 앱 데이터 폴더 */
  directory: () => string;
  /** 사용자가 쓴 글 하나의 적용 답 언어 */
  answerFor: (session: Session, text: string) => AppliedAnswerLanguage;
}

function followsScreenMarker(directory: string): boolean {
  try { return readFileSync(join(directory, 'instruction-language'), 'utf8').trim() === 'screen'; } catch { return false; }
}

export function conversationLanguages(host: ConversationLanguageHost): ConversationLanguages {
  let followsScreen: boolean | undefined;
  const textLanguageOf = (session: LanguageSession): InstructionLanguage => session ? storedInstructionLanguage(session.instructionLanguage) : host.screen();
  const engineLanguageOf = (session: LanguageSession): InstructionLanguage => (followsScreen ??= followsScreenMarker(host.directory())) ? textLanguageOf(session) : 'en';
  const ofRun = (session: LanguageSession) => ({ instructionLanguage: engineLanguageOf(session), textLanguage: textLanguageOf(session) });
  const workerAnswerLine: ConversationLanguages['workerAnswerLine'] = (current, session, task, earlierId) => {
    // 다시 맡기기는 계보의 첫 위임(retryOf)을 부른 요청의 답 언어를 따른다. 없으면 지시 글로 정한다.
    const earlier = current || !earlierId ? undefined : session.delegations?.find(item => item.id === earlierId);
    const first = earlier?.retryOf ? session.delegations?.find(item => item.id === earlier.retryOf) ?? earlier : earlier;
    const asked = first ? session.turns.find(turn => turn.id === first.turnId)?.answerLanguage : undefined;
    const applied = current ? current.answerLanguage : asked ?? host.answerFor(session, task);
    return applied ? answerLanguageLine({ ...applied, changedFrom: undefined }, engineLanguageOf(session)) : undefined;
  };
  return { textLanguageOf, engineLanguageOf, ofRun, workerAnswerLine };
}
