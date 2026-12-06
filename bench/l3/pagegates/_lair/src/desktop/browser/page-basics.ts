import { app, clipboard, dialog, type BrowserWindow, type Rectangle, type WebContents } from 'electron';
import { randomUUID } from 'node:crypto';
import { writeFile } from 'node:fs/promises';
import { basename, join } from 'node:path';
import { t } from '../../shared/i18n/desktop-browser';
import type { IpcEventChannel } from '../../shared/ipc-channels';
import type { RemoteBrowserFound, RemoteBrowserPageMenu } from '../../shared/preview-bridge';
import { PREVIEW_BROWSER_KEYS, type PreviewBrowserKey, type PreviewBrowserKeyAction, type PreviewFindOptions, type PreviewPageActionResult, type PreviewPageMenuItem, type PreviewTab, type PreviewZoomStep } from '../../shared/preview-tab';
import { humanBasisValid, layoutKey, MENU_SCROLL_EXPRESSION, pageMenuFacts, pageMenuItems, popupEditMenu, sameMenuLayout, type HumanBasis, type PageMenuRecord } from './page-menu';
import { uiLanguage } from '../../shared/i18n/core';
import { wire, WireError } from '../../shared/i18n/wire';
import { withSecretFreeOutput } from './secret-guard';
import { stepZoom } from './zoom';
import { screenContentsOf } from '../targets/screen-page';

/**
 * 사람용 기본 기능(docs/notes/browser-basics-2026-10-18.md): 페이지 단축키·찾기·페이지 메뉴·인쇄·PDF 구역을 preview-browser.ts 에서 옮김.
 * 탭은 이 구역이 읽고 쓰는 칸만 둔 구조 타입으로 받고, 창·화면 알림·탭 만들기 같은 바깥 일은 deps 로 받는다.
 * 고르기·캡처 구역은 옮기지 않았다.
 */

const MENU_WORLD = 1701;
const MENU_SCROLL_MS = 300;
const FIND_TEXT_MAX = 1000;
/**
 * 원격 찾기가 최종 결과를 기다리는 최대 시간. 결과가 오면 바로 답하고, 새 찾기·정지·문서 이동이면 바로 null 로 끝난다.
 * 2초에서 늘렸다: 큰 페이지의 늦은 최종 결과를 버리면 연결 창·웹의 AI 찾기가 늦은 결과(browser-find-result)를 받을 길이 없다(ai-screen-features 3b).
 * 화면의 AI 찾기는 이 답을 기다리지 않고 1.5초 기한에 findId 로 먼저 답하므로(renderer/browser-find.ts), 화면 명령 상한(10초)과 겹쳐도 findId 를 잃지 않는다.
 */
const REMOTE_FIND_WAIT_MS = 10_000;
const REMOTE_MENU_WAIT_MS = 700;
/** 이 컴퓨터 창이 시작한 찾기의 주인. 원격 owner 는 'remote:' 를 붙여 이 값과 겹치지 않게 한다. */
const LOCAL_OWNER = 'local';
const remoteOwner = (owner: string): string => `remote:${owner}`;
/** 원격 오른쪽 메뉴를 막는 항목: 이 컴퓨터 클립보드·개발자 도구를 쓰는 것은 원격에서 만들지 않는다 */
const REMOTE_MENU_HIDDEN: ReadonlySet<PreviewPageMenuItem> = new Set(['image-copy', 'inspect']);

/** 키 표의 동작 중 이 입력에 맞는 것(없으면 null). 표는 shared 에 있고 이벤트와 맞추는 판단은 여기서 한다. */
function tableAction(input: Electron.Input, mac: boolean): PreviewBrowserKeyAction | null {
  const key = input.key.toLowerCase();
  const platform = mac ? 'mac' : 'other';
  const command = mac ? input.meta && !input.control : input.control && !input.meta;
  for (const action of Object.keys(PREVIEW_BROWSER_KEYS) as PreviewBrowserKeyAction[]) {
    for (const row of PREVIEW_BROWSER_KEYS[action] as readonly PreviewBrowserKey[]) {
      if (row.platform && row.platform !== platform) continue;
      if ((row.code ? row.code !== input.code : row.key.toLowerCase() !== key) || Boolean(row.shift) !== input.shift) continue;
      const modOk = row.mod === 'primary' ? command && !input.alt
        : row.mod === 'primary-alt' ? command && input.alt
        : row.mod === 'ctrl' ? input.control && !input.meta && !input.alt
        : row.mod === 'none' ? !input.control && !input.meta && !input.alt
        : input.alt && !input.control && !input.meta;
      if (modOk) return action;
    }
  }
  return null;
}

/** 방문 하나의 행위자와 공개 범위용 대화 id(preview-browser.ts 의 VisitMark 와 같은 모양) */
export interface PageVisitMark { who: 'user' | 'agent'; sid?: string }

/** 이 구역이 읽고 쓰는 탭 칸만 둔 구조 타입(preview-browser.ts 의 Tab 을 그대로 넘긴다) */
export interface PageBasicsTab {
  closed: boolean;
  suspended: boolean;
  shown: boolean;
  covered: boolean;
  viewVisible: boolean;
  remoteLease: object | null;
  doc: number;
  humanGen: number;
  dispatching: number;
  agentInputs: number;
  userZoom: number;
  picking: boolean;
  finding: { requestId: number; doc: number; gen: number; owner: string } | null;
  humanRight: HumanBasis | null;
  menu: PageMenuRecord | null;
  loadFailed?: boolean;
  nextMark: PageVisitMark | null;
  nextMarkAt: number;
  view: { webContents: WebContents; getBounds(): Rectangle };
  info: { id: string; projectKey: string; folder: string; order?: number; notice?: string };
}

/** manager 가 원격 요청에 내놓는 페이지 기능(remote-browser.ts 가 부른다). 탭 번호로 탭을 찾는 일은 만들 때 받은 find 가 한다. */
export interface RemotePageApi {
  find(tabId: string, owner: string, text: string, options: PreviewFindOptions): Promise<RemoteBrowserFound | null>;
  stopFind(tabId: string, owner: string): Promise<void>;
  menu(tabId: string, press: string): Promise<RemoteBrowserPageMenu | null>;
  pdf(tabId: string, forAi?: boolean): Promise<{ name: string; data: Buffer }>;
  /** AI 앱 동작 인쇄: 숨은 탭도 임대·복원·주차를 갖춘 뒤 기본 프린터로 창 없이 인쇄한다. 사람 인쇄(print)의 표시 조건과 별개다. */
  printSilent(tabId: string): Promise<{ ok: boolean; reason?: string }>;
}

/** 탭마다 기억하는 밀려난 찾기 주인 수의 상한(넘으면 가장 오래 전에 넣은 주인부터 지운다) */
const PUSHED_OWNERS_MAX = 32;

/** 한 번 끝나는 기다림 하나: 키가 같은 결과를 받거나 시간이 지나면(null) 끝난다 */
interface Wait<V, K> { key: K; done(value: V | null): void }
/** 원격 오른쪽 누름(down~up 을 묶는 번호)과 그 시점의 근거 */
interface RemotePress { id: string; doc: number; humanGen: number; agentInputs: number }
/** 원격 누름으로 만든 페이지 메뉴(꺼낼 때 만들 때와 같은 상태인지 본다) */
interface RemoteMenu { press: string; token: string; items: PreviewPageMenuItem[]; link?: string; selection?: string; doc: number; humanGen: number; agentInputs: number }
/** 원격 누름으로 만든 tab.menu 기록의 출처 표시: 어느 누름의 것인지와 만들 때의 입력 세대(PageMenuRecord 에 칸을 늘리지 않으려고 기록을 열쇠로 둔다) */
interface RemoteOrigin { press: string; humanGen: number; agentInputs: number }
/** 탭마다 이 구역이 따로 두는 상태(탭 구조를 늘리지 않으려고 WeakMap 에 둔다) */
interface PageState {
  /** 찾기 무효화 세대(문서 이동·정지·닫기 때 모든 주인에게 같이 오른다) */
  epoch: number;
  /** 주인별 밀려남 수: 다른 주인의 새 찾기에 찾기가 밀려난 횟수(0 인 주인은 저장하지 않는다) */
  pushed: Map<string, number>;
  /** 찾기 주인 바뀜 총수(주인을 모르는 옛 판 웹용) */
  ownerChanges: number;
  /** epoch 가 마지막으로 본 문서 세대(null 이면 아직 못 봄) */
  seenDoc: number | null;
  findWait: Wait<{ active: number; matches: number }, number> | null;
  press: RemotePress | null;
  menu: RemoteMenu | null;
  menuWait: Wait<RemoteBrowserPageMenu, string> | null;
}

export interface PageBasicsDeps<T extends PageBasicsTab> {
  send(channel: IpcEventChannel, payload: unknown): void;
  notice(tab: T, text: string): void;
  changed(tab: T): void;
  touch(tab: T): void;
  setUserZoom(tab: T, value: number): Promise<void>;
  /** 에이전트가 쓰는 중이라 사람 기능을 막아야 하는가 */
  agentBusy(tab: T): boolean;
  humanDownloads(tab: T): boolean;
  userMark(tab: T): PageVisitMark;
  createTab(projectKey: string, folder: string, url: string): Promise<T>;
  /** 탭 목록 소유 쪽에서 자리 옮기기만 꺼내 쓴다 */
  tabStore: { move(tab: T, toIndex: number): void };
  snapshot(tab: T): PreviewTab;
  /** 브라우저가 붙어 있는 창(preview-browser.ts 의 host) */
  host(): BrowserWindow;
  /** 별도 창으로 옮길 때마다 오르는 surface 세대를 읽는다(메뉴 읽기 앞뒤로 두 번 비교하므로 값이 아니라 읽기 함수) */
  surfaceGen(): number;
  openDevtools(tab: T): void;
  isWebUrl(url: string): boolean;
  safeDownloadName(name: string): string;
  originOf(url: string): string;
}

export function createPageBasics<T extends PageBasicsTab>(deps: PageBasicsDeps<T>) {
  const { send, notice, changed, touch, setUserZoom, agentBusy, humanDownloads, userMark, createTab, tabStore, snapshot, host, surfaceGen, openDevtools, isWebUrl, safeDownloadName, originOf } = deps;

  /** 한 번 끝나는 짧은 기다림. 시간이 지나면 null 로 끝나고 타이머는 늘 해제한다. */
  async function readWithin(work: Promise<unknown>, ms: number): Promise<unknown> {
    let timer: NodeJS.Timeout | undefined;
    work.catch(() => undefined);
    try { return await Promise.race([work, new Promise<null>(done => { timer = setTimeout(done, ms, null); })]); } finally { clearTimeout(timer); }
  }

  /** 키로 하는 이동(docs/notes/browser-shortcuts-2026-11-05.md S1). navigate 와 같게 사람 방문 표지를 달고, 갈 수 없는 뒤로·앞으로는 아무것도 하지 않는다. */
  function keyNavigate(tab: T, action: 'back' | 'forward' | 'reload' | 'reload-hard'): void {
    const contents = tab.view.webContents;
    if (contents.isDestroyed()) return;
    const history = contents.navigationHistory;
    if (action === 'back' && !history.canGoBack()) return;
    if (action === 'forward' && !history.canGoForward()) return;
    touch(tab);
    tab.info.notice = undefined;
    tab.loadFailed = false;
    tab.nextMark = userMark(tab);
    tab.nextMarkAt = Date.now();
    if (action === 'back') history.goBack();
    else if (action === 'forward') history.goForward();
    else if (action === 'reload') contents.reload();
    else contents.reloadIgnoringCache();
    changed(tab);
  }

  /**
   * 페이지에 초점이 있을 때의 단축키: 찾기(F, 찾는 중이면 G·Shift+G)·확대(=, +, -, 0)·인쇄(P)·새로고침(R, F5)·강제 새로고침(Shift+R, Shift+F5)·
   * 주소창(L)·뒤로·앞으로(맥 Cmd+[ ], 그 밖 Alt+←→)·새 탭(T)·탭 닫기(W)·다음·이전 탭(Ctrl+Tab, Shift+]·[)·개발자 도구(맥 Cmd+Opt+I, 그 밖 Ctrl+Shift+I, F12)·
   * 로딩 멈춤(Esc, 로딩 중이고 고르기·찾기 중이 아닐 때). 앱이 보낸 입력(dispatching)은 호출 전에 걸렀고,
   * 원격 임대 중에도 받지 않는다. 받으면 preventDefault 로 앱 메뉴 단축키를 막고 true.
   */
  /** 탭 뷰가 붙은 창의 화면(webContents)에 키 초점을 준다. 화면이 DOM 초점을 옮기는 단축키 앞에 부른다. */
  function focusHost(): void {
    const contents = screenContentsOf(host());
    if (!contents.isDestroyed()) contents.focus();
  }

  function pageShortcut(tab: T, event: { preventDefault(): void }, input: Electron.Input): boolean {
    if (tab.remoteLease || tab.closed || tab.suspended) return false;
    const mac = process.platform === 'darwin';
    const tabId = tab.info.id;
    // 키 표(shared/preview-tab.ts)에 있는 동작: 새로고침(R·F5)·강제 새로고침·주소창(L)·뒤로·앞으로(맥 Cmd+[ ], 그 밖 Alt+←→)
    const keyed = tableAction(input, mac);
    if (keyed === 'address') {
      event.preventDefault();
      // 키 초점은 지금 페이지 뷰에 있다. 화면 쪽 주소창이 DOM 초점만 받고 친 글은 페이지로 가지 않게 창 화면에 키 초점을 먼저 돌려준다(B-644, Linux).
      focusHost();
      send('lair:browser-focus-address', { tabId });
      return true;
    }
    // 개발자 도구는 주 프로세스가 직접 연다·닫는다(더보기 메뉴와 같은 openDevtools). 열려 있으면 닫는다.
    if (keyed === 'devtools') {
      event.preventDefault();
      if (tab.view.webContents.isDevToolsOpened()) tab.view.webContents.closeDevTools();
      else openDevtools(tab);
      return true;
    }
    // 새 탭·탭 닫기·다음·이전 탭은 어느 탭이 보이는지가 화면 상태라 키만 화면에 알린다. 새 탭은 주소창에 초점을 주므로 창 화면에 키 초점을 먼저 돌려준다.
    if (keyed === 'new-tab' || keyed === 'close-tab' || keyed === 'next-tab' || keyed === 'previous-tab') {
      event.preventDefault();
      if (keyed === 'new-tab') focusHost();
      send('lair:browser-tab-key', { tabId, action: keyed });
      return true;
    }
    if (keyed) { event.preventDefault(); keyNavigate(tab, keyed); return true; }
    if (input.key === 'Escape' && !input.alt && !input.control && !input.meta && !input.shift) {
      if (!tab.view.webContents.isLoading() || tab.picking || tab.finding) return false;
      event.preventDefault();
      tab.view.webContents.stop();
      changed(tab);
      return true;
    }
    if (input.alt) return false;
    if (!(mac ? input.meta && !input.control : input.control && !input.meta)) return false;
    const key = input.key.toLowerCase();
    // 찾기 열기도 화면 쪽 찾기 칸에 초점을 주므로 주소창(L)과 같이 창 화면에 키 초점을 먼저 돌려준다(B-644 같은 경로).
    if (key === 'f' && !input.shift) { event.preventDefault(); focusHost(); send('lair:browser-find-shortcut', { tabId, action: 'open' }); return true; }
    if (key === 'g' && tab.finding) { event.preventDefault(); send('lair:browser-find-shortcut', { tabId, action: input.shift ? 'previous' : 'next' }); return true; }
    if (key === 'p' && !input.shift) { event.preventDefault(); if (printable(tab)) printNow(tab); return true; }
    // 북마크(D): 별 단추와 말풍선은 화면이 그리므로 탭 번호만 알린다(docs/notes/browser-history-2026-10-18.md H7).
    if (key === 'd' && !input.shift) {
      event.preventDefault();
      send('lair:browser-bookmark-shortcut', tabId);
      return true;
    }
    const step: PreviewZoomStep | null = key === '=' || key === '+' ? 'in' : (key === '-' || key === '_') && !input.shift ? 'out' : key === '0' && !input.shift ? 'reset' : null;
    if (!step) return false;
    event.preventDefault();
    void setUserZoom(tab, stepZoom(tab.userZoom, step));
    return true;
  }

  const states = new WeakMap<T, PageState>();
  const remoteMenus = new WeakMap<PageMenuRecord, RemoteOrigin>();
  const remoteOriginOf = (tab: T): RemoteOrigin | undefined => tab.menu ? remoteMenus.get(tab.menu) : undefined;
  /** 원격 누름으로 만든 실행 표(tab.menu)만 지운다. 이 컴퓨터 창에서 연 표는 건드리지 않는다. */
  function dropRemoteMenu(tab: T | undefined): void {
    if (tab && remoteOriginOf(tab)) tab.menu = null;
  }
  function stateOf(tab: T): PageState {
    let state = states.get(tab);
    if (!state) { state = { epoch: 0, pushed: new Map(), ownerChanges: 0, seenDoc: null, findWait: null, press: null, menu: null, menuWait: null }; states.set(tab, state); }
    return state;
  }
  /** 한 번 끝나는 기다림을 연다. release 는 끝날 때(결과·시간 초과 모두) 자기 기다림만 지우고 타이머는 늘 해제한다. */
  function openWait<V, K>(key: K, ms: number, release: (wait: Wait<V, K>) => void): { wait: Wait<V, K>; result: Promise<V | null> } {
    let finish: (value: V | null) => void = () => undefined;
    const result = new Promise<V | null>(resolve => {
      const timer = setTimeout(() => finish(null), ms);
      finish = value => { clearTimeout(timer); release(wait); resolve(value); };
    });
    const wait: Wait<V, K> = { key, done: value => finish(value) };
    return { wait, result };
  }
  /** 찾기 무효화 세대. 문서 세대가 바뀐 걸 처음 볼 때 1 오른다. */
  function findEpoch(tab: T): number {
    const state = stateOf(tab);
    if (state.seenDoc !== null && state.seenDoc !== tab.doc) state.epoch++;
    state.seenDoc = tab.doc;
    return state.epoch;
  }
  /** 원격에 돌려주는 찾기 세대: 공통 세대 + (owner 가 있으면 그 주인의 밀려남 수, 없으면 주인 바뀜 총수). 자기 새 찾기로는 바뀌지 않는다. */
  function findEpochFor(tab: T, owner?: string): number {
    const common = findEpoch(tab);
    const state = stateOf(tab);
    return common + (owner === undefined ? state.ownerChanges : state.pushed.get(remoteOwner(owner)) ?? 0);
  }

  /**
   * 찾기를 멈춘다. reset 이면 화면이 숫자를 지우게 알린다(주 문서 이동·탭 닫기·정지). 뷰가 없는 정지 탭은 알리기만 한다.
   * owner 가 있으면 그 주인의 찾기만 멈춘다. 찾기 무효화 세대는 reset 마다 오르고, 알림은 이 컴퓨터 창이 시작한 찾기일 때만 보낸다.
   */
  function stopFinding(tab: T, reset: boolean, owner?: string): void {
    if (reset) { findEpoch(tab); stateOf(tab).epoch++; }
    const finding = tab.finding;
    if (!finding || (owner !== undefined && finding.owner !== owner)) return;
    tab.finding = null;
    states.get(tab)?.findWait?.done(null);
    if (!tab.suspended) {
      const contents = tab.view.webContents as WebContents | undefined;
      if (contents && !contents.isDestroyed()) { try { contents.stopFindInPage('clearSelection'); } catch { /* 이미 닫힘 */ } }
    }
    if (reset && finding.owner === LOCAL_OWNER) send('lair:browser-found', { tabId: tab.info.id, gen: finding.gen, active: 0, matches: 0, reset: true });
  }
  /**
   * 실행 중인 탭에서 찾는다. 이 컴퓨터 창과 원격(웹·연결 창) 찾기 모두 숨은 탭도 받는다: AI 가 패널 없이 공유 탭을 찾는다(docs/notes/ai-screen-features-2026-12-04.md 3b).
   * 화면 표시·탭 선택·원격 임대는 하지 않는다. 공유 검사는 부른 화면이, 주인 구분은 owner 가 한다. 닫힘·정지·에이전트 동작 중(넘겨받지 않음)이면 거절한다.
   * next 가 참이면 같은 글의 다음·이전 결과(Electron 의 findNext 거짓).
   */
  function startFinding(tab: T, text: string, options: PreviewFindOptions, owner = LOCAL_OWNER): void {
    if (tab.closed || tab.suspended || tab.view.webContents.isDestroyed() || agentBusy(tab)) throw new Error(t('desktopBrowser.error.findUnavailable'));
    const query = text.slice(0, FIND_TEXT_MAX);
    if (!query) { stopFinding(tab, false, owner); return; }
    findEpoch(tab);
    const state = stateOf(tab);
    const pushed = tab.finding;
    if (pushed && pushed.owner !== owner) {
      // 지워진 주인이 아직 살아 있으면 그 화면의 세대가 한 번 달라져 찾기 숫자가 한 번 지워질 수 있으나, 이미 밀려난 찾기라 괜찮다
      const count = state.pushed.get(pushed.owner) ?? 0;
      state.pushed.delete(pushed.owner); // 지우고 다시 넣어 최근 순서로 옮긴다
      state.pushed.set(pushed.owner, count + 1);
      if (state.pushed.size > PUSHED_OWNERS_MAX) state.pushed.delete(state.pushed.keys().next().value as string);
      state.ownerChanges++;
      if (pushed.owner === LOCAL_OWNER) send('lair:browser-found', { tabId: tab.info.id, gen: pushed.gen, active: 0, matches: 0, reset: true });
    }
    state.findWait?.done(null); // 앞 찾기의 기다림은 새 찾기가 대신하므로 바로 끝낸다
    const requestId = tab.view.webContents.findInPage(query, { forward: options.forward, findNext: !options.next });
    tab.finding = { requestId, doc: tab.doc, gen: options.gen, owner };
  }
  /** found-in-page 처리: 이 컴퓨터 창의 찾기면 화면에 알리고, 원격 찾기면 기다리는 쪽에 넘긴다. */
  function foundInPage(tab: T, found: Electron.Result): void {
    const finding = tab.finding;
    if (!found.finalUpdate || !finding || finding.requestId !== found.requestId || finding.doc !== tab.doc) return;
    if (finding.owner === LOCAL_OWNER) { send('lair:browser-found', { tabId: tab.info.id, gen: finding.gen, active: found.activeMatchOrdinal, matches: found.matches }); return; }
    const wait = states.get(tab)?.findWait;
    if (wait && wait.key === found.requestId) wait.done({ active: found.activeMatchOrdinal, matches: found.matches });
  }
  /** 원격 찾기: 최종 결과를 REMOTE_FIND_WAIT_MS 까지 기다려 돌려준다. 시간 초과·대신됨이면 null. 빈 글이면 그 주인의 찾기를 멈춘다. */
  async function remoteFind(tab: T, owner: string, text: string, options: PreviewFindOptions): Promise<RemoteBrowserFound | null> {
    const key = remoteOwner(owner);
    if (!text.slice(0, FIND_TEXT_MAX)) { stopFinding(tab, false, key); return { active: 0, matches: 0, epoch: findEpochFor(tab, owner) }; }
    startFinding(tab, text, options, key);
    const state = stateOf(tab);
    const requestId = tab.finding?.requestId;
    if (requestId === undefined) return null;
    const { wait, result } = openWait<{ active: number; matches: number }, number>(requestId, REMOTE_FIND_WAIT_MS, done => { if (state.findWait === done) state.findWait = null; });
    state.findWait = wait;
    const found = await result;
    if (!found) return null;
    return { ...found, epoch: findEpochFor(tab, owner) };
  }

  const printable = (tab: T): boolean => !tab.closed && !tab.suspended && tab.shown && !tab.view.webContents.isDestroyed();
  /**
   * 시스템 인쇄 창. 취소는 조용히 두고 그 밖의 실패만 알림 줄에 적는다. 창을 띄우는 사람 흐름은 기다리지 않고 바로 {ok:true} 로 끝난다.
   * silent 면(AI 앱 동작 app.browser-print) 기본 프린터로 창 없이 인쇄하고 인쇄 작업이 끝난 결과를 돌려준다.
   */
  function printNow(tab: T, silent = false): Promise<{ ok: boolean; reason?: string }> {
    return new Promise(resolve => {
      tab.view.webContents.print(silent ? { silent: true } : {}, (success, reason) => {
        if (!success && reason && !/cancel/i.test(reason)) notice(tab, t('desktopBrowser.notice.printFailed', { reason }));
        resolve({ ok: success, ...(reason ? { reason } : {}) });
      });
      if (!silent) resolve({ ok: true });
    });
  }
  /** PDF 기본 이름: 제목 또는 출처 + '.pdf' */
  const pdfName = (contents: WebContents): string => `${safeDownloadName(contents.getTitle() || originOf(contents.getURL()).replace(/^https?:\/\//, ''))}.pdf`;
  /** 탭·뷰·문서 세대를 잡고 PDF 를 만든다. 만드는 사이 문서가 바뀌었으면 버리고 null. */
  async function renderPdf(tab: T): Promise<Buffer | null> {
    const view = tab.view;
    const contents = view.webContents;
    const doc = tab.doc;
    const data = await contents.printToPDF({ printBackground: true });
    if (tab.closed || tab.suspended || tab.view !== view || tab.doc !== doc || contents.isDestroyed()) return null;
    return data;
  }
  /** 원격 PDF: 보이거나 원격 임대 중인 탭만. 만드는 사이 문서가 바뀌면 거절한다. */
  async function pdfData(tab: T): Promise<{ name: string; data: Buffer }> {
    if (tab.closed || tab.suspended || tab.view.webContents.isDestroyed() || !(tab.shown || tab.remoteLease)) throw new Error(t('desktopBrowser.error.printUnavailable'));
    const data = await renderPdf(tab);
    if (!data) throw new Error(t('desktopBrowser.error.pageChanged'));
    return { name: pdfName(tab.view.webContents), data };
  }
  /** 논쟁 9: 탭·뷰·문서 세대를 잡고 PDF 를 먼저 만든 뒤(문서가 바뀌었으면 버린다) 저장 창을 띄워 그 버퍼만 쓴다. 취소·실패는 저장했다고 알리지 않는다. */
  async function savePdfOf(tab: T): Promise<string | null> {
    if (!printable(tab)) throw new Error(t('desktopBrowser.error.printUnavailable'));
    const contents = tab.view.webContents;
    try {
      // 만드는 사이 문서가 바뀌었으면 PDF 를 쓰지 않는다
      const data = await renderPdf(tab);
      if (!data) return null;
      const options = {
        title: t('desktopBrowser.pdf.saveTitle'),
        defaultPath: join(app.getPath('downloads'), pdfName(contents)),
        filters: [{ name: t('desktopBrowser.pdf.filter'), extensions: ['pdf'] }],
      };
      const owner = host();
      const chosen = owner.isDestroyed() ? await dialog.showSaveDialog(options) : await dialog.showSaveDialog(owner, options);
      if (chosen.canceled || !chosen.filePath) return null;
      await writeFile(chosen.filePath, data);
      notice(tab, t('desktopBrowser.notice.pdfSaved', { name: basename(chosen.filePath) }));
      return chosen.filePath;
    } catch (error) {
      notice(tab, t('desktopBrowser.notice.pdfFailed', { reason: String((error as Error)?.message ?? error) }));
      return null;
    }
  }

  /** 격리 세계에서 스크롤을 한 번 읽는다. 못 읽으면 null. */
  async function readScroll(contents: WebContents): Promise<{ x: number; y: number } | null> {
    const raw = await readWithin(contents.executeJavaScriptInIsolatedWorld(MENU_WORLD, [{ code: MENU_SCROLL_EXPRESSION }]), MENU_SCROLL_MS) as { x?: unknown; y?: unknown } | null;
    return raw && typeof raw.x === 'number' && typeof raw.y === 'number' ? { x: raw.x, y: raw.y } : null;
  }
  /**
   * 페이지 오른쪽 클릭 메뉴(논쟁 6~8). 사람이 연 근거(1초 안·같은 문서·같은 사람 개입 세대)가 없으면 열지 않는다. 글 입력칸은 네이티브 편집 메뉴를 띄우고,
   * 그 밖은 표(토큰·문서 세대·surface 세대·뷰 배치·메뉴 때 스크롤)를 탭에 남긴 뒤 화면에 알린다. 좌표 x·y 는 params.x·y 를 뷰 DIP 로 보고 만든다.
   */
  async function openPageMenu(tab: T, params: Electron.ContextMenuParams): Promise<void> {
    const basis = tab.humanRight;
    tab.humanRight = null;
    if (tab.closed || tab.suspended || tab.dispatching > 0 || tab.view.webContents.isDestroyed()) return;
    if (tab.remoteLease) { await openRemoteMenu(tab, params); return; }
    if (!humanBasisValid(basis, tab.doc, tab.humanGen, Date.now())) return;
    const contents = tab.view.webContents;
    if (params.isEditable) { popupEditMenu(contents, params, host()); return; }
    if (!tab.shown || tab.covered || !tab.viewVisible) return;
    const doc = tab.doc;
    const gen = surfaceGen();
    const inputs = tab.agentInputs;
    const before = layoutKey(tab.view.getBounds(), contents.getZoomFactor());
    const facts = pageMenuFacts(params);
    const items = pageMenuItems(facts, { canGoBack: contents.navigationHistory.canGoBack(), canGoForward: contents.navigationHistory.canGoForward(), humanDownload: humanDownloads(tab) });
    const scroll = await readScroll(contents);
    if (tab.closed || tab.suspended || tab.doc !== doc || surfaceGen() !== gen || tab.dispatching > 0 || tab.agentInputs !== inputs || tab.remoteLease || !tab.shown || contents.isDestroyed()) return;
    const bounds = tab.view.getBounds();
    const layout = layoutKey(bounds, contents.getZoomFactor());
    const token = randomUUID();
    tab.menu = {
      token, doc, surfaceGen: gen, layout, scroll: sameMenuLayout(before, layout) ? scroll : null, page: { x: params.x, y: params.y }, items,
      ...(facts.link ? { link: facts.link } : {}), ...(facts.image ? { image: facts.image } : {}), ...(facts.selection ? { selection: facts.selection } : {}),
    };
    // 앱 메뉴 좌표는 화면이 메뉴를 그리는 문서의 CSS px(창 DIP ÷ 앱 창 확대율). 페이지 API 용 원래 좌표(page)는 표에 따로 둔다.
    const owner = host();
    const appZoom = owner.isDestroyed() ? 1 : screenContentsOf(owner).getZoomFactor() || 1;
    send('lair:browser-page-menu', { tabId: tab.info.id, token, gen, x: (bounds.x + params.x) / appZoom, y: (bounds.y + params.y) / appZoom, items });
  }
  /**
   * 원격 오른쪽 누름을 적는다. down 은 다른 번호의 앞 누름·메뉴를 버린다. 같은 번호의 up 은 사람 입력 세대를 지금 값으로 옮긴다.
   * up 은 메뉴가 있든 없든(macOS 는 만드는 중이거나 만들어졌고, Windows·Linux 는 up 뒤에 context-menu 가 온다) down~up 사이에 다른 사람 입력이 없었을 때만(up 직전 값 before 가 누름 기록과 같을 때만)
   * 누름·메뉴·원격 실행 표를 새 값으로 함께 옮기고, 아니면 모두 버리고 기다림을 null 로 끝낸다.
   * 호출은 입력이 humanGen 을 모두 올린 뒤(remoteInput 의 +1 과 사용자 차례 켜기 +1)에 하고, before 는 그 입력이 오르기 전 값이다.
   */
  function rightPress(tab: T, id: string, phase: 'down' | 'up', before: number): void {
    const state = stateOf(tab);
    if (phase === 'up') {
      const press = state.press;
      if (press?.id !== id) return;
      const origin = remoteOriginOf(tab)?.press === id ? remoteOriginOf(tab) : undefined;
      const menu = state.menu?.press === id ? state.menu : null;
      if (press.humanGen !== before) { state.press = null; state.menu = null; dropRemoteMenu(tab); state.menuWait?.done(null); return; }
      press.humanGen = tab.humanGen;
      if (menu) menu.humanGen = tab.humanGen;
      if (origin) origin.humanGen = tab.humanGen;
      return;
    }
    if (state.press && state.press.id !== id) { state.menu = null; dropRemoteMenu(tab); state.menuWait?.done(null); }
    state.press = { id, doc: tab.doc, humanGen: tab.humanGen, agentInputs: tab.agentInputs };
  }
  /** 에이전트 입력이 시작될 때: 사람 오른쪽 누름 근거와 원격 누름·메뉴·실행 표를 모두 쓸 수 없게 한다(browser-basics 논쟁 6). */
  function agentInput(tab: T): void {
    tab.humanRight = null;
    endPress(tab);
  }
  /** 원격 누름·메뉴·실행 표와 기다림을 버린다(보기 끝·임대 만료). */
  function endPress(tab: T): void {
    dropRemoteMenu(tab);
    const state = states.get(tab);
    if (!state) return;
    state.press = null;
    state.menu = null;
    state.menuWait?.done(null);
  }
  /**
   * 원격 임대 중 페이지 메뉴: 원격 누름이 있고 같은 문서·같은 사람 입력 세대·같은 에이전트 입력 세대일 때만 만든다(시간 창 없음).
   * 입력칸은 만들지 않는다. 항목에서 이 컴퓨터 클립보드·개발자 도구를 쓰는 것을 빼고, 표(tab.menu)는 남기되 이 컴퓨터 창에는 알리지 않는다.
   */
  async function openRemoteMenu(tab: T, params: Electron.ContextMenuParams): Promise<void> {
    const state = stateOf(tab);
    const press = state.press;
    if (!press || params.isEditable || press.doc !== tab.doc || press.humanGen !== tab.humanGen || press.agentInputs !== tab.agentInputs) return;
    const contents = tab.view.webContents;
    const doc = tab.doc;
    const gen = surfaceGen();
    const inputs = tab.agentInputs;
    const before = layoutKey(tab.view.getBounds(), contents.getZoomFactor());
    const facts = pageMenuFacts(params);
    const items = pageMenuItems(facts, { canGoBack: contents.navigationHistory.canGoBack(), canGoForward: contents.navigationHistory.canGoForward(), humanDownload: humanDownloads(tab) })
      .filter(item => !REMOTE_MENU_HIDDEN.has(item));
    const scroll = await readScroll(contents);
    // 읽는 사이 문서·임대·입력 세대가 바뀌었거나 다른 누름이 시작됐으면 메뉴를 만들지 않는다
    if (tab.closed || tab.suspended || tab.doc !== doc || surfaceGen() !== gen || tab.dispatching > 0 || tab.agentInputs !== inputs || tab.humanGen !== press.humanGen || !tab.remoteLease
      || contents.isDestroyed() || state.press !== press) return;
    const layout = layoutKey(tab.view.getBounds(), contents.getZoomFactor());
    const token = randomUUID();
    const record: PageMenuRecord = {
      token, doc, surfaceGen: gen, layout, scroll: sameMenuLayout(before, layout) ? scroll : null, page: { x: params.x, y: params.y }, items,
      ...(facts.link ? { link: facts.link } : {}), ...(facts.image ? { image: facts.image } : {}), ...(facts.selection ? { selection: facts.selection } : {}),
    };
    tab.menu = record;
    remoteMenus.set(record, { press: press.id, humanGen: tab.humanGen, agentInputs: inputs });
    state.menu = {
      press: press.id, token, items, doc, humanGen: tab.humanGen, agentInputs: inputs,
      ...(facts.link ? { link: facts.link } : {}), ...(facts.selection ? { selection: facts.selection } : {}),
    };
    const wait = state.menuWait;
    if (wait && wait.key === press.id) wait.done(takeRemoteMenu(tab, press.id));
  }
  /** 그 누름의 원격 메뉴를 한 번만 꺼내고 지운다. 만들 때와 상태가 달라졌으면 null. */
  function takeRemoteMenu(tab: T, press: string): RemoteBrowserPageMenu | null {
    const state = stateOf(tab);
    const menu = state.menu;
    if (!menu || menu.press !== press) return null;
    state.menu = null;
    if (tab.closed || tab.suspended || tab.doc !== menu.doc || tab.humanGen !== menu.humanGen || tab.agentInputs !== menu.agentInputs) return null;
    return { token: menu.token, items: menu.items, ...(menu.link ? { link: menu.link } : {}), ...(menu.selection ? { selection: menu.selection } : {}) };
  }
  /** 원격 page-menu 요청: 같은 누름의 메뉴가 있으면 바로, 없으면 700ms 까지 기다린다. 같은 탭의 앞 기다림은 바로 null 로 끝낸다. */
  async function remotePageMenu(tab: T, press: string): Promise<RemoteBrowserPageMenu | null> {
    const state = stateOf(tab);
    state.menuWait?.done(null);
    if (state.menu?.press === press) return takeRemoteMenu(tab, press);
    const { wait, result } = openWait<RemoteBrowserPageMenu, string>(press, REMOTE_MENU_WAIT_MS, done => { if (state.menuWait === done) state.menuWait = null; });
    state.menuWait = wait;
    return await result;
  }
  /** 좌표를 쓰는 동작은 메뉴 때와 같은 뷰 배치·같은 스크롤일 때만 한다. */
  async function menuSpotHolds(tab: T, record: PageMenuRecord): Promise<boolean> {
    const contents = tab.view.webContents;
    if (!record.scroll || !sameMenuLayout(record.layout, layoutKey(tab.view.getBounds(), contents.getZoomFactor()))) return false;
    const scroll = await readScroll(contents);
    return !tab.closed && !tab.suspended && tab.doc === record.doc && scroll !== null && scroll.x === record.scroll.x && scroll.y === record.scroll.y
      && sameMenuLayout(record.layout, layoutKey(tab.view.getBounds(), contents.getZoomFactor()));
  }
  /** 고른 항목을 실행한다. 주소·글은 자기 표에서만 꺼내 쓰고, 토큰·문서 세대·surface 세대가 다르면 거절한다. */
  async function runPageAction(tab: T, token: string, action: PreviewPageMenuItem): Promise<PreviewPageActionResult> {
    const record = tab.menu;
    if (!record || record.token !== token) throw new Error(t('desktopBrowser.error.pageChanged'));
    tab.menu = null;
    // 원격 누름으로 만든 표는 원격 임대가 살아 있고 만들 때와 같은 입력 세대일 때만 실행한다
    const origin = remoteMenus.get(record);
    if (origin && (!tab.remoteLease || tab.humanGen !== origin.humanGen || tab.agentInputs !== origin.agentInputs)) throw new Error(t('desktopBrowser.error.pageChanged'));
    if (tab.closed || tab.suspended || tab.doc !== record.doc || surfaceGen() !== record.surfaceGen || !record.items.includes(action) || tab.view.webContents.isDestroyed()) throw new Error(t('desktopBrowser.error.pageChanged'));
    const contents = tab.view.webContents;
    const stale = (): Error => new Error(t('desktopBrowser.error.pageChanged'));
    switch (action) {
      case 'link-new-tab': {
        if (!record.link || !isWebUrl(record.link)) throw stale();
        const created = await createTab(tab.info.projectKey, tab.info.folder, record.link);
        tabStore.move(created, (tab.info.order ?? 0) + 1);
        send('lair:browser-tab', snapshot(created));
        return {};
      }
      case 'link-copy':
        if (!record.link) throw stale();
        clipboard.writeText(record.link);
        return {};
      case 'image-save':
        if (!record.image || !humanDownloads(tab)) throw stale();
        contents.downloadURL(record.image);
        return {};
      case 'image-copy':
        if (!await menuSpotHolds(tab, record)) throw stale();
        contents.copyImageAt(record.page.x, record.page.y);
        return {};
      case 'selection-copy':
        // 메뉴를 연 때 고정한 글을 쓴다(그 뒤 페이지가 선택을 바꿔도 따라가지 않는다, 감사 4).
        if (!record.selection) throw stale();
        clipboard.writeText(record.selection);
        return {};
      case 'selection-to-chat':
        return { text: record.selection ?? '' };
      case 'back':
      case 'forward':
      case 'reload':
        touch(tab);
        tab.info.notice = undefined;
        tab.loadFailed = false;
        tab.nextMark = userMark(tab);
        tab.nextMarkAt = Date.now();
        if (action === 'back') contents.navigationHistory.goBack();
        else if (action === 'forward') contents.navigationHistory.goForward();
        else contents.reload();
        changed(tab);
        return {};
      case 'find':
        return { find: true };
      case 'inspect':
        if (!await menuSpotHolds(tab, record)) throw stale();
        if (!contents.isDevToolsOpened()) openDevtools(tab);
        contents.inspectElement(record.page.x, record.page.y);
        return {};
    }
  }

  /** 원격 요청용 페이지 기능 묶음(find 는 탭 번호로 탭을 찾는 함수, 없으면 던진다, hold 는 원격 요청이 탭 임대·복원·주차를 갖추는 함수라 PDF 는 이를 먼저 부른다) */
  const protectedPrint = () => new WireError(wire('wireRemote.app.browserPrintFailed', {
    reason: uiLanguage() === 'ko'
      ? /* i18n-keep: 비밀 문서 인쇄 거절 */ 'SECRET_DOCUMENT: 페이지를 새로고침하거나 양식을 제출해 새 문서를 연 뒤 다시 시도하세요.'
      : 'SECRET_DOCUMENT: Reload the page or submit the form to open a new document before retrying.',
  }), undefined, 'SECRET_DOCUMENT');
  const remotePageOf = (find: (tabId: string) => T, hold: (tab: T) => Promise<void>): RemotePageApi => ({
    find: async (tabId, owner, text, options) => await remoteFind(find(tabId), owner, text, options),
    stopFind: async (tabId, owner) => { stopFinding(find(tabId), false, remoteOwner(owner)); },
    menu: async (tabId, press) => await remotePageMenu(find(tabId), press),
    pdf: async (tabId, forAi) => {
      const tab = find(tabId);
      await hold(tab);
      return forAi ? withSecretFreeOutput(tab, protectedPrint, () => pdfData(tab)) : pdfData(tab);
    },
    printSilent: async tabId => {
      const tab = find(tabId);
      await hold(tab);
      if (tab.closed || tab.suspended || tab.view.webContents.isDestroyed() || !(tab.shown || tab.remoteLease)) throw new Error(t('desktopBrowser.error.printUnavailable'));
      return withSecretFreeOutput(tab, protectedPrint, () => printNow(tab, true));
    },
  });
  /** remote-view.ts 가 쓰는 칸: 찾기 무효화 세대 읽기, 원격 오른쪽 누름 기록·버리기 */
  const pageRemote = { findEpoch: findEpochFor, rightPress, endPress };

  return { agentInput, dropRemoteMenu, pageShortcut, stopFinding, startFinding, foundInPage, printable, printNow, savePdfOf, openPageMenu, runPageAction, remotePageOf, pageRemote };
}
