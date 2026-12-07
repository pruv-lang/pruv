import type { BrowserFillSection, BrowserProfileKind } from './browser-origins';

/**
 * 미리보기 브라우저 탭 하나(docs/notes/preview-browser-2026-10-02.md D1). 데스크톱이 소유하고 화면은 그대로 그린다.
 * projectKey 는 등록 프로젝트 폴더(작업트리면 원래 프로젝트, 없으면 작업 폴더)이고 저장 공간이 이 값마다 나뉜다. folder 는 탭을 연 실제 작업 폴더다.
 */
export interface PreviewTab {
  id: string;
  projectKey: string;
  folder: string;
  url: string;
  title: string;
  loading: boolean;
  canGoBack: boolean;
  canGoForward: boolean;
  /** 콘솔 오류 수(오류·처리 안 된 예외·실패한 요청) */
  errors: number;
  /** 콘솔에 마지막으로 쌓인 줄의 순번(없으면 칸 없음). 화면은 이 값이 바뀔 때만 콘솔을 다시 받는다(경고·200줄 상한에서 밀려난 줄도 바뀜으로 잡힌다). */
  consoleSeq?: number;
  /** 에이전트가 연 탭이면 주인 대화(조각 2) */
  ownerSessionId?: string;
  /** 사용자 탭을 같이 쓰는 대화(조각 2) */
  sharedSessionId?: string;
  /** 지금 떠 있는 페이지 확인 창(D5) */
  dialog?: { type: 'alert' | 'confirm' | 'prompt' | 'beforeunload'; message: string; defaultPrompt?: string };
  /** 사용자가 이어 갈지 정할 인증서 오류(로컬 주소만, D3) */
  certificate?: { url: string; error: string };
  /** 탭 아래 한 줄 알림(취소한 다운로드·읽기 실패 등) */
  notice?: string;
  /**
   * AI 가 허용하지 않은 바깥 출처로 가려 해 막은 마지막 이동(docs/notes/browser-control-usability-2026-10-27.md C6). 화면은 이 칸으로 문구와 단추를 고른다.
   * id 는 탭 안 순번(단추를 누를 때 데스크톱이 같은 막음인지 다시 본다). canAllow 는 그 탭을 쓰는 AI 시도가 살아 있어 허용 단추를 보일 수 있음.
   */
  blocked?: {
    id: number;
    origin: string;
    kind: 'navigate' | 'redirect' | 'popup';
    canAllow?: true;
    /** file 주소 막힘의 까닭. outside=작업 폴더 밖 파일, popup=폴더 안 파일이지만 새 탭으로는 열지 않음 */
    file?: 'outside' | 'popup';
  };
  /** 마지막으로 보이거나 조작한 시각(밀리초) */
  lastUsed: number;
  /** 에이전트 명령이 이 탭에서 도는 중(D5 보이기) */
  agentActive?: boolean;
  /** 이 탭을 마지막으로 쓴 에이전트 명령의 요청을 연결 창·웹·폰이 보냈다(BrowserCall.remote, B-994). 이 컴퓨터 창은 이 탭의 새 사건에 패널을 저절로 열지 않는다. */
  agentRemote?: true;
  /** 손님 앱에서 로컬 주소를 호스트로 보내는 중일 때 그 포트의 호스트 쪽 듣는 프로세스 이름이나 통로가 거절한 이유(D6) */
  tunnel?: { port: number; process?: string; refused?: string };
  /** 사용자가 고른 화면 폭(CSS px, 조각 6). 없으면 전체 */
  width?: number;
  /** 에이전트가 이 탭을 사람 차례로 넘긴 동안(docs/notes/agent-browser-2026-10-03.md E4). 화면은 그 대화의 대기 중 browser-handoff 승인을 tabId 로 찾아 답한다. */
  handoff?: { sessionId: string; reason: string; approval?: { id: string; turnId: string; attemptId: string } };
  /**
   * 이 탭에서 받은 마지막 내려받기(E5). path 는 그 컴퓨터의 저장 경로다. agent 가 참이면 에이전트가 받은 파일(앱 데이터 대화별 폴더,
   * docs/notes/browser-follow1-2026-10-04.md F4), limit 은 한도를 넘어 취소함. halted 는 진행 중인 사람 내려받기가 멈춘 이유(옛 화면은 무시한다).
   */
  download?: { id: string; name: string; received: number; total?: number; state: 'progress' | 'done' | 'failed' | 'cancelled' | 'limit'; path?: string; agent?: true; halted?: 'paused' | 'interrupted' };
  /**
   * 에이전트가 이 탭에서 마지막으로 실제 실행한 동작(browser-layout-2026-10-11.md E3). point·to 는 보이는 영역 대비 0~1(TurnBrowserStep 의 point 와 같은 기준)이고
   * 단계 기록과 같은 same 판정을 통과했을 때만 있다. 달라졌으면 moved. doc·viewKey 는 그 판정 시점의 문서 세대와 보이는 영역 열쇠(원격 캡처 답의 값과 같아야 그린다).
   */
  agentOp?: {
    sessionId: string; op: string; label: string; outcome: 'done' | 'failed' | 'refused';
    point?: { x: number; y: number }; to?: { x: number; y: number }; moved?: true;
    seq: number; at: number; doc?: number; viewKey?: string;
    /** 같은 요청(시도)에서 이 탭에 실행한 몇 번째 동작인가(막대의 단계 수) */
    step?: number;
  };
  /** 에이전트가 이 탭에서 지금 실행 중인 동작(끝나면 지운다). 입력한 글은 싣지 않는다. step 은 같은 요청에서 몇 번째 동작인가. */
  agentNow?: { sessionId: string; op: string; at: number; step?: number };
  /** AI 가 쓰는 탭에서 앱이 보내지 않은 사람 입력이 들어와 다음 AI 변경 동작이 거절될 상태(E4) */
  userTurn?: true;
  /**
   * 사람이 AI 에게서 이 탭을 넘겨받음(docs/notes/browser-cowork-2026-10-18.md D1). 사람이 돌려줄 때까지 유지된다(읽기·요청 끝으로 안 풀림).
   * starting 은 AI 동작 정리 중(원격 입력 거절), held 는 사람이 조작하는 중. sessionId 는 넘겨받을 때 이 탭을 쓰던 대화.
   */
  takeover?: { sessionId: string; state: 'starting' | 'held' };
  /** 사람 차례가 자동으로 AI 에게 돌아가는 시각(호스트 시계 ms, B-652). 사람 입력이 있으면 늦춰진다. 사람 차례가 아니면 없다. */
  giveBackAt?: number;
  /** 요청이 끝나도 닫지 않을 에이전트 탭(에이전트 open 의 keep, 탭 메뉴 '요청이 끝나도 남기기', D4) */
  keep?: true;
  /** 그 프로젝트 안 0부터 자리(고정 탭이 앞). 탭 목록 소유 쪽이 채운다. */
  order?: number;
  /** 고정한 탭 */
  pinned?: true;
  /** 소리를 끈 탭 */
  muted?: true;
  /** 지금 소리가 나는 탭 */
  audible?: true;
  /** 파비콘(data: 주소, 8KB 이하) */
  favicon?: string;
  /** 안 보이는 탭이 많아 실행 뷰를 버린 탭(논리 탭은 그대로). 보이거나 쓰이면 같은 번호로 다시 열린다. */
  suspended?: true;
  /** 사람이 고른 탭 확대율(1 이 100%). 1 이면 칸이 없다. 저장하지 않는다(docs/notes/browser-basics-2026-10-18.md D1). */
  zoom?: number;
  /** 지금 사람에게 묻는 사이트 기기 권한 요청 하나(탭당 하나, 뒤 요청은 줄 선다, D5). 답은 answerPermission 으로 한다. */
  permission?: { id: string; origin: string; kinds: PreviewSitePermissionKind[] };
}

/** 금고 보관함 상태: ready 쓸 수 있음, no-keyring 안전한 OS 보관함이 없어 저장·채우기 막음, unavailable 지금은 확인하지 못함, waiting 키링 확인이 아직 안 끝남(창의 답 대기, 저장·채우기는 unavailable 처럼 막힘) */
export type PreviewVaultState = 'ready' | 'no-keyring' | 'unavailable' | 'waiting';
/** 금고 목록 한 칸의 보관함 이름(화면 설명용) */
export type PreviewVaultBackend = 'keychain' | 'dpapi' | 'libsecret' | 'kwallet' | 'unknown';
/** 금고 목록(이 컴퓨터 화면 전용). 비밀은 없고 아이디는 평문이다. never 는 '저장을 묻지 않을 출처'. */
export interface PreviewVaultList {
  state: PreviewVaultState;
  backend: PreviewVaultBackend;
  /** password·code 는 비밀번호·2단계 코드가 들어 있는지(값은 없다). 코드만 있는 항목은 password 가 거짓이다(docs/notes/browser-autofill-2026-10-18.md D1). */
  items: { id: string; origin: string; username: string; createdAt: number; lastUsedAt: number | null; password: boolean; code: boolean }[];
  never: string[];
  /** 같은 저장 공간의 프로필(H6). 이름표는 이 컴퓨터 화면에만 보인다. 옛 판 상대는 없다. */
  profiles?: PreviewProfileSummary[];
}

/** 프로필 한 줄(값 없음). kinds 는 값이 든 칸 종류. */
export interface PreviewProfileSummary { id: string; label: string; kinds: BrowserProfileKind[]; rev: number; updatedAt: number; lastUsedAt: number | null }
/** 프로필 값(사람이 고치기 양식을 열 때만 이 컴퓨터 화면으로 온다). 빈 칸은 없다. */
export type PreviewProfileValues = Partial<Record<BrowserProfileKind, string>>;
/** 프로필 저장 입력. id 가 없으면 새로 만들고, 있으면 rev 가 같을 때만 바꾼다. */
export interface PreviewProfileInput { id?: string; rev?: number; label: string; values: PreviewProfileValues }
/** 프로필 저장 결과. 거절 이유 중 changed 는 다른 곳에서 먼저 바뀜, full 은 상한, too-long 은 글자 상한, bad-value 는 나라 코드 등 모양이 틀림. */
export type PreviewProfileSaveResult = { ok: true; id: string } | { ok: false; reason: 'no-keyring' | 'unavailable' | 'broken' | 'full' | 'too-long' | 'bad-value' | 'changed' | 'save-failed' };

/**
 * 2단계 코드 등록(D1·D3·H1). text 는 사람이 붙인 base32 키나 otpauth 주소, tab 은 이 컴퓨터 패널 탭 화면의 QR,
 * file 은 주 프로세스가 여는 그림 고르기 창의 QR. itemId 가 있으면 그 로그인 항목에 붙이고, 없으면 origin(그 탭의 지금 출처)에 코드만 있는 항목을 만든다.
 * username 은 코드만 있는 항목의 계정 이름(비면 otpauth 의 계정 이름).
 */
export interface PreviewCodeInput { source: 'text' | 'tab' | 'file'; text?: string; tabId?: string; itemId?: string; username?: string;
  /** 등록 창이 보여 준 출처. 탭으로 출처를 정할 때 주 프로세스가 QR 캡처·저장 직전의 실제 출처와 대조하고 다르면 changed(감사 830efc80 필수 4). */
  origin?: string }
/** 등록 결과. 성공이면 비밀이 아닌 발급자·계정 이름만 돌려준다. cancelled 는 그림 고르기 창을 닫음. */
export type PreviewCodeResult = { ok: true; id: string; issuer: string; account: string }
  | { ok: false; reason: 'bad-key' | 'not-totp' | 'no-qr' | 'too-big' | 'bad-origin' | 'busy' | 'cancelled' | 'no-keyring' | 'unavailable' | 'broken' | 'full' | 'save-failed' | 'not-found' | 'changed' };

/**
 * 프로필 채우기 사람 미리보기(H3·H4·H5, 이 컴퓨터 화면 전용). planId 는 주 프로세스가 2분 들고 한 번 쓰면 버리는 계획 번호.
 * 구역마다 칸(프로필 칸 종류, 페이지 칸 이름 40자, guessed 는 낱말 추정이라 기본 꺼짐)을 싣는다. chosen 은 기본 구역 순번.
 */
export interface PreviewFillPreview {
  planId: string;
  origin: string;
  sections: { kind: BrowserFillSection; fields: { kind: BrowserProfileKind; name: string; guessed: boolean }[] }[];
  chosen: number;
}
/** 채우기 결과. 실패 code 는 데스크톱 채우기 실패 코드(no-field·changed·uncertain 등). */
export type PreviewFillResult = { ok: true; count: number } | { ok: false; code: string };
/**
 * 이 탭의 금고 상태(로컬 전용 사건, lair:browser-login). logins 는 지금 출처(loginOrigins 가 있으면 그 출처들)의 저장 로그인 수, offer 는 저장 제안 후보(update 면 같은 아이디가 이미 있어 바꾸기).
 * unavailable 이 'no-keyring' 이면 저장 줄 대신 안내를 보인다(제안이 있었지만 OS 보관함이 없어 저장 못 함).
 */
export interface PreviewLoginState {
  tabId: string;
  logins: number;
  /** 지금 출처의 2단계 코드 있는 항목 수, 그 저장 공간의 프로필 수(열쇠 단추 표시용, docs/notes/browser-autofill-2026-10-18.md D7). 옛 판 상대는 없다. */
  codes?: number;
  profiles?: number;
  /**
   * 사람 로그인 채우기 후보 출처들: 이 탭 최상위와, 같은 세션에서 감지 문맥이 있는 자식 틀들의 저장 가능한 출처(중복 없음). logins 는 이 출처들의 저장 로그인 수 합이다.
   * 열쇠 메뉴가 로그인 목록을 이 출처로 거른다. 없으면(옛 판 상대) 최상위 출처만 쓴다. 코드·프로필은 늘 최상위 출처 기준이다.
   */
  loginOrigins?: string[];
  /** loginOrigins 중 암호화되지 않은 http 연결인 출처(루프백 제외). 열쇠 메뉴가 줄에 표시를 붙일 때 쓴다. 없으면 표시할 출처가 없다. */
  insecureOrigins?: string[];
  /** insecure 는 offer.origin 이 암호화되지 않은 http 연결일 때만 true(저장 안내 줄 표시용) */
  offer: { id: string; origin: string; username: string; update: boolean; insecure?: boolean } | null;
  unavailable?: 'no-keyring';
}

/** 사이트별로 묻고 기억하는 기기 권한 종류(D5). 클립보드 쓰기·전체 화면 같은 것은 묻지 않는다. */
export const PREVIEW_SITE_PERMISSION_KINDS = ['camera', 'microphone', 'geolocation', 'notifications', 'clipboard-read', 'midi'] as const;
export type PreviewSitePermissionKind = (typeof PREVIEW_SITE_PERMISSION_KINDS)[number];
/** 기억한 사이트 권한 한 줄. 기억 열쇠는 저장 공간(partition)·출처·종류다. */
export interface PreviewSitePermission { origin: string; kind: PreviewSitePermissionKind; value: 'allow' | 'block' }
/** 권한 묻기 답: once 이번만(그 탭·그 문서 동안), allow·block 기억, dismiss 기억 없이 이번 요청만 거절 */
export type PreviewPermissionAnswer = 'once' | 'allow' | 'block' | 'dismiss';

/** 화면 폭 허용값(CSS px). 메뉴·데스크톱 검사·AI 크기 바꾸기가 모두 이 표를 참조한다. 전체(null)는 표에 없다. */
export const PREVIEW_WIDTHS = { desktop: 1280, tablet: 768, phone: 390 } as const;

/**
 * 브라우저 키 표(데이터만, docs/notes/browser-shortcuts-2026-11-05.md S1). 이벤트와 맞추는 판단은 화면(browser-shortcuts.ts)과 데스크톱(page-basics.ts)이 각자 한다.
 * mod: primary = 맥 Cmd·그 밖 Ctrl 만(Alt 없음), alt = Alt 만, none = 수식키 없음, ctrl = Ctrl 만(맥에서도 Ctrl, Ctrl+Tab),
 * primary-alt = primary 수식키와 Alt 함께(맥 Cmd+Opt). shift 를 생략하면 Shift 없이만 맞는다. platform 을 생략하면 모든 운영체제.
 * code 가 있으면 key 대신 물리 키 코드(event.code)로 맞춘다(맥 Opt 가 글자를 바꾸는 Cmd+Opt+I, Shift 로 글자가 바뀌는 괄호).
 */
export interface PreviewBrowserKey { key: string; shift?: boolean; mod: 'primary' | 'none' | 'alt' | 'ctrl' | 'primary-alt'; platform?: 'mac' | 'other'; code?: string }
export const PREVIEW_BROWSER_KEYS = {
  reload: [{ key: 'r', mod: 'primary' }, { key: 'F5', mod: 'none' }],
  'reload-hard': [{ key: 'r', shift: true, mod: 'primary' }, { key: 'F5', shift: true, mod: 'none' }, { key: 'F5', mod: 'primary', platform: 'other' }],
  address: [{ key: 'l', mod: 'primary' }],
  back: [{ key: '[', mod: 'primary', platform: 'mac' }, { key: 'ArrowLeft', mod: 'alt', platform: 'other' }],
  forward: [{ key: ']', mod: 'primary', platform: 'mac' }, { key: 'ArrowRight', mod: 'alt', platform: 'other' }],
  'new-tab': [{ key: 't', mod: 'primary' }],
  'close-tab': [{ key: 'w', mod: 'primary' }],
  'next-tab': [{ key: 'Tab', mod: 'ctrl' }, { key: ']', code: 'BracketRight', shift: true, mod: 'primary' }],
  'previous-tab': [{ key: 'Tab', shift: true, mod: 'ctrl' }, { key: '[', code: 'BracketLeft', shift: true, mod: 'primary' }],
  devtools: [{ key: 'i', code: 'KeyI', mod: 'primary-alt', platform: 'mac' }, { key: 'i', shift: true, mod: 'primary', platform: 'other' }, { key: 'F12', mod: 'none' }],
} as const satisfies Record<string, readonly PreviewBrowserKey[]>;
export type PreviewBrowserKeyAction = keyof typeof PREVIEW_BROWSER_KEYS;

/** 페이지에 초점이 있을 때 누른 탭 키(새 탭·닫기·다음·이전). 어느 탭이 보이는지는 화면이 알아 주 프로세스가 키만 화면에 알린다. */
export type PreviewBrowserTabKeyAction = 'new-tab' | 'close-tab' | 'next-tab' | 'previous-tab';
export interface PreviewBrowserTabKey { tabId: string; action: PreviewBrowserTabKeyAction }

/** 메뉴 항목 오른쪽에 보이는 단축키 표기(맥/그 밖) */
export const PREVIEW_BROWSER_MENU_KEYS = {
  back: { mac: 'Cmd+[', other: 'Alt+Left' },
  forward: { mac: 'Cmd+]', other: 'Alt+Right' },
  reload: { mac: 'Cmd+R', other: 'Ctrl+R' },
  find: { mac: 'Cmd+F', other: 'Ctrl+F' },
  'zoom-in': { mac: 'Cmd+=', other: 'Ctrl+=' },
  'zoom-out': { mac: 'Cmd+-', other: 'Ctrl+-' },
  'zoom-reset': { mac: 'Cmd+0', other: 'Ctrl+0' },
  'new-tab': { mac: 'Cmd+T', other: 'Ctrl+T' },
  'close-tab': { mac: 'Cmd+W', other: 'Ctrl+W' },
  devtools: { mac: 'Cmd+Alt+I', other: 'Ctrl+Shift+I' },
} as const;

/** 탭 확대 한 단계 이동(D1) */
export type PreviewZoomStep = 'in' | 'out' | 'reset';

/** 페이지 안 찾기(D2). forward 는 방향, next 가 참이면 같은 글의 다음·이전 결과로 가고 거짓이면 새로 찾는다. gen 은 화면이 찾기마다 올리는 세대로 결과에 되돌아온다. */
export interface PreviewFindOptions { forward: boolean; next: boolean; gen: number }
/** 찾기 결과(finalUpdate 만). reset 은 주 문서 이동·탭 닫기·정지로 찾기가 끝나 숫자를 지우라는 뜻이다. */
export interface PreviewFound { tabId: string; gen: number; active: number; matches: number; reset?: true }
/** 페이지에 초점이 있을 때 누른 찾기 단축키(open 은 Cmd/Ctrl+F, next·previous 는 찾는 중일 때 Cmd/Ctrl+G) */
export interface PreviewFindShortcut { tabId: string; action: 'open' | 'next' | 'previous' }

/** 페이지 오른쪽 클릭 메뉴 항목(D3). 있는 것만 온다. */
export const PREVIEW_PAGE_MENU_ITEMS = ['link-new-tab', 'link-copy', 'image-save', 'image-copy', 'selection-copy', 'selection-to-chat', 'back', 'forward', 'reload', 'find', 'inspect'] as const;
export type PreviewPageMenuItem = (typeof PREVIEW_PAGE_MENU_ITEMS)[number];

/**
 * 페이지 메뉴를 열라는 알림. token 은 실행할 때 되돌려 주는 표 열쇠, gen 은 그때의 surface 세대다.
 * x·y 는 화면이 메뉴를 그리는 문서의 CSS px(앱 창 확대율을 반영한 창 자리)이다.
 * copy 는 웹 화면(원격 메뉴)만 싣는다: 링크·선택 글 복사를 이 기기 클립보드에 바로 넣을 글(docs/notes/web-gaps-b2-2026-10-20.md D4).
 */
export interface PreviewPageMenu { tabId: string; token: string; gen: number; x: number; y: number; items: PreviewPageMenuItem[]; copy?: { link?: string; selection?: string } }
/** pageAction 결과: text 는 대화에 넣을 선택 글(10,000자까지), find 는 화면이 찾기 띠를 열라는 뜻 */
export interface PreviewPageActionResult { text?: string; find?: true }

/** 사람 내려받기 목록의 항목 상태(docs/notes/browser-library-2026-10-18.md D1) */
export const PREVIEW_DOWNLOAD_STATES = ['progress', 'paused', 'interrupted', 'done', 'failed', 'cancelled'] as const;
export type PreviewDownloadState = (typeof PREVIEW_DOWNLOAD_STATES)[number];
/**
 * 사람 내려받기 목록의 한 줄. live 는 이번 실행에서 DownloadItem 이 살아 있다는 뜻이고, 다시 켠 뒤 읽은 항목은 live 가 아니다.
 * url 은 8,192자를 넘으면 아예 두지 않는다(자른 주소는 다른 페이지가 되므로). sessionId 는 시작 때 그 탭의 소유(없으면 같이 쓰는) 대화다.
 */
export interface PreviewDownloadEntry {
  id: string; name: string; url?: string; origin: string; path?: string; state: PreviewDownloadState; live: boolean; canResume: boolean;
  received: number; total?: number; startedAt: number; endedAt?: number; missing?: true; sessionId?: string; tabId?: string;
}
/** 목록 동작. show 는 끝난 파일을 폴더에서 보이고, 경로는 주 프로세스 표에서만 꺼낸다(화면은 id 만 보낸다). */
export const PREVIEW_DOWNLOAD_ACTIONS = ['pause', 'resume', 'cancel', 'show', 'remove', 'clear-finished'] as const;
export type PreviewDownloadAction = (typeof PREVIEW_DOWNLOAD_ACTIONS)[number];
/** AI 가 바꿀 수 있는 목록 동작. show 는 셸 판정이라 뺌 */
export const PREVIEW_DOWNLOAD_AI_ACTIONS = ['pause', 'resume', 'cancel', 'remove', 'clear-finished'] as const satisfies readonly PreviewDownloadAction[];
/** 목록 바뀜 알림: 항목 하나가 바뀌었거나(entry), 목록에서 지워졌다(removed) */
export type PreviewDownloadsChange = { projectKey: string; entry: PreviewDownloadEntry } | { projectKey: string; removed: string[] };
/** 목록 동작 결과: gone 없는 id, busy 진행 중이라 지울 수 없음, missing 파일 없음, not-allowed 지금 상태에서 안 되는 동작 */
export type PreviewDownloadControlResult = { ok: true } | { ok: false; reason: 'gone' | 'busy' | 'missing' | 'not-allowed' };

/** 방문 기록의 행위자 거르기·지우기 대상(docs/notes/browser-history-2026-10-18.md H2·H4) */
export const PREVIEW_HISTORY_WHO = ['all', 'user', 'agent'] as const;
export type PreviewHistoryWho = (typeof PREVIEW_HISTORY_WHO)[number];
/** 방문 기록 지우기 기간(1시간·1일·1주·4주·전체) */
export const PREVIEW_HISTORY_RANGES = ['hour', 'day', 'week', 'month', 'all'] as const;
export type PreviewHistoryRange = (typeof PREVIEW_HISTORY_RANGES)[number];
/** 방문 기록 한 줄. 부른 대화가 볼 수 없는 줄은 id·who·at·origin 만 있다(url·title·sid 없음). */
export interface PreviewHistoryEntry { id: string; at: number; who: 'user' | 'agent'; origin: string; url?: string; title?: string; sid?: string }
export interface PreviewHistoryPage { entries: PreviewHistoryEntry[]; nextOffset?: number }
/** 목록 읽기. limit 은 100 까지, viewer 는 주 프로세스가 호출 문맥에서 채운다(화면 인자 아님). */
export interface PreviewHistoryQuery { query?: string; who?: PreviewHistoryWho; offset?: number; limit?: number; viewer?: string; id?: string }
/** 기록 한 쪽 크기와 범위마다 둘 수 있는 줄 수 */
export const PREVIEW_HISTORY_PAGE_LIMIT = 100;
export const PREVIEW_HISTORY_ROW_LIMIT = 10_000;
export type PreviewHistoryDeleteTarget = { ids: string[] } | { range: PreviewHistoryRange; who: PreviewHistoryWho };
export const PREVIEW_HISTORY_DELETE_FAILURES = ['failed', 'bad-request'] as const;
export type PreviewHistoryDeleteResult = { ok: true; removed: number } | { ok: false; reason: (typeof PREVIEW_HISTORY_DELETE_FAILURES)[number] };
export interface PreviewHistorySuggestion { url: string; title: string }
/** kind: visit 새 방문·제목 바뀜, remove 지움(주소창 후보는 remove 일 때만 걷는다) */
export const PREVIEW_HISTORY_CHANGE_KINDS = ['visit', 'remove'] as const;
export interface PreviewHistoryChange { projectKey: string; kind: (typeof PREVIEW_HISTORY_CHANGE_KINDS)[number] }

/** 프로젝트별 북마크(H6). title 은 300자까지. */
export interface PreviewBookmark { id: string; url: string; title: string; addedAt: number }
export const PREVIEW_BOOKMARK_ACTIONS = ['add', 'update', 'remove'] as const;
export type PreviewBookmarkAction =
  | { action: 'add'; url: string; title: string }
  | { action: 'update'; id: string; title?: string; url?: string }
  | { action: 'remove'; id: string };
/** 북마크 거절 이유: full 500개 넘음, too-long 주소 8,192자 넘음, unsupported http·https 아님·아이디·비밀번호 포함, gone 없는 id, duplicate 같은 주소가 이미 있음, failed 닫힌 저장소 등 일반 실패, unavailable 읽지 못한 파일을 지키려고 바꾸기를 막음, save-failed 파일에 쓰지 못해 되돌림 */
export const PREVIEW_BOOKMARK_FAILURES = ['full', 'too-long', 'unsupported', 'gone', 'duplicate', 'failed', 'unavailable', 'save-failed'] as const;
export type PreviewBookmarkControlResult = { ok: true; bookmark?: PreviewBookmark } | { ok: false; reason: (typeof PREVIEW_BOOKMARK_FAILURES)[number] };
export interface PreviewBookmarksChange { projectKey: string; bookmarks: PreviewBookmark[] }

/** 고르기로 집은 요소 하나(docs/notes/preview-browser-2026-10-02.md D4). 페이지에서 온 글이라 화면이 인용 블록으로 넣는다. image 는 요소 크롭(JPEG data URL). */
export interface PreviewPick {
  tabId: string; url: string; at: number; selector: string; tag: string; text: string; html: string;
  styles: Record<string, string>; rect: { x: number; y: number; width: number; height: number }; source?: string; component?: string; image?: string;
}

/** 콘솔 한 줄(D4). network 는 실패한 요청이다. */
export interface PreviewConsoleEntry { seq: number; at: number; level: 'error' | 'warning' | 'exception' | 'network'; text: string; url?: string; line?: number }

/** 주소창 후보(D2). detected 는 터미널 출력에서 찾은 주소(조각 4), ports 는 지금 듣는 작업트리 포트의 주소, recent 는 이 프로젝트 최근 주소. */
export interface PreviewCandidates { detected: string[]; ports: string[]; recent: string[] }

/** 주 창 화면의 CSS px 자리. 데스크톱이 주 창 확대 비율을 곱해 창 DIP 로 바꾼다. */
export interface PreviewBounds { x: number; y: number; width: number; height: number }

/** 브라우저가 그려지는 곳(docs/notes/browser-window-2026-10-13.md 4.3). gen 은 옮길 때마다 오른다. */
export interface PreviewSurfaceState { surface: 'panel' | 'window'; gen: number; preparing: boolean; restore?: true }

/** 별도 창(이 컴퓨터 데스크톱만, 웹·폰에는 없다) */
export interface PreviewBrowserWindowBridge {
  /** 지금 상태. 다시 켤 때 복원할 창이 있으면 처음 한 번 restore:true */
  state(): Promise<PreviewSurfaceState>;
  /** 별도 창 열기 준비. 일회용 창 이름(lair-browser-window- 뒤 무작위 토큰)을 돌려준다. 이미 별도 창이 있거나 준비 중이면 null. restore 면 복원 열기(초점 안 뺏음) */
  request(restore?: boolean): Promise<{ name: string } | null>;
  /** 렌더러가 window.open('about:blank', name) 으로 연 자식 문서를 다 그렸다. 데스크톱이 뷰를 옮기고 확정한 상태를 돌려준다. 등록된 준비 중 창이 없으면 null */
  ready(): Promise<PreviewSurfaceState | null>;
  /** 패널로 돌아오기(창 X 와 같은 함수) */
  giveBack(): Promise<void>;
  /** 별도 창을 초점 없이 앞으로(showInactive+moveTop) */
  front(): Promise<void>;
  /** 별도 창을 주 디스플레이 workArea 안으로(모니터 해제 복구와 같은 함수) */
  toPrimary(): Promise<void>;
  onSurface(handler: (state: PreviewSurfaceState) => void): () => void;
  /** host 창 이동·크기·배율이 바뀌어 자리표를 다시 보내야 할 때 */
  onRelayout(handler: () => void): () => void;
}
