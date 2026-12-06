import type { BrowserWindow, WebContents } from 'electron';
import { readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { PreviewZoomStep } from '../shared/preview-tab';
import { UI_ZOOM_STEPS } from '../shared/ui-zoom';
import type { IpcRegister } from './ipc-register';
import { fitWindowButtons } from './window-buttons';

export interface UiZoomDeps {
  dataDirectory: string;
  /** 살아 있는 모든 작업 페이지(등록부). 배율은 모두에 준다. */
  pages: () => readonly { window: BrowserWindow; contents: WebContents }[];
  /** 모든 작업 페이지에 바뀐 배율을 알린다. */
  toAll: (channel: 'lair:ui-zoom', factor: number) => void;
  log: (line: string) => void;
  /** 브라우저 패널이 활성이고 보이는 탭이 있어 그 탭의 확대를 한 단계 옮겼으면 true(그러면 앱 확대는 하지 않는다). 없으면 늘 앱 확대다. */
  browserZoom?: (step: PreviewZoomStep) => boolean;
}

export interface UiZoom {
  apply(): void;
  step(direction: 1 | -1 | 0): void;
  get(): number;
  set(factor: number): void;
  /** 늦춘 저장이 남아 있으면 바로 쓴다. 여러 번 불러도 같고 동기라 종료 경로에서 쓴다. */
  flush(): void;
  /** 메뉴·팔레트 명령 번호별 동작(main.ts 의 명령 동작표에 펼쳐 넣는다). */
  actions: Record<'zoom-in' | 'zoom-out' | 'zoom-reset', () => void>;
  /** 화면 통로 'lair:ui-zoom-get'·'lair:ui-zoom-set' 등록. 이 컴퓨터 모드와 연결 모드가 같이 쓰는 창 제어 등록에서 부른다. */
  registerIpc(ipc: { handle: IpcRegister['handle']; on: IpcRegister['on'] }): void;
}

const SAVE_DELAY_MS = 300;

/**
 * 앱 화면 배율(docs/notes/x6-accessibility-2026-10-09.md). 이 기기 설정이라 <앱 데이터>/ui-zoom.json 에 두고 동기화하지 않는다.
 * 단계는 크롬과 같고 목록에 없는 저장값은 1 로 본다. 앱 화면 창에만 적용·알림하고 미리보기 브라우저의 웹 화면에는 주지 않는다.
 */
export function createUiZoom(deps: UiZoomDeps): UiZoom {
  const uiZoomPath = (): string => join(deps.dataDirectory, 'ui-zoom.json');
  let uiZoomFactor: number | null = null;
  let pendingSave: NodeJS.Timeout | null = null;
  function readUiZoom(): number {
    if (uiZoomFactor !== null) return uiZoomFactor;
    try {
      const saved = JSON.parse(readFileSync(uiZoomPath(), 'utf8')) as { version?: unknown; zoomFactor?: unknown };
      uiZoomFactor = saved.version === 1 && typeof saved.zoomFactor === 'number' && UI_ZOOM_STEPS.includes(saved.zoomFactor) ? saved.zoomFactor : 1;
    } catch { uiZoomFactor = 1; }
    return uiZoomFactor;
  }
  function writeUiZoom(zoomFactor: number): void {
    const temporary = `${uiZoomPath()}.${process.pid}.tmp`;
    writeFileSync(temporary, JSON.stringify({ version: 1, zoomFactor }), { mode: 0o600 });
    renameSync(temporary, uiZoomPath());
  }
  function flush(): void {
    if (pendingSave === null) return;
    clearTimeout(pendingSave);
    pendingSave = null;
    try { writeUiZoom(readUiZoom()); } catch (error) { deps.log(`화면 배율을 저장하지 못했어(${error instanceof Error ? error.message : String(error)}).`); }
  }
  function scheduleSave(): void {
    if (pendingSave !== null) clearTimeout(pendingSave);
    pendingSave = setTimeout(flush, SAVE_DELAY_MS);
  }
  /** 저장된 배율을 앱 화면 창에 준다. 화면을 다시 불러와도 유지되게 did-finish-load 마다 부른다. 같은 배율이어도 늘 준다. */
  function apply(): void {
    const factor = readUiZoom();
    for (const page of deps.pages()) {
      page.contents.setZoomFactor(factor);
      fitWindowButtons(page.window, factor);
    }
  }
  /** 배율을 바꾸고 적용·알림한다. 같은 배율이면 알림·저장은 하지 않는다. */
  function change(next: number): void {
    if (next === readUiZoom()) return;
    uiZoomFactor = next;
    scheduleSave();
    apply();
    deps.toAll('lair:ui-zoom', next);
  }
  /** 다음(1)·이전(-1) 단계로 옮기고 끝에서는 멈춘다. 0 은 실제 크기. */
  function step(direction: 1 | -1 | 0): void {
    const current = readUiZoom();
    change(direction === 0 ? 1
      : direction > 0 ? (UI_ZOOM_STEPS.find(value => value > current + 1e-6) ?? current)
        : ([...UI_ZOOM_STEPS].reverse().find(value => value < current - 1e-6) ?? current));
  }
  function set(factor: number): void {
    if (typeof factor === 'number' && UI_ZOOM_STEPS.includes(factor)) change(factor);
  }
  return {
    apply, step, get: readUiZoom, set, flush,
    actions: {
      'zoom-in': () => { if (!deps.browserZoom?.('in')) step(1); },
      'zoom-out': () => { if (!deps.browserZoom?.('out')) step(-1); },
      'zoom-reset': () => { if (!deps.browserZoom?.('reset')) step(0); },
    },
    registerIpc(ipc) {
      ipc.handle('lair:ui-zoom-get', () => readUiZoom());
      ipc.on('lair:ui-zoom-set', (_event, factor: unknown) => { if (typeof factor === 'number') set(factor); });
    },
  };
}
