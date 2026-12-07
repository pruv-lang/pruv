import { clipboard, dialog, nativeImage, type BrowserWindow, type IpcMainInvokeEvent } from 'electron';
import { lstat, realpath } from 'node:fs/promises';
import { isAbsolute } from 'node:path';
import { samePath, withinPath } from '../backend/path-compare';
import { SENSITIVE_MESSAGE, sensitivePath } from '../backend/sensitive-paths';
import type { SentFrom, Snapshot, StagedFile } from '../shared/contracts';
import { ATTACHMENTS_PER_REQUEST } from '../shared/session-run';
import { PATH_MAX } from '../shared/input-limits';
import { t } from '../shared/i18n/desktop-system';
import { wire, WireError } from '../shared/i18n/wire';
import type { IpcRegister } from './ipc-register';
import { ownedMessageBox } from './message-box';

const UUID = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
export const LARGE_FILE = 100 * 1024 * 1024;
const MAX_PNG = 20 * 1024 * 1024;
const MAX_PIXELS = 16 * 1024 * 1024;
const MAX_DIMENSION = 16384;

type CallBackendOptions = { onFinished?: () => void; remoteBeforePost?: () => void; remote?: true; tempVisible?: true; sentFrom?: SentFrom; appAction?: true };

/**
 * 관문이 정한 임시 보기 가능 원격 표시. 기기가 보낸 값이 아니라 주 프로세스 origin 에서만 만든다.
 * appAction 은 대화 속 AI 가 부른 첨부(감사 9ec6ac35 16번 b)다. 있으면 실행부 봉투에 appAction 과 sentFrom 을 싣고, local 이면 원격 표시는 달지 않는다.
 */
export type RemoteMark = { tempVisible?: true; appAction?: { sentFrom: SentFrom; local?: true } };

interface FileInputDependencies {
  trusted(event: IpcMainInvokeEvent): void;
  handle: IpcRegister['handle'];
  callBackend(request: unknown, options?: CallBackendOptions | (() => void)): Promise<unknown>;
  /** 요청을 보낸 페이지의 창(등록부에서 푼다. 없거나 닫혔으면 null). */
  windowOf(event: IpcMainInvokeEvent): BrowserWindow | null;
  isQuitting(): boolean;
  /** 요청을 보낸 창의 미리보기 브라우저 탭 화면이나 고르기 크롭(data URL)을 PNG·JPEG 바이트로 바꾼다(D4). 클립보드는 거치지 않는다. */
  browserImage(event: IpcMainInvokeEvent, source: { tabId: string } | { dataUrl: string }): Promise<Uint8Array>;
  /** 이번 실행에서 운영체제 폴더 창으로 고른 폴더들(다른 폴더 보기의 root 확인). */
  selectedFolders(): ReadonlySet<string>;
  /** 민감 위치 판정에 쓰는 앱 데이터 폴더. */
  dataDirectory: string;
}

function imageDimensions(width: number, height: number): void {
  if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width < 1 || height < 1
    || width > MAX_DIMENSION || height > MAX_DIMENSION || width * height > MAX_PIXELS) {
    throw new Error(t('desktopSystem.fileInput.imageTooLarge'));
  }
}

/** 사용자 요청이 온 순간에만 읽는다. 텍스트나 운영체제의 파일 목록은 읽거나 바꾸지 않는다. */
export async function clipboardPng(): Promise<Uint8Array> {
  // Electron 44의 공식 클립보드 API는 readImage 대신 ClipboardItem을 반환한다.
  const items = await clipboard.read();
  const item = items.find(candidate => candidate.types.includes('image/png'));
  if (!item) throw new Error(t('desktopSystem.fileInput.noPng'));
  const blob = await item.getType('image/png');
  if (!(blob instanceof Blob) || blob.size === 0) throw new Error(t('desktopSystem.fileInput.empty'));
  if (blob.size > MAX_PNG) throw new Error(t('desktopSystem.fileInput.over20'));
  // 압축된 크기가 작아도 거대한 비트맵이 될 수 있어 디코딩 전에 PNG 크기를 확인한다.
  const header = Buffer.from(await blob.slice(0, 33).arrayBuffer());
  if (header.length < 33 || !header.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))
    || header.readUInt32BE(8) !== 13 || header.toString('ascii', 12, 16) !== 'IHDR') {
    throw new Error(t('desktopSystem.fileInput.pngFormat'));
  }
  const width = header.readUInt32BE(16);
  const height = header.readUInt32BE(20);
  imageDimensions(width, height);
  const image = nativeImage.createFromBuffer(Buffer.from(await blob.arrayBuffer()));
  if (image.isEmpty()) throw new Error(t('desktopSystem.fileInput.unreadable'));
  const actual = image.getSize(1);
  imageDimensions(actual.width, actual.height);
  if (actual.width !== width || actual.height !== height) throw new Error(t('desktopSystem.fileInput.sizeMismatch'));
  const png = image.toPNG({ scaleFactor: 1 });
  if (!png.length || png.length > MAX_PNG) throw new Error(t('desktopSystem.fileInput.pngTooBig'));
  return new Uint8Array(png);
}

/** 원격 기기의 첨부(docs/notes/remote-2026-09-28.md 부록 A1·A4). 창 요청과 같은 검사를 지나고 창 확인만 원격 문의 기기 확인으로 갈음한다. */
export interface RemoteFileInputs {
  /** 손님이 원격 문에 올린 파일(호스트 임시 경로)을 첨부한다. uploadId를 주면 첨부에 올리기 번호를 남긴다(확정 한 번만, 폰 약속 16.3 10번). */
  importFiles(sessionId: unknown, paths: string[], uploadId?: string, beforeCommit?: () => void, remote?: RemoteMark): Promise<Snapshot | null>;
  attachText(sessionId: unknown, name: unknown, text: unknown, remote?: RemoteMark): Promise<Snapshot>;
  attachWorkspaceFiles(sessionId: unknown, paths: unknown, remote?: RemoteMark): Promise<Snapshot>;
  /** 다른 폴더 보기에서 고른 파일(root 안 일반 파일 1~16개). 작업 루트 밖 관문은 부른 쪽이 먼저 거친다. */
  attachFolderFiles(sessionId: unknown, root: unknown, paths: unknown, remote?: RemoteMark, beforeCommit?: () => void): Promise<Snapshot | null>;
  /** 원격이 만든 글(탭 사본)을 이 창과 같은 배타 구간·대화 확인(available)·import-text 경로로 첨부한다. 새 첨부 번호를 못 정하면 null. */
  attachBuilt(sessionId: unknown, make: (state: Snapshot) => Promise<BuiltAttachment>, remote?: RemoteMark, beforeCommit?: () => void): Promise<{ snapshot: Snapshot; attachmentId: string | null }>;
}

/** 만든 글 첨부 하나(파일 이름과 마크다운 본문). 이름·크기 검사는 attachText 와 같다. */
export interface BuiltAttachment { name: string; text: string }
/** 이 컴퓨터 창이 만든 글(탭 사본)을 이 컴퓨터 대화에 첨부하는 함수. 연결한 컴퓨터 창은 guest-mode.ts 의 같은 모양 함수(그 대상 연결로 고정)를 쓴다. */
export type BuiltAttachmentRunner = (event: IpcMainInvokeEvent, sessionId: unknown, make: (state: Snapshot) => Promise<BuiltAttachment>) => Promise<{ snapshot: Snapshot; attachmentId: string | null }>;

export function registerFileInputs(deps: FileInputDependencies): RemoteFileInputs & { attachBuiltFromWindow: BuiltAttachmentRunner } {
  let busy = false;

  // event 가 없으면 원격 기기의 호출이다. 실행부 봉투에 원격 표시를 실어 임시 대화를 막게 한다.
  // 임시 보기 가능 연결이면 tempVisible 도 싣는다(docs/notes/remote-temp-prep-2026-10-07.md D1·D4).
  const originOf = (event: IpcMainInvokeEvent | null, mark?: RemoteMark): CallBackendOptions | undefined => {
    if (event) return undefined;
    const app = mark?.appAction;
    return { ...(app?.local ? {} : { remote: true as const }), ...(mark?.tempVisible ? { tempVisible: true as const } : {}),
      ...(app ? { sentFrom: app.sentFrom, appAction: true as const } : {}) };
  };

  function checkCaller(event: IpcMainInvokeEvent): BrowserWindow;
  function checkCaller(event: IpcMainInvokeEvent | null): BrowserWindow | null;
  function checkCaller(event: IpcMainInvokeEvent | null): BrowserWindow | null {
    if (event) deps.trusted(event);
    if (deps.isQuitting()) throw new WireError(wire('wireRemote.attach.quitting'), t('desktopSystem.fileInput.quitting'));
    // 원격 기기의 첨부는 호스트 창이 없어도 된다(기기 확인은 원격 문이 했다).
    if (!event) return null;
    const owner = deps.windowOf(event);
    if (!owner || owner.isDestroyed()) throw new WireError(wire('wireRemote.attach.windowClosed'), t('desktopSystem.fileInput.windowClosed'));
    return owner;
  }

  async function available(event: IpcMainInvokeEvent | null, sessionId: string, adding: number, mark?: RemoteMark): Promise<Snapshot> {
    checkCaller(event);
    // 확인용 읽기에는 앱 동작 봉투를 싣지 않는다(감사 9ec6ac35 16번 b). 원격 표시만 같다.
    const { sentFrom: _sentFrom, appAction: _appAction, ...readOptions } = originOf(event, mark) ?? {};
    const state = await deps.callBackend({ kind: 'snapshot', sessionId }, event ? undefined : readOptions) as Snapshot;
    checkCaller(event);
    if (!state.session || state.session.id !== sessionId || state.sessionRun?.block) {
      const block = state.sessionRun?.block;
      const reason = block?.text;
      throw reason ? block?.i18n ? new WireError(block.i18n, reason) : new Error(reason) : new WireError(wire('wireRemote.attach.badSession'), t('desktopSystem.fileInput.badSession'));
    }
    if (adding > (state.sessionRun?.attachSlots ?? 0)) throw new WireError(wire('wireRemote.attach.limit16'), t('desktopSystem.fileInput.limit16', { max: ATTACHMENTS_PER_REQUEST }));
    return state;
  }

  async function exclusive<T>(event: IpcMainInvokeEvent | null, value: unknown, work: (sessionId: string) => Promise<T>): Promise<T> {
    checkCaller(event);
    if (busy) throw new WireError(wire('wireRemote.attach.busy'), t('desktopSystem.fileInput.busy'));
    if (typeof value !== 'string' || !UUID.test(value)) throw new WireError(wire('wireRemote.attach.badSession'), t('desktopSystem.fileInput.badSession'));
    busy = true;
    try { return await work(value); }
    finally { busy = false; }
  }

  /**
   * 경로 검사와 큰 파일 확인(importPaths 와 스테이지 올리기가 함께 쓴다). slots 는 대화 확인(available)이고 스테이지에는 대화가 없어 null 로 건너뛴다.
   * 큰 파일 확인에서 취소하면 null 이다.
   */
  async function vettedPaths(event: IpcMainInvokeEvent | null, values: unknown, slots: ((count: number) => Promise<unknown>) | null, checked?: ReadonlySet<string>): Promise<string[] | null> {
    if (!Array.isArray(values) || values.length < 1 || values.length > ATTACHMENTS_PER_REQUEST
      || !values.every(path => typeof path === 'string' && path.length <= 32768 && isAbsolute(path))) {
      throw new WireError(wire('wireRemote.attach.osLimit16'), t('desktopSystem.fileInput.osLimit16', { max: ATTACHMENTS_PER_REQUEST }));
    }
    // OS가 증명한 입력은 실제 경로로 정규화한다. 루트 밖 실제 파일은 백엔드에서 사본으로 보관한다.
    const paths = [...new Set(await Promise.all((values as string[]).map(path => realpath(path))))];
    // 부른 쪽이 범위·민감 위치를 이미 확인한 경로면, 그 사이 링크로 바뀌어 다른 곳을 가리키게 된 경로는 받지 않는다(묶음 3 감사 2).
    if (checked && paths.some(path => !checked.has(path))) throw new Error(t('desktopSystem.fileInput.folderOutside'));
    await slots?.(paths.length);
    let needsConfirmation = false;
    for (const path of paths) {
      const info = await lstat(path);
      if (!info.isFile() || info.isSymbolicLink()) {
        throw new WireError(wire('wireRemote.attach.notFile'), t('desktopSystem.fileInput.notFile'));
      }
      if (!Number.isSafeInteger(info.size) || info.size < 0) throw new WireError(wire('wireRemote.attach.sizeUnknown'), t('desktopSystem.fileInput.sizeUnknown'));
      needsConfirmation ||= info.size >= LARGE_FILE;
    }
    // 원격 기기의 올린 파일은 손님 화면이 올리기 전에 물었다(docs/notes/remote-2026-09-28.md 부록 A4).
    if (needsConfirmation && event) {
      const owner = checkCaller(event);
      const answer = await ownedMessageBox({ type: 'question', message: t('desktopSystem.fileInput.largeTitle'),
        detail: t('desktopSystem.fileInput.largeDetail'),
        buttons: [t('desktopSystem.fileInput.cancel'), t('desktopSystem.fileInput.continueImport')], defaultId: 0, cancelId: 0 }, owner);
      if (answer.response !== 1) return null;
    }
    await slots?.(paths.length);
    return paths;
  }

  async function importPaths(event: IpcMainInvokeEvent | null, sessionId: string, values: unknown, uploadId?: string, beforeCommit?: () => void, mark?: RemoteMark, checked?: ReadonlySet<string>): Promise<Snapshot | null> {
    const paths = await vettedPaths(event, values, count => available(event, sessionId, count, mark), checked);
    if (!paths) return null;
    return await deps.callBackend({ kind: 'import-files', sessionId, paths, ...(uploadId ? { uploadId } : {}) },
      event ? undefined : { ...(beforeCommit ? { remoteBeforePost: beforeCommit } : {}), ...originOf(event, mark) }) as Snapshot;
  }

  deps.handle('lair:choose-files', (event, value: unknown) => exclusive(event, value, async sessionId => {
    const state = await available(event, sessionId, 1);
    // 폴더 없는 대화의 중립 폴더는 앱 내부 경로라 시작 폴더로 주지 않는다(B-1029). 선택창은 OS 기본 위치에서 열린다.
    const session = state.session!;
    const selected = await dialog.showOpenDialog(checkCaller(event), { title: t('desktopSystem.fileInput.chooseTitle'),
      ...(session.noFolder ? {} : { defaultPath: session.projectPath }), properties: ['openFile', 'multiSelections'] });
    if (selected.canceled || !selected.filePaths.length) return null;
    return importPaths(event, sessionId, selected.filePaths);
  }));

  // 이 채널의 경로는 preload가 실제 OS File에서 추출한다. 일반 요청 채널에는 노출하지 않는다.
  deps.handle('lair:drop-files', (event, value: unknown, paths: unknown) =>
    exclusive(event, value, sessionId => importPaths(event, sessionId, paths)));

  // 여러 대화 보내기 스테이지에 올리기(docs/notes/multi-send-2026-11-02.md D3). 어느 대화 소유도 아니라 대화 확인(available)은 하지 않는다.
  // 경로 검사와 큰 파일 확인은 importPaths 와 같다. 드롭 경로는 preload 가 OS File 에서 뽑는다. 주 프로세스만 보내는 stage-files 봉투로 백엔드에 간다.
  deps.handle('lair:stage-files', (event, stageId: unknown, method: unknown, paths: unknown) => exclusive(event, stageId, async id => {
    if (method === 'paste') return await deps.callBackend({ kind: 'stage-files', stageId: id, bytes: await clipboardPng() }) as StagedFile[];
    let chosen = paths;
    if (method === 'choose') {
      const selected = await dialog.showOpenDialog(checkCaller(event), { title: t('desktopSystem.fileInput.chooseTitle'), properties: ['openFile', 'multiSelections'] });
      if (selected.canceled || !selected.filePaths.length) return null;
      chosen = selected.filePaths;
    } else if (method !== 'drop') throw new WireError(wire('wireWork.request.invalid'));
    const vetted = await vettedPaths(event, chosen, null);
    return vetted ? await deps.callBackend({ kind: 'stage-files', stageId: id, paths: vetted }) as StagedFile[] : null;
  }));

  // 파일함 작업 폴더 보기에서 고른 파일. 화면이 준 경로라 백엔드가 그 대화 폴더 안 일반 파일만 원본 참조로 받는다.
  const attachWorkspaceFiles = (event: IpcMainInvokeEvent | null, value: unknown, paths: unknown, mark?: RemoteMark) => exclusive(event, value, async sessionId => {
    if (!Array.isArray(paths) || paths.length < 1 || paths.length > ATTACHMENTS_PER_REQUEST
      || !paths.every(path => typeof path === 'string' && path.length <= PATH_MAX && isAbsolute(path))) {
      throw new Error(t('desktopSystem.fileInput.workspaceLimit16', { max: ATTACHMENTS_PER_REQUEST }));
    }
    await available(event, sessionId, paths.length, mark);
    return await deps.callBackend({ kind: 'attach-workspace-files', sessionId, paths }, originOf(event, mark)) as Snapshot;
  });
  deps.handle('lair:attach-workspace-files', (event, value: unknown, paths: unknown) => attachWorkspaceFiles(event, value, paths));

  // 파일함 '다른 폴더' 보기에서 고른 파일(docs/notes/files-and-work-materials-2026-10-10.md 묶음 3 결정 5). root 안의 일반 파일만, 민감 위치는 거절한다.
  // 이 컴퓨터 창의 사람 호출은 root 가 이번 실행에서 운영체제 창으로 고른 폴더여야 한다(AI 앱 동작은 선택창 증거 없이 승인 방식만 따른다, docs/notes/b611-ai-folder-actions-2026-11-04.md). 원격은 주 프로세스 실행표가 작업 루트 밖 관문을 먼저 거친다.
  const attachFolderFiles = (event: IpcMainInvokeEvent | null, value: unknown, root: unknown, paths: unknown, mark?: RemoteMark, beforeCommit?: () => void) => exclusive(event, value, async sessionId => {
    if (typeof root !== 'string' || root.length > 32768 || !isAbsolute(root)) throw new Error(t('desktopSystem.fileInput.folderRootBad'));
    if (!Array.isArray(paths) || paths.length < 1 || paths.length > ATTACHMENTS_PER_REQUEST
      || !paths.every(path => typeof path === 'string' && path.length <= 32768 && isAbsolute(path))) {
      throw new Error(t('desktopSystem.fileInput.workspaceLimit16', { max: ATTACHMENTS_PER_REQUEST }));
    }
    const realRoot = await realpath(root);
    if (event) {
      const chosen = await Promise.all([...deps.selectedFolders()].map(folder => realpath(folder).catch(() => null)));
      if (!chosen.some(folder => folder !== null && samePath(folder, realRoot))) throw new Error(t('desktopSystem.fileInput.folderNotChosen'));
    }
    const real = await Promise.all((paths as string[]).map(path => realpath(path)));
    for (const path of real) {
      if (!withinPath(realRoot, path, false)) throw new Error(t('desktopSystem.fileInput.folderOutside'));
      if (sensitivePath(path, { dataDir: deps.dataDirectory })) throw new WireError(wire('wireWork.fileNote.sensitiveOpen'), SENSITIVE_MESSAGE);
      const info = await lstat(path);
      if (!info.isFile() || info.isSymbolicLink()) throw new WireError(wire('wireRemote.attach.notFile'), t('desktopSystem.fileInput.notFile'));
    }
    // 같은 import-files 경로다. 작업 루트 안은 원본 참조, 밖은 보관 사본이 되고 원래 경로는 남기지 않는다.
    // 원격은 저장 직전에 기기 자격을 다시 보고 요청을 받아들인다(remote:attach-pc-files 와 같다, 묶음 3 감사 3).
    return await importPaths(event, sessionId, real, undefined, beforeCommit, mark, new Set(real));
  });
  deps.handle('lair:attach-folder-files', (event, value: unknown, root: unknown, paths: unknown) => attachFolderFiles(event, value, root, paths));

  // 터미널 출력 붙이기(docs/notes/terminal-slice3-2026-09-27.md 4번). 글은 화면이 터미널에서 읽은 것이고, 백엔드가 이름·크기를 다시 확인한다.
  const importText = async (event: IpcMainInvokeEvent | null, sessionId: string, name: unknown, text: unknown, mark?: RemoteMark, beforeCommit?: () => void): Promise<Snapshot> => {
    if (typeof name !== 'string' || name.length > 200 || typeof text !== 'string' || !text || text.length > 1024 * 1024) throw new Error(t('desktopSystem.fileInput.badText'));
    await available(event, sessionId, 1, mark);
    // 원격은 저장 직전에 기기 자격을 다시 보고 요청을 받아들인다(importPaths 의 import-files 와 같다).
    return await deps.callBackend({ kind: 'import-text', sessionId, name, text },
      beforeCommit ? { remoteBeforePost: beforeCommit, ...originOf(event, mark) } : originOf(event, mark)) as Snapshot;
  };
  const attachText = (event: IpcMainInvokeEvent | null, value: unknown, name: unknown, text: unknown, mark?: RemoteMark) => exclusive(event, value, sessionId => importText(event, sessionId, name, text, mark));
  deps.handle('lair:attach-text', (event, value: unknown, name: unknown, text: unknown) => attachText(event, value, name, text));
  // 이 창이 만든 글을 같은 대화 확인(available)·import-text 경로로 첨부한다(탭 사본, src/desktop/browser/ipc.ts). 글은 대화 확인을 지난 스냅숏을 받아 만든다.
  // 이 창과 원격(RemoteFileInputs.attachBuilt)이 같은 몸체를 쓴다. event 가 null 이면 원격이고 mark 가 원격 표시다.
  const attachBuilt = (event: IpcMainInvokeEvent | null, value: unknown, make: (state: Snapshot) => Promise<BuiltAttachment>, mark?: RemoteMark, beforeCommit?: () => void) => exclusive(event, value, async sessionId => {
    const state = await available(event, sessionId, 1, mark);
    const before = new Set(state.session?.pendingAttachments?.map(item => item.id) ?? []);
    const built = await make(state);
    const snapshot = await importText(event, sessionId, built.name, built.text, mark, beforeCommit);
    // 앞 스냅숏에 없던 첨부 중 이름이 만든 글과 같은 것이 정확히 하나일 때만 그 번호다(아니면 표에 넣지 않는다).
    const added = (snapshot.session?.pendingAttachments ?? []).filter(item => !before.has(item.id) && item.name === built.name);
    return { snapshot, attachmentId: added.length === 1 ? added[0].id : null };
  });

  deps.handle('lair:paste-image', (event, value: unknown) => exclusive(event, value, async sessionId => {
    await available(event, sessionId, 1);
    const bytes = await clipboardPng();
    await available(event, sessionId, 1);
    return await deps.callBackend({ kind: 'import-image', sessionId, bytes }) as Snapshot;
  }));
  // 미리보기 브라우저 캡처·고르기 크롭 첨부(preview-browser-2026-10-02.md D4). 붙여넣기 이미지와 같은 검사 뒤 같은 import-image 로 간다.
  deps.handle('lair:browser-attach-image', (event, value: unknown, source: unknown) => exclusive(event, value, async sessionId => {
    const item = source as { tabId?: unknown; dataUrl?: unknown; name?: unknown } | null;
    // 첨부 이름(browser-…png)은 백엔드가 형식을 다시 검사한다. 글이 아니면 거절.
    if (item?.name !== undefined && typeof item.name !== 'string') throw new Error(t('desktopSystem.fileInput.badImageName'));
    const name = typeof item?.name === 'string' ? item.name : undefined;
    const request = typeof item?.tabId === 'string' ? { tabId: item.tabId } : typeof item?.dataUrl === 'string' ? { dataUrl: item.dataUrl } : null;
    if (!request) throw new Error(t('desktopSystem.fileInput.badBrowserImage'));
    await available(event, sessionId, 1);
    const bytes = await deps.browserImage(event, request);
    await available(event, sessionId, 1);
    return await deps.callBackend({ kind: 'import-image', sessionId, bytes, ...(name ? { name } : {}) }) as Snapshot;
  }));
  return {
    importFiles: (sessionId, paths, uploadId, beforeCommit, remote) => exclusive(null, sessionId, id => importPaths(null, id, paths, uploadId, beforeCommit, remote)),
    attachText: (sessionId, name, text, remote) => attachText(null, sessionId, name, text, remote),
    attachWorkspaceFiles: (sessionId, paths, remote) => attachWorkspaceFiles(null, sessionId, paths, remote),
    attachFolderFiles: (sessionId, root, paths, remote, beforeCommit) => attachFolderFiles(null, sessionId, root, paths, remote, beforeCommit),
    attachBuilt: (sessionId, make, remote, beforeCommit) => attachBuilt(null, sessionId, make, remote, beforeCommit),
    attachBuiltFromWindow: (event, sessionId, make) => attachBuilt(event, sessionId, make),
  };
}
