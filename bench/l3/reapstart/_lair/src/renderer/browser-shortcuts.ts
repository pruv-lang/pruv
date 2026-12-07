// 브라우저 패널의 키: 패널 활성 추적과 도구줄·주소창 초점 키(docs/notes/browser-shortcuts-2026-11-05.md S1, B-632).
// 페이지에 초점이 있을 때의 키(R·L·Cmd+[ ]·F5·Alt+←→·Esc·확대·개발자 도구)는 데스크톱이 처리한다(새 탭·탭 닫기·탭 전환은 알림으로 여기에 온다). 여기는 페이지 밖(탭줄·도구줄·주소창)이 맡는다.
// 패널 안 국소 키(닫은 탭 다시 열기 ⌘⇧T, 북마크 ⌘D)도 browser-panel.ts 에서 옮겨 왔다(동작은 그대로).
// 이 파일은 keybindings.ts 와 browser-relay-input.ts 가 가져오므로 무거운 화면 모듈을 가져오지 않는다.
import type { PreviewBrowserBridge, PreviewTab } from '../shared/contracts.js';
import { PREVIEW_BROWSER_KEYS, PREVIEW_BROWSER_MENU_KEYS, type PreviewBrowserKey, type PreviewBrowserKeyAction } from '../shared/preview-tab.js';
import { formatKey } from './accelerator.js';
import { MAC_KEYS } from './mac-keys.js';

/** 도구줄·주소창·원격 그림이 받는 브라우저 키 동작(키 표의 동작 이름 전부) */
export type BrowserKeyAction = PreviewBrowserKeyAction;

/** 패널이 넘기는 값·함수. 상태는 읽기 함수로만 받는다. */
export interface BrowserShortcutDeps {
  root: HTMLElement;
  /** 패널 뿌리가 그려지는 문서(별도 창이면 그 창 문서) */
  doc: Document;
  address: HTMLInputElement;
  /** 활성 알림·주소창 초점 요청을 주고받는 다리 */
  bridge(): PreviewBrowserBridge | undefined;
  /** 보이는 탭 */
  tab(): PreviewTab | undefined;
  /** 보이는 탭에 뒤로·앞으로·새로고침·강제 새로고침·멈춤을 보낸다(거절·실패 표시는 패널이 한다) */
  act(action: 'back' | 'forward' | 'reload' | 'reload-hard' | 'stop'): void;
  /** Esc 로 멈출 로딩이 있고 고르기·찾기 중이 아닌가 */
  stoppable(): boolean;
  /** 닫은 탭 다시 열기를 쓸 수 있는가 / 연다 */
  canReopen(): boolean;
  reopen(): void;
  /** 별 단추가 보이는가 / 북마크를 켜고 끈다 */
  canBookmark(): boolean;
  bookmark(): void;
  /** 탭 줄에 그려지는 탭들(다음·이전 탭 순서)과 탭 하나를 보이는 탭으로 고르기 */
  tabs(): PreviewTab[];
  select(tab: PreviewTab): void;
  /** 탭 줄 '+' 단추와 같은 새 탭 / 탭의 닫기 단추와 같은 닫기 */
  newTab(): void;
  closeTab(tab: PreviewTab): void;
  /** 그 탭의 개발자 도구를 열 수 있는가(이 컴퓨터 탭만, 웹·연결한 컴퓨터 탭은 거짓) / 연다 */
  canDevtools(tab: PreviewTab): boolean;
  devtools(tab: PreviewTab): void;
}

let active = false;
let wired: BrowserShortcutDeps | null = null;
/** 마지막으로 배선된 다리. 해제 뒤 활성을 거두는 알림에도 쓴다. */
let lastBridge: (() => PreviewBrowserBridge | undefined) | null = null;

/**
 * 별도 창 문서의 keydown 을 받을 앱 키 처리(keybindings.ts 가 시작 때 정한다). 별도 창의 키는 주 창 window 로 올라가지 않아 넘겨야 한다.
 * keybindings.ts 가 이 파일을 가져오므로 거꾸로 가져오지 않고 등록받는다(순환 방지).
 */
let windowKeyHandler: ((event: KeyboardEvent) => void) | null = null;
export function setWindowKeyHandler(handler: ((event: KeyboardEvent) => void) | null): void {
  windowKeyHandler = handler;
}

const composing = (event: KeyboardEvent): boolean => event.isComposing || event.keyCode === 229;

/** 글을 입력받는 요소인가(주소창 포함). Alt+←→ 가 글 이동 키라 이때는 브라우저 이동으로 쓰지 않는다. */
function typingTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  if (!element || typeof element.tagName !== 'string') return false;
  return element.tagName === 'TEXTAREA' || element.tagName === 'INPUT' || element.isContentEditable;
}

/**
 * 키 하나가 브라우저 동작인가. 맥은 Cmd, 그 밖은 Ctrl 기준이다(R·Shift+R·L, F5·Shift+F5, 맥 Cmd+[ ], 그 밖 Alt+←→, T·W, Shift+] [, 개발자 도구).
 * Ctrl+Tab·Ctrl+Shift+Tab 은 맥에서도 Ctrl 이다. typing 이 참이면 Alt+←→ 는 글 이동이라 동작으로 보지 않는다. 조합 중인 키는 동작이 아니다.
 */
export function browserKeyAction(event: KeyboardEvent, typing: boolean): BrowserKeyAction | null {
  if (composing(event)) return null;
  const key = event.key.toLowerCase();
  const platform = MAC_KEYS ? 'mac' : 'other';
  const command = MAC_KEYS ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  // 키 표(shared/preview-tab.ts)를 읽어 맞춘다. 표의 동작 이름이 곧 BrowserKeyAction 이다.
  for (const action of Object.keys(PREVIEW_BROWSER_KEYS) as BrowserKeyAction[]) {
    for (const row of PREVIEW_BROWSER_KEYS[action] as readonly PreviewBrowserKey[]) {
      if (row.platform && row.platform !== platform) continue;
      if ((row.code ? row.code !== event.code : row.key.toLowerCase() !== key) || Boolean(row.shift) !== event.shiftKey) continue;
      const modOk = row.mod === 'primary' ? command && !event.altKey
        : row.mod === 'primary-alt' ? command && event.altKey
        : row.mod === 'ctrl' ? event.ctrlKey && !event.metaKey && !event.altKey
        : row.mod === 'none' ? !event.ctrlKey && !event.metaKey && !event.altKey
        : event.altKey && !event.ctrlKey && !event.metaKey && !typing;
      if (modOk) return action;
    }
  }
  return null;
}

/** 메뉴 항목 오른쪽에 보이는 단축키 글(운영체제별: 맥 ⌘R, 그 밖 Ctrl+R). browserKeyAction 과 같은 키다. */
export type BrowserMenuKey = keyof typeof PREVIEW_BROWSER_MENU_KEYS;
export function browserMenuKey(name: BrowserMenuKey): string {
  const keys = PREVIEW_BROWSER_MENU_KEYS[name];
  return formatKey(MAC_KEYS ? keys.mac : keys.other, MAC_KEYS);
}

function setActive(value: boolean): void {
  // 데스크톱은 페이지에 초점이 가면 혼자 활성으로 바꾼다(화면은 모른다). 그래서 비활성은 같은 값이어도 패널 밖을 누를 때마다 다시 알린다(사람 누름 빈도라 가볍다).
  if (value === active && value) return;
  active = value;
  try { void Promise.resolve(lastBridge?.()?.setPanelActive?.(value)).catch(() => undefined); } catch { /* 알림 실패는 키 동작만 줄인다 */ }
}

/** 브라우저 패널이 지금 활성인가(마지막으로 누르거나 초점을 준 곳이 패널 안). 앱 키가 브라우저 쪽으로 돌릴지 정할 때 쓴다. */
export function browserPanelActive(): boolean {
  return active && wired !== null;
}

function focusAddress(deps: BrowserShortcutDeps): void {
  deps.address.focus();
  deps.address.select();
}

/** 보이는 탭에서 한 칸 옮긴다(끝에서 처음으로 돈다). 탭이 하나뿐이거나 보이는 탭이 없으면 아무것도 하지 않는다. */
function stepTab(deps: BrowserShortcutDeps, step: 1 | -1): void {
  const list = deps.tabs();
  const shown = deps.tab()?.id;
  const at = list.findIndex(tab => tab.id === shown);
  if (list.length < 2 || at < 0) return;
  const next = list[(at + step + list.length) % list.length];
  if (next) deps.select(next);
}

/** 동작을 한다. 키를 브라우저가 받았으면 true(부른 쪽이 키를 삼킨다), 받지 않으면 false(키·앱 명령을 그대로 둔다). */
function perform(deps: BrowserShortcutDeps, action: BrowserKeyAction): boolean {
  switch (action) {
    case 'address': focusAddress(deps); return true;
    case 'new-tab': deps.newTab(); return true;
    case 'close-tab': {
      // 보이는 탭이 없으면 앱 닫기에 맡긴다. 고정 탭은 닫지 않고 아무것도 안 한다(앱 닫기로 넘기지도 않는다).
      const tab = deps.tab();
      if (!tab) return false;
      if (!tab.pinned) deps.closeTab(tab);
      return true;
    }
    case 'next-tab': stepTab(deps, 1); return true;
    case 'previous-tab': stepTab(deps, -1); return true;
    case 'devtools': {
      // 원격(웹·연결한 컴퓨터)에서는 호스트 컴퓨터에 창이 떠서 쓸모가 없으니 하지 않고 키도 가로채지 않는다(웹 F12 는 사용자 브라우저 몫).
      const tab = deps.tab();
      if (!tab || !deps.canDevtools(tab)) return false;
      deps.devtools(tab);
      return true;
    }
    default: deps.act(action); return true;
  }
}

/** 원격 그림 입력(browser-relay-input.ts)이 같은 키를 처리한다. 패널이 배선돼 있고 브라우저가 받았으면 참을 돌려준다(개발자 도구는 원격에서 받지 않는다). */
export function runBrowserKeyAction(action: BrowserKeyAction): boolean {
  return wired ? perform(wired, action) : false;
}

/** 앱 메뉴·키 명령 → 브라우저 동작(패널 활성일 때). 탭 닫기·다음·이전 탭은 앱 메뉴 가속키라 패널 초점이어도 메뉴 명령으로 온다. */
const COMMAND_ACTIONS: ReadonlyMap<string, BrowserKeyAction> = new Map<string, BrowserKeyAction>([
  ['focus-composer', 'address'], ['session-back', 'back'], ['session-forward', 'forward'],
  ['close-tab', 'close-tab'], ['next-tab', 'next-tab'], ['previous-tab', 'previous-tab'],
]);

/**
 * 앱 명령이 브라우저 패널 활성일 때 브라우저 동작으로 바뀐다: 입력창 초점 → 주소창, 맥 대화 뒤로·앞으로 → 탭 뒤로·앞으로,
 * 탭 닫기·다음·이전 탭 → 브라우저 탭 닫기·전환. 돌렸으면 true, 패널이 활성이 아니거나 브라우저가 받지 않으면 false(부른 쪽이 앱 명령을 그대로 한다).
 */
export function runBrowserCommand(id: string): boolean {
  if (!wired || !active) return false;
  const action = COMMAND_ACTIONS.get(id);
  return action ? perform(wired, action) : false;
}

/** 패널을 그릴 때 한 번 배선한다. 돌려주는 함수가 해제다(리스너·구독을 모두 걷는다). */
export function wireBrowserShortcuts(deps: BrowserShortcutDeps): () => void {
  const { root, doc, address } = deps;
  wired = deps;
  lastBridge = deps.bridge;
  // 패널 활성: 누르거나 초점이 간 곳이 패널 안이면 활성, 밖의 요소면 비활성. 페이지 뷰 누름은 DOM 에 오지 않으므로 focusout 으로는 끄지 않는다.
  const track = (event: Event): void => {
    const target = event.target;
    if (target instanceof Node && target !== doc) setActive(root.contains(target));
  };
  doc.addEventListener('pointerdown', track, true);
  doc.addEventListener('focusin', track, true);
  // 별도 창이면 주 창 문서의 누름·초점도 '패널 밖'이다(root 는 다른 문서라 contains 가 거짓).
  const mainDoc = doc !== document ? document : null;
  mainDoc?.addEventListener('pointerdown', track, true);
  mainDoc?.addEventListener('focusin', track, true);
  // 별도 창이면 그 문서의 keydown 을 앱 키 처리에 넘긴다(Cmd/Ctrl++ 같은 화면 키 표의 확대 키, B-645). 패널 안 키(아래 onKey)가 먼저 처리한다.
  const forwardWindowKey = (event: KeyboardEvent): void => { windowKeyHandler?.(event); };
  if (mainDoc) doc.addEventListener('keydown', forwardWindowKey);
  const onKey = (event: KeyboardEvent): void => {
    if (event.defaultPrevented) return;
    const action = browserKeyAction(event, typingTarget(event.target));
    if (action && perform(deps, action)) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    // 주소창 Esc 는 편집 끝내기다(browser-panel.ts 주소창 처리가 먼저 받았다). 패널 닫기 Esc(panels/viewer.ts)까지 올라가지 않게 받았다고 표시한다(B-643).
    if (event.key === 'Escape' && event.target === address && !composing(event)) {
      event.preventDefault();
      return;
    }
    // Esc 로딩 멈춤: 글 입력칸(주소창 포함)의 Esc 는 각자 처리(주소창은 조합 → 후보 → 편집 끝)하므로 건드리지 않는다.
    if (event.key === 'Escape' && !composing(event) && !typingTarget(event.target) && deps.stoppable()) {
      event.preventDefault();
      deps.act('stop');
      return;
    }
    const mod = event.metaKey || event.ctrlKey;
    // 닫은 탭 다시 열기(⌘⇧T / Ctrl+Shift+T): 패널 안에 초점이 있을 때만 닿는다(전역 단축키 아님).
    if (mod && event.shiftKey && !event.altKey && event.key.toLowerCase() === 't' && !composing(event)) {
      if (!deps.canReopen()) return;
      event.preventDefault();
      event.stopPropagation();
      deps.reopen();
      return;
    }
    // 북마크(⌘D / Ctrl+D): 별 단추가 보일 때만 가로챈다(보이지 않으면 키를 그대로 둔다). 페이지 초점일 때는 주 프로세스가 onBookmarkShortcut 으로 알린다.
    if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'd' && !composing(event) && deps.canBookmark()) {
      event.preventDefault();
      event.stopPropagation();
      deps.bookmark();
    }
  };
  root.addEventListener('keydown', onKey);
  // 데스크톱의 주소창 초점 요청(페이지 초점의 Cmd/Ctrl+L): 보이는 탭 것일 때만.
  const stopFocus = deps.bridge()?.onFocusAddress?.(tabId => { if (deps.tab()?.id === tabId) focusAddress(deps); });
  // 데스크톱의 탭 키 알림(페이지 초점의 새 탭·닫기·다음·이전 탭): 보이는 탭 것일 때만. 페이지에 초점이 있었으니 패널 활성으로 다시 맞춘다.
  const stopTabKey = deps.bridge()?.onTabKey?.(event => { if (deps.tab()?.id === event.tabId) { setActive(true); perform(deps, event.action); } });
  return () => {
    doc.removeEventListener('pointerdown', track, true);
    doc.removeEventListener('focusin', track, true);
    mainDoc?.removeEventListener('pointerdown', track, true);
    mainDoc?.removeEventListener('focusin', track, true);
    if (mainDoc) doc.removeEventListener('keydown', forwardWindowKey);
    root.removeEventListener('keydown', onKey);
    stopFocus?.();
    stopTabKey?.();
    if (wired === deps) wired = null;
    // 다시 그리는 중이면 곧 새 배선이 들어와 활성을 이어받는다. 같은 틀 안에 배선이 없으면 활성을 거둔다.
    queueMicrotask(() => { if (!wired) setActive(false); });
  };
}
