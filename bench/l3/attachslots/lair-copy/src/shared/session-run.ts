// 대화 실행·첨부 허용 상태의 타입과 정해진 칸의 데이터(리팩토링 4i, docs/notes/refactor-phase4-2026-10-16.md 4i). 판단 함수는 두지 않는다.
import type { BoardClipFrameKind } from './board-video';
import type { SentFrom } from './core-types';
import type { WireText, WireTexts } from './i18n/wire';

/** 한 요청에 붙일 수 있는 첨부 수 */
export const ATTACHMENTS_PER_REQUEST = 16;
/** 영상 장면을 뺀 목록(Session.excludedScenes)의 상한(16×8). 늘리는 길은 빼기 요청뿐이라 거기서 막는다. */
export const EXCLUDED_SCENES_MAX = 128;
/** 분할 칸 최대 수(사용자 결정 2026-09-23). 칸 트리 상한과 여러 대화 보내기 대상 수 상한이 같이 쓴다. */
export const PANES_MAX = 16;
/** 터미널에 한 번에 끌어 놓아 올리는 파일 수(데스크톱·웹 같음). 요청 첨부 한도와 따로 정한 한도다(B-125). */
export const TERMINAL_COPIES_PER_DROP = 16;

export const SESSION_RUN_BLOCK_CODES = ['foreign', 'restart-required', 'folder', 'engine-retired', 'engine-unknown', 'result-unknown', 'ending', 'storage'] as const;
export type SessionRunBlockCode = typeof SESSION_RUN_BLOCK_CODES[number];

export interface SessionRunBlock {
  /** 막는 까닭의 갈래 */
  code: SessionRunBlockCode;
  /** 백엔드 문장 */
  text: string;
  /** 화면 언어로 바꿀 키와 인자(없는 갈래도 있다) */
  i18n?: WireText;
}

export interface SessionRun {
  /** 새 요청 접수와 첨부를 막는 까닭. 없으면 막지 않는다(실행 중이어도 접수는 된다) */
  block?: SessionRunBlock;
  /** 지금 실행에 첨부도 끼워 넣을 수 있는가(실제 실행 대상 엔진 기준) */
  steerFiles: boolean;
  /** 입력창 대기 첨부에 더 붙일 수 있는 수 */
  attachSlots: number;
}

// ---- 문서 이해와 프로젝트 자료(docs/notes/documents-2026-10-03.md, G1)의 읽기 상태 모양(contracts.ts 에서 옮김). 대기 첨부의 읽기 상태를 싣는다. ----

export type DocKindView = 'pdf' | 'docx' | 'xlsx' | 'csv' | 'text' | 'image' | 'unknown' | 'unsupported';
/** 대기 · 읽는 중 · 읽음 · 일부 읽음 · 못 읽음 · 지원 안 함 */
export type DocStateName = 'queued' | 'reading' | 'done' | 'partial' | 'failed' | 'unsupported';
/** 조각·근거가 가리키는 원문 위치. PDF 는 쪽, DOCX 는 블록 번호, XLSX·CSV 는 시트와 셀 범위(행·열은 1부터), 글은 줄, 그림은 전체. */
export type DocLocView =
  | { kind: 'page'; page: number }
  | { kind: 'block'; from: number; to: number }
  | { kind: 'cells'; sheet: string; range: string; row1: number; row2: number; col1: number; col2: number }
  | { kind: 'lines'; from: number; to: number }
  | { kind: 'image' };

/**
 * 읽기 상태 하나(저장하지 않는 표시 상태). 대기 첨부·요청 첨부는 Snapshot.documents.attachments 의 첨부 번호 열쇠로,
 * 프로젝트 자료는 ProjectSourceView.read 로 온다. 앱을 다시 켜면 비어 있다(근거 기록은 Turn.evidence 에 남는다).
 */
export interface DocStateView {
  state: DocStateName;
  kind: DocKindView;
  /** unitI18n 은 unit 의 화면용 키(B-568). 없으면 unit 을 그대로 보인다. */
  progress?: { done: number; total: number; unit: string; unitI18n?: WireText };
  /** 읽지 못한 범위(사람이 읽는 글). state 가 partial 일 때 채운다. */
  missing: string[];
  /** missing 의 화면용 키 짝. 원문 배열과 같은 길이이고 null 은 키 없는 항목이다. 길이가 다르면 읽는 쪽이 버리고 원문을 보인다. */
  missingI18n?: WireTexts;
  /** 읽은 것에 붙는 메모(쪽 안 그림 수, 흐리게 읽음 등) */
  notes: string[];
  /** notes 의 화면용 키 짝(missingI18n 과 같은 규칙) */
  notesI18n?: WireTexts;
  /** failed·unsupported·partial 의 이유 */
  reason?: string;
  /** reason 의 키 + 인자(다국어-6). 앱이 정한 이유일 때만 있고, 없으면 reason 문장을 그대로 보인다. */
  reasonI18n?: WireText;
  chunkCount?: number;
  charCount?: number;
  pages?: number;
  lines?: number;
  blocks?: number;
  sheets?: Array<{ name: string; rows: number; cols: number }>;
  /** 글자 인식(OCR)으로 읽은 쪽·그림 수, 평균 신뢰도(0~100), 흐리게 읽은 수 */
  ocr?: { units: number; confidence: number; blurry: number };
  /** 보관에서 바로 돌려줬다 */
  reused?: boolean;
  cancelled?: boolean;
  finishedAt?: number;
}

// 대화 요청의 첨부와 실행 중 추가 지시(contracts.ts 에서 옮김, docs/notes/delegation-bundle1-2026-10-21.md 감사 고침).
export interface Attachment {
  id: string;
  name: string;
  path: string;
  mode: 'reference' | 'copy';
  size: number;
  sha256?: string;
  createdAt: string;
  /** 일반 영상 파일 첨부의 길이(밀리초). 첨부 때 머리(mp4·mov·m4v)에서 읽는다. 옛 첨부·읽지 못한 형식엔 없다. */
  durationMs?: number;
  /** 원격 기기가 올린 파일로 만든 첨부면 그 올리기 번호. 다시 확정해도 첨부를 또 만들지 않게 첨부와 같은 저장에 남긴다(폰 약속 8.5, 16.3 10번). */
  uploadId?: string;
  /** 영상 캡처에서 뽑은 장면이면 그 묶음 정보. 같은 clipId 의 첨부가 한 묶음이다(docs/notes/b559-clip-attachment-2026-11-02.md D1). 없으면 보통 첨부다. */
  scene?: AttachmentScene;
  /** 엔진에 보낼 때만 만드는 장면 판 첨부면 그 판 정보. 저장하는 첨부에는 없다(src/backend/clip-sheets.ts). */
  sheet?: AttachmentSheet;
  /** 첨부를 붙인 쪽. 'ai' 면 앱 동작 통로(AI 호출)가 붙인 것이고, 없으면 사용자가 올린 첨부다(옛 저장 첨부 호환). 종류 값이다. */
  origin?: 'ai';
}

/** 장면 판 그림 한 장의 정보. cells 는 판의 칸 순서(칸 번호는 1부터)다. */
export interface AttachmentSheet {
  clipId: string;
  durationMs: number;
  video?: string;
  cardId?: string;
  cells: Array<{ number: number; ms: number; kind: BoardClipFrameKind; name: string; path: string }>;
}

/** 영상 캡처 장면 하나의 묶음 정보. clipId 는 보드 넣기 때마다 카드별로 새로 만든 UUID 다. */
export interface AttachmentScene {
  clipId: string;
  /** 영상 안 시각(밀리초) */
  ms: number;
  kind: BoardClipFrameKind;
  /** 영상 전체 길이(밀리초) */
  durationMs: number;
  /** 원본 영상 카드 번호(첨부 때 채움). 옛 첨부엔 없다. */
  cardId?: string;
  /** 첨부 때의 원본 영상 절대 경로. 옛 첨부엔 없다. */
  video?: string;
}

// 활동 줄(contracts.ts 에서 옮김, docs/notes/b568-doc-notes-i18n-2026-11-02.md D9).
/** 활동 펼친 글의 한도: chars 는 detail 글자 수, items 는 detailItemsI18n 항목 수, itemRaw 는 항목 하나의 raw 글자 수. 만드는 쪽·저장 검사·자르는 쪽이 같이 쓴다. */
export const ACTIVITY_DETAIL_LIMITS = { chars: 4000, items: 30, itemRaw: 500 } as const;
/**
 * 요청 실행 중 엔진이 알린 동작 하나(docs/notes/progress-activity-2026-09-23.md).
 * note: 진행 설명, reasoning: 추론 요약, plan: 계획, command: 명령 실행, file-change: 파일 변경,
 * tool: MCP·동적 도구, web-search: 웹 검색, image: 이미지 보기, agent: 보조 에이전트, notice: 다시 시도·모델 변경·문맥 압축 알림
 */
export interface Activity {
  id: string;
  kind: 'note' | 'reasoning' | 'plan' | 'command' | 'file-change' | 'tool' | 'web-search' | 'image' | 'agent' | 'notice';
  /** 명령을 엔진이 해석한 동작. 파일 읽기·검색·파일 목록이 아니면 비운다. */
  action?: 'read' | 'search' | 'list';
  status: 'running' | 'completed' | 'failed' | 'declined';
  /** 한 줄 제목: 설명 첫 줄, 명령, 경로, 도구 이름, 검색어 등 */
  title: string;
  /** 앱이 만든 알림·진행 글의 키 + 인자(다국어-6). 없으면 title 문장을 그대로 보인다. */
  titleI18n?: WireText;
  /** 펼치면 보이는 내용: 출력·변경 내용·인자와 결과·설명 전문·계획 단계 */
  detail?: string;
  detailI18n?: WireText;
  /** detail 의 논리 항목(한 줄씩, 앞 30개). raw 는 원문 한 줄, text 는 그 화면용 키, label 은 번역하지 않는 앞말(자료 이름)이라 줄은 `${label}: ${글}`. detail 은 같은 항목들의 raw 를 이은 글이다. */
  detailItemsI18n?: Array<{ raw: string; text?: WireText; label?: string }>;
  /** 제목이나 내용을 한도에 맞춰 잘랐다. */
  truncated?: boolean;
  exitCode?: number;
  durationMs?: number;
  /** 파일 변경의 추가·삭제 줄 수. 잘리기 전 전체 변경 내용으로 센다. */
  diffStat?: { added: number; removed: number };
  /** 명령이 종료 코드 1을 결과 없음으로 읽어도 되는 검색 프로그램 직접 실행이다. 기록에 넣을 때 앱 서버의 원래 명령으로 한 번 판정한다. 없으면 예외 없음. */
  searchExempt?: boolean;
  /** 엔진 셸 명령이 다른 AI 엔진 CLI 를 모델 실행으로 부르거나 사용자가 등록한 위임 스크립트를 불렀을 때 그 이름(B-51). 기록에 넣을 때 원래 명령으로 한 번 판정한다. 없으면 아님. */
  shellDelegation?: string;
  /** 제목(명령 내용)을 한도나 첫 줄로 줄이면서 뒤를 잃었다. 없으면 잘렸는지 모르는 옛 기록. */
  titleCut?: boolean;
  /** 설명이 진행 영역에만 있고 답 본문으로 보내지 않았다. 없으면 본문에 있었을 수 있다(옛 기록·단계 값 없는 엔진). */
  progressOnly?: boolean;
  /** 도구 기록이 속한 메시지의 설명 번호(Claude 는 한 메시지의 도구 여럿이 같은 설명 앞에 선다). 없으면 묶음을 모르는 옛 기록·다른 엔진(docs/notes/answer-language-2026-10-02.md 감사 K2). */
  noteId?: string;
  /** 사용자에게 묻거나 계획·새로 시작을 넘기는 도구(질문 카드·계획 넘김·새로 시작 예약)인가. 그 직전 글은 진행 줄로 접지 않는다. 없으면 칸을 달기 전 옛 기록이나 칸을 달지 않는 엔진이라 제목으로 본다(B-226). */
  asksUser?: boolean;
  /** AI 가 열어 본 그림 파일 경로(그림 보기·그림 파일 읽기). 화면이 진행 기록에 작게 미리 보인다. 4,096자 이하. */
  imagePath?: string;
  /** 시작 알림(kind notice)이 가리키는 다른 대화 번호. 화면이 "그 대화로 가기" 단추를 붙인다(docs/notes/no-blocking-2026-10-03.md N2). */
  sessionId?: string;
  startedAt: string;
  completedAt?: string;
}

export type KeptState = { kind: 'absent' } | { kind: 'file' | 'exec' | 'link'; blob: string; size: number } | { kind: 'skipped'; why: 'tooBig' | 'notFile' | 'limit' | 'unreadable' };
/** path 는 slot.dir 기준 '/' 구분 상대 경로. before 는 이 요청에서 처음 승인할 때의 상태, after 는 요청 끝 상태(없으면 모름). blob 은 내용 sha256 hex. */
export interface KeptEntry { path: string; before: KeptState; after?: KeptState }
export interface KeptFiles { entries: KeptEntry[]; dropped?: number }

/**
 * 요청의 체크포인트 칸(docs/notes/rewind-branch-2026-10-02.md D1). 앞·뒤 스냅숏 번호와, 남기지 못했으면 그 까닭.
 * 열쇠와 작업 폴더는 그때 값으로 고정한다. 섞임은 같은 범위를 다른 점유(같은 대화의 명령 위임·엔진 터미널·확인 못 한 명령)가 잡았던 경우다.
 */
export interface TurnCheckpoint {
  /** 큰 폴더라 앞 스냅숏을 건너뛴 요청(B-1007). */
  large?: true;
  /** 넓은 범위 폴더(홈 폴더 등)라 앞 스냅숏을 만들지 않은 요청. 화면이 안내 문구를 고르는 종류 값이다. */
  broad?: true;
  /** 큰 폴더에서 승인한 편집 직전에 보관한 파일(B-1007 2단계). 전체 스냅숏이 아니고 before 에 넣지 않는다. */
  kept?: KeptFiles;
  key: string;
  dir: string;
  worktreeId?: string;
  before?: string;
  after?: string;
  beforeMissing?: string;
  afterMissing?: string;
  /** 누락 사유(beforeMissing)의 화면 언어 메타. 원문이 있을 때만 두며 판정·hash 에 쓰지 않는다. */
  beforeMissingI18n?: WireText;
  /** 누락 사유(afterMissing)의 화면 언어 메타. 원문이 있을 때만 두며 판정·hash 에 쓰지 않는다. */
  afterMissingI18n?: WireText;
  mixed?: true;
  /** 동시 실행 이력: 이 요청이 점유한 동안 겹치는 범위에 있던 다른 대화의 쓰기 점유(docs/notes/no-blocking-2026-10-03.md N3). 옛 기록에는 없고 없다고 혼자 돌았다는 뜻은 아니다. */
  concurrent?: Array<{ sessionId: string; holdId: string; kind: 'request' | 'command' | 'terminal'; key: string; temporary?: true }>;
  /** 동시 실행 이력이 50건을 넘어 더 적지 못했다. 켜져 있으면 이력 밖에도 상대가 있다고 보고 peers 가 있는 것과 같게(shared) 다룬다. */
  concurrentOverflow?: true;
  /** 끝날 때 남기는 함께 바뀐 파일 알림(N3): both 양쪽 엔진이 알린 같은 파일, unsure 엔진이 알리지 않은 직접 비교 파일, command·terminal·temporary 파일별 근거 없음. paths 는 앞 5개 절대 경로, more 는 나머지 수. */
  crossEdits?: Array<{ sessionId: string; turnId?: string; title: string; kind: 'both' | 'unsure' | 'command' | 'terminal' | 'temporary'; /** 상대 대화가 임시 대화(종류와 무관). 옛 기록엔 없다 */ temporary?: true; paths?: string[]; more?: number }>;
  /**
   * 앞 스냅숏을 뜰 때 대상 폴더가 Git 저장소였으면 그때의 HEAD 커밋(커밋이 없는 저장소면 없음)과 저장소 최상위 기준 상대 경로(docs/notes/rewind-branch-2026-10-02.md D5 [논쟁 7]).
   * 옛 기록에는 없다. 없으면 다른 모델 실행 비교를 낼 수 없다.
   */
  git?: { head?: string; rel: string };
  /**
   * 이 요청이 체크포인트 안의 파일을 바꿨는가(감사 K13, docs/notes/rewind-branch-2026-10-02.md). 뒤 스냅숏의 변경 기록(앞→뒤)으로 판정한 값이다: yes 변경 경로가 있음,
   * no 앞·뒤가 이어져 있고 변경 경로가 없음. 없으면 모른다(뒤 스냅숏 없음·결과 불명·기록 끊김·옛 기록). 엔진의 파일 도구 요약(Turn.changes)과 달리 셸로 바꾼 것도 잡는다.
   */
  changed?: 'yes' | 'no';
  /**
   * 결과 카드의 바뀐 파일(docs/notes/safe-work-leftovers-2026-10-03.md S1·K1~K4). 요청 끝에 한 번 센 목록이며 "이 요청 동안 폴더에서 관측한 변경"이지 엔진이 바꿨다는 증명이 아니다.
   * 엔진 요약(Turn.changes)과 이미 합쳐져 있다. 앞·뒤 기록이 이 대화·이 요청에 이어져 있을 때만 만든다. 없으면 카드가 엔진 요약을 그대로 쓴다.
   */
  files?: CheckpointFile[];
  /** 100개를 넘어 표시하지 못한 수(정확한 총수가 아니다) */
  filesDropped?: number;
  /** 제외 명세가 잘려 일부 추가·삭제를 확인하지 못함 */
  filesPartial?: true;
}

/**
 * 체크포인트 기준 바뀐 파일 한 줄. path 는 기록 당시 작업 폴더 표기의 절대 경로(K3).
 * source: both 엔진 요약에도 있고 체크포인트에도 있음 / observed 체크포인트에만 있음(요청 중 바뀜) / engine 체크포인트가 다루지 못한 엔진 보고 경로(줄 수는 엔진 값).
 * added·removed 가 없으면 줄 수를 모른다(이진·집계 실패).
 */
export interface CheckpointFile {
  path: string;
  kind: 'added' | 'deleted' | 'modified';
  added?: number;
  removed?: number;
  source: 'both' | 'observed' | 'engine';
  /** 동시 실행 중 다른 대화가 바꿨을 수 있다: 앞·뒤 직접 비교에는 있으나 이 요청의 엔진이 알리지 않은 경로 */
  uncertain?: true;
}

/** 실행 중 추가 지시가 엔진 대화에 들어간 자리. reply 는 그때의 답, messageId 는 Claude 가 알려 준 사슬 메시지 번호다. */
export interface SteerCut { at: string; reply?: string; messageId?: string }

/** 실행 중 지금 요청에 끼워 넣은 추가 지시(docs/notes/steer-queue-2026-09-23.md). */
export interface Steer {
  id: string;
  text: string;
  createdAt: string;
  /** sending: 보내는 중, accepted: 엔진이 받음, delivered: 대화 흐름에 들어갔다고 엔진이 알림, unknown: 응답이 없어 전달 여부 불명 */
  status: 'sending' | 'accepted' | 'delivered' | 'unknown';
  /** 위임 결과 묶음을 넣은 추가 지시면 그 위임 번호들. 이때 text 는 비어 있고 글은 위임 기록에서 다시 만든다(docs/notes/delegation-steer-2026-10-02.md 2번). */
  delivery?: string[];
  /** 위임 결과 묶음을 보낼 때 긴 결과를 잘랐는지(앱 동작 켬 여부). 넘긴 내용 보기가 실제 보낸 글과 같게 다시 조립하는 옵션이다. 없으면 옛 기록(지금 설정을 따른다). */
  deliveryCut?: boolean;
  /** 이 추가 지시와 함께 실행에 넣은 첨부. 지원 엔진만(B-76). */
  attachments?: Attachment[];
  /** 이 추가 지시를 보낸 곳. 끼운 글마다 따로 남긴다(docs/notes/steer-join-origin-2026-10-26.md). 없으면 옛 기록이거나 위임 결과 단계. */
  sentFrom?: SentFrom;
  /** 이 지시가 엔진 대화에 들어간 자리(보낸 글 취소가 지시만 자를 때 쓴다). 위치를 모르면 없다. */
  cut?: SteerCut;
  /** 엔진이 중단과 함께 이 지시를 취소했다고 알림. 답에 들어가지 않았다. status 는 'accepted' 그대로 둔다: 값을 늘리면 저장 검사(store.ts STEER_STATUS)와 옛 판·동기화가 그 대화를 거부한다. */
  cancelled?: true;
}
