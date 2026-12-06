import { basename } from 'node:path';
import type { NativeImage } from 'electron';
import { engineText } from '../../shared/engine-text';
import { BROWSER_RESULT_TEXT as RT } from '../../shared/engine-text-browser-results';
import type { BrowserActionRisk } from '../../shared/browser-origins';
import type { PreviewTab } from '../../shared/contracts';
import type { BrowserAction, BrowserCall, BrowserOutcome, BrowserResult } from '../../shared/preview-agent';
import { buildRisk, dialogSignature, grantsCover, judgeDialog, judgeFacts, judgePress, judgeUpload, normalizeAction, pressKind, readFacts, riskFocusExpression, riskPointExpression, riskSelectorExpression, RISK_INSPECT_FUNCTION, summarizeText, targetSignature, type FactsRead, type RiskFacts, type RiskTokenRecord, type RiskTokens } from './action-risk';
import { frameKey, type FrameRef } from './frames';

/**
 * 위험 동작 관문(docs/notes/browser-cowork-2026-10-18.md D2·논쟁 2·3)을 preview-browser.ts 에서 옮김.
 * 관문까지만 옮기고 실제 동작(perform)은 거기 남는다. 탭·호출 문맥·ref 칸은 이 구역이 읽는 칸만 둔 구조 타입으로 받는다.
 */

/** 관문이 읽는 탭 칸만 둔 구조 타입(preview-browser.ts 의 Tab 을 그대로 넘긴다) */
export interface RiskTab {
  closed: boolean;
  suspended: boolean;
  capturing: number;
  doc: number;
  shareGen: number;
  humanGen: number;
  userTurn: boolean;
  human: object | null;
  mainFrameId: string | null;
  view: { webContents: { getURL(): string } };
  info: { id: string; dialog?: PreviewTab['dialog']; takeover?: unknown };
}

/** 관문이 읽는 에이전트 호출 문맥 칸 */
export interface RiskContext {
  language: BrowserCall['language'];
  controller: { signal: { aborted: boolean } };
}

/** 관문이 읽는 ref 칸(틀 안 요소면 frame 이 있다) */
export interface RiskRef { backendNodeId: number; frame?: FrameRef }

export interface RiskGateDeps<T extends RiskTab, C extends RiskContext, R extends RiskRef> {
  riskTokens: RiskTokens;
  /** 주소가 http·https 인가(preview-browser.ts 의 isWebUrl) */
  isWebUrl(url: string): boolean;
  isLocalUrl(url: string): boolean;
  redactUrl(url: string): string;
  /** 주소의 출처(preview-browser.ts 의 originOf) */
  originOf(url: string): string;
  attemptKeyOf(value: { sessionId: string; turnId: string; attemptId: string }): string;
  fitImage(image: NativeImage, side: number): NativeImage;
  /** 승인 카드 그림 규칙(단계 그림과 같은 값) */
  stepImageSide: number;
  stepImageBytes: number;
  stepImageMs: number;
  evalIso(tab: T, ctx: C, expression: string): Promise<unknown>;
  callOnRef(tab: T, ctx: C, target: R, fn: string, args?: unknown[]): Promise<Record<string, any> | null>; // eslint-disable-line @typescript-eslint/no-explicit-any
  refEntry(tab: T, ref: string): R | null;
  frameWhere(tab: T, ctx: C, entry: R): Promise<{ origin: string | null; url: string }>;
  shotPoint(call: BrowserCall, tab: T, ctx: C, x: unknown, y: unknown): Promise<{ x: number; y: number } | BrowserResult>;
  rethrowAbort(error: unknown): void;
  grab(tab: T): Promise<NativeImage>;
  /** 정지 판정 요청(suspender.request) */
  requestSuspend(): void;
  within<V>(work: Promise<V>, ms: number, stop: () => boolean): Promise<{ value: V } | null>;
  pageResult(call: BrowserCall, tab: T, ctx: C, outcome: BrowserOutcome, body: string): BrowserResult;
  pageOf(tab: T, ctx: C): NonNullable<BrowserResult['page']>;
  result(call: BrowserCall, outcome: BrowserOutcome, body: string, extra?: Partial<BrowserResult>): BrowserResult;
}

export function createRiskGate<T extends RiskTab, C extends RiskContext, R extends RiskRef>(deps: RiskGateDeps<T, C, R>) {
  const { riskTokens, isWebUrl, isLocalUrl, redactUrl, originOf, attemptKeyOf, fitImage, evalIso, callOnRef, refEntry, frameWhere, shotPoint, rethrowAbort, grab,
    requestSuspend, within, pageResult, pageOf, result, stepImageSide: STEP_IMAGE_SIDE, stepImageBytes: STEP_IMAGE_BYTES, stepImageMs: STEP_IMAGE_MS } = deps;

  /** 관문 대상 페이지의 주소: 최상위 주소가 http·https 이고 로컬 주소가 아닐 때만. 아니면 null. */
  function gatedUrl(tab: T): string | null {
    const url = tab.view.webContents.getURL();
    return isWebUrl(url) && !isLocalUrl(url) ? url : null;
  }
  /** 대상 요소를 페이지에서 한 번 읽는다(ref 를 푼 노드, 선택자, 좌표의 elementFromPoint, 초점 요소). 대상을 못 정하면 none(실제 동작이 알아서 거절한다), 읽기에 실패하면 fail. 중단은 위로 던진다. */
  async function readRisk(call: BrowserCall, tab: T, ctx: C, action: Extract<BrowserAction, { op: 'click' | 'type' | 'press' }>): Promise<FactsRead> {
    try {
      if (action.op === 'press') return readFacts(await evalIso(tab, ctx, riskFocusExpression()));
      if (action.op === 'type') {
        // ref 없는 type 은 submit 을 실제 동작이 거절하므로 대상 없음으로 둔다.
        const entry = action.ref ? refEntry(tab, action.ref) : null;
        return entry ? readFacts(await callOnRef(tab, ctx, entry, RISK_INSPECT_FUNCTION, ['self'])) : { state: 'none' };
      }
      if (action.x !== undefined || action.y !== undefined) {
        if (action.ref || action.selector) return { state: 'none' };
        const point = await shotPoint(call, tab, ctx, action.x, action.y);
        return 'kind' in point ? { state: 'none' } : readFacts(await evalIso(tab, ctx, riskPointExpression(point.x, point.y)));
      }
      if (action.ref) {
        const entry = refEntry(tab, action.ref);
        return entry ? readFacts(await callOnRef(tab, ctx, entry, RISK_INSPECT_FUNCTION, ['self'])) : { state: 'none' };
      }
      if (action.selector) return readFacts(await evalIso(tab, ctx, riskSelectorExpression(action.selector)));
      return { state: 'none' };
    } catch (error) {
      rethrowAbort(error);
      return { state: 'fail' };
    }
  }
  /** 승인 카드 그림: 단계 그림과 같은 규칙(긴 쪽 1280, JPEG 250KB 이하). 안 되면 null. */
  function jpegUnder(captured: Electron.NativeImage): { data: string; width: number; height: number } | null {
    let current = fitImage(captured, STEP_IMAGE_SIDE);
    let jpeg = current.toJPEG(60);
    if (jpeg.length > STEP_IMAGE_BYTES) jpeg = current.toJPEG(40);
    for (let round = 0; round < 4 && jpeg.length > STEP_IMAGE_BYTES; round++) {
      const size = current.getSize();
      current = current.resize({ width: Math.max(1, Math.round(size.width * 0.75)), height: Math.max(1, Math.round(size.height * 0.75)), quality: 'good' });
      jpeg = current.toJPEG(40);
    }
    if (jpeg.length > STEP_IMAGE_BYTES) return null;
    const size = current.getSize();
    return { data: jpeg.toString('base64'), width: size.width, height: size.height };
  }
  /** 승인 카드에 붙일 지금 화면: 기존 캡처 경로(grab), 1.5초 상한, 캡처 중에는 tab.capturing 으로 정지를 막는다. 실패하면 없이. */
  async function riskImage(tab: T, ctx: C): Promise<{ data: string; width: number; height: number } | undefined> {
    if (tab.closed || tab.suspended || tab.info.dialog) return undefined;
    tab.capturing++;
    const work = (async () => {
      const captured = await grab(tab);
      return captured.isEmpty() ? null : jpegUnder(captured);
    })();
    const release = (): void => { tab.capturing--; requestSuspend(); };
    void work.then(release, release);
    const shot = await within(work, STEP_IMAGE_MS, () => ctx.controller.signal.aborted || tab.closed || tab.info.dialog !== undefined);
    return shot?.value ?? undefined;
  }
  const riskStale = (call: BrowserCall, tab: T, ctx: C): BrowserResult =>
    pageResult(call, tab, ctx, 'stale', engineText(RT.riskStale, ctx.language));

  /**
   * 바깥 웹 페이지의 click·press(Enter·Space)·type(submit)·dialog(accept) 앞의 관문. null 이면 그대로 실행하고, 아니면 보내지 않고 돌려줄 결과다(needs-approval 또는 stale).
   * 위험 판정은 대상 ref 를 푼 노드에 페이지 검사 한 번이다. 검사에 실패하면 unknown. 겹친 모든 종류가 이 출처의 다시 묻지 않기에 있고 사람 전용이 없으면 묻지 않는다.
   * grant 가 붙은 호출은 토큰을 꺼내 시도·탭·문서 세대·프레임·같이 쓰기 세대·사람 개입 세대·동작·대상 서명이 모두 같을 때만 실행한다(아니면 stale, 새 승인을 저절로 열지 않는다).
   */
  async function riskGate(call: BrowserCall, tab: T, ctx: C): Promise<BrowserResult | null> {
    const action = call.action;
    if (action.op !== 'click' && action.op !== 'press' && action.op !== 'type' && action.op !== 'dialog') return null;
    // 승인 토큰을 단 호출이 관문 밖으로 빠지면(그사이 로컬 페이지로 바뀜·확인창이 닫힘·대상이 없어짐) 토큰을 버리고 실행하지 않는다(감사 f982ac5c 필수 1).
    const granted = action.grant;
    const pass = (): BrowserResult | null => {
      if (granted === undefined) return null;
      riskTokens.drop(granted);
      return riskStale(call, tab, ctx);
    };
    if (action.op === 'type' && action.submit !== true) return pass();
    if (action.op === 'dialog' && (action.accept !== true || !tab.info.dialog)) return pass();
    const pressing = action.op === 'press' ? pressKind(String(action.key ?? '')) : null;
    if (action.op === 'press' && pressing === null) return pass();
    // 틀 안 대상(click·type 의 틀 ref)은 최상위가 아니라 그 틀의 실제 출처·주소로 본다. '최상위가 로컬이면 통과'를 적용하지 않고,
    // 틀의 출처를 읽지 못하면(불투명 출처 포함) 판단 불가로 보고 묻는다(G5). 실행 직전(승인 뒤 첫 실행 포함)에도 같은 값을 다시 읽는다.
    const frameRef = action.op === 'type' ? action.ref : action.op === 'click' && action.x === undefined && action.y === undefined ? action.ref : undefined;
    const frameEntry = frameRef ? refEntry(tab, frameRef) : null;
    const frameAt = frameEntry?.frame ? await frameWhere(tab, ctx, frameEntry) : null;
    const framed = frameAt !== null && (frameAt.origin === null || !isLocalUrl(frameAt.origin));
    const url = framed ? (frameAt?.url || tab.view.webContents.getURL()) : gatedUrl(tab);
    if (!url) return pass();
    let risks: BrowserActionRisk[];
    let facts: RiskFacts | null = null;
    let signature: string;
    let dialog: string | undefined;
    if (action.op === 'dialog') {
      const pending = tab.info.dialog!;
      risks = judgeDialog(pending.type, pending.message);
      signature = dialogSignature(pending.type, pending.message);
      dialog = pending.message;
    } else {
      const read = await readRisk(call, tab, ctx, action);
      if (read.state === 'none') return pass();
      facts = read.state === 'ok' ? read.facts : null;
      risks = action.op === 'press' ? judgePress(facts, pressing!) : judgeFacts(facts, { implicit: action.op === 'type' });
      // 서명에는 대상 노드 번호(ref·입력 대상)도 묶는다. 같은 이름의 다른 단추로 바뀌면 승인이 쓰이지 않는다(감사 6beaa2da 필수 2).
      const nodeRef = action.op === 'type' ? action.ref : action.op === 'click' && action.x === undefined && action.y === undefined ? action.ref : undefined;
      const nodeId = nodeRef ? refEntry(tab, nodeRef)?.backendNodeId : undefined;
      signature = facts ? `${targetSignature(facts)}${nodeId !== undefined ? `|#${nodeId}` : ''}` : 'unknown';
    }
    // 틀 안 대상의 허가·일회성 표지는 틀 출처로 건다(최상위 사이트 허용·다른 틀과 합치지 않는다). 틀을 못 읽었으면 출처가 없어 묻는 쪽으로만 간다.
    const origin = framed ? (frameAt?.origin ?? '') : originOf(url);
    const tokenFrame = frameEntry?.frame ? `${frameEntry.frame.frameId}|${frameAt?.origin ?? '?'}|${frameKey(frameEntry.frame)}` : tab.mainFrameId ?? '';
    const expected: RiskTokenRecord = { attempt: attemptKeyOf(call), tabId: tab.info.id, doc: tab.doc, frame: tokenFrame, shareGen: tab.shareGen, humanGen: tab.humanGen,
      action: normalizeAction(action), target: signature, risks: risks.join(',') };
    if (action.grant !== undefined) {
      // 승인 뒤 첫 실행: 저장한 다시 묻지 않기보다 먼저 일회성 토큰을 본다(감사 6beaa2da 필수 1).
      // 사람이 개입했거나(넘겨받음·사람 차례·사람에게 넘김) 어느 칸이든 다르면 실행하지 않는다. 토큰은 맞든 틀리든 한 번 쓰면 버린다.
      const matched = riskTokens.take(action.grant, expected);
      if (tab.info.takeover || tab.userTurn || tab.human || !matched) return riskStale(call, tab, ctx);
      return null;
    }
    // 이 사이트의 이 종류는 다시 묻지 않기로 했다.
    if (risks.length > 0 && grantsCover(origin, risks, call.actionGrants, call.riskModes)) return null;
    if (risks.length === 0) return null;
    const token = riskTokens.issue(expected);
    const text = action.op === 'type' && typeof action.text === 'string' ? summarizeText(action.text, facts?.secret === true) : undefined;
    const risk = buildRisk({ risks, op: action.op, token, origin, url: redactUrl(url), facts, ...(text ? { text } : {}), ...(dialog !== undefined ? { dialog } : {}) }, tab);
    // 카드에 틀 안 요소임이 보이게 한다(출처 칸은 위 origin = 틀 출처).
    if (frameEntry?.frame) risk.target = { role: `iframe › ${risk.target?.role || 'element'}`, name: risk.target?.name ?? '' };
    const image = await riskImage(tab, ctx);
    if (image) risk.image = image;
    return result(call, 'needs-approval', engineText(RT.riskNeedsApproval, ctx.language)(risks.join(', ')), { tabId: tab.info.id, page: pageOf(tab, ctx), risk });
  }

  /**
   * browser_upload 의 관문(묶음 C C1). 최상위나 대상 틀의 실제 출처가 로컬이 아닐 때만 건다(로컬이면 null). 위험은 ['upload'], 버튼 경로면 그 요소의 클릭 판정 종류가 겹친다.
   * 대상 서명에는 요소 사실·노드 번호에 더해 사본 경로·크기·SHA-256 목록을 넣어 파일이 바뀌면 다시 묻는다. 토큰 소비 규칙(시도·탭·문서·틀·세대·동작·서명)은 riskGate 와 같다.
   */
  async function gateUpload(call: BrowserCall, tab: T, ctx: C, entry: R, files: readonly string[], meta: ReadonlyArray<{ size: number; sha256: string }> | undefined, button: boolean): Promise<BrowserResult | null> {
    const action = call.action;
    if (action.op !== 'upload') return null;
    const pass = (): BrowserResult | null => {
      if (action.grant === undefined) return null;
      riskTokens.drop(action.grant);
      return riskStale(call, tab, ctx);
    };
    const frameAt = entry.frame ? await frameWhere(tab, ctx, entry) : null;
    const framed = frameAt !== null && (frameAt.origin === null || !isLocalUrl(frameAt.origin));
    const url = framed ? (frameAt?.url || tab.view.webContents.getURL()) : gatedUrl(tab);
    if (!url) return pass();
    let facts: RiskFacts | null = null;
    try {
      const read = readFacts(await callOnRef(tab, ctx, entry, RISK_INSPECT_FUNCTION, ['self']));
      if (read.state === 'ok') facts = read.facts;
    } catch (error) { rethrowAbort(error); }
    const risks = judgeUpload(facts, button);
    const copies = JSON.stringify(files.map((file, index) => [file, meta?.[index]?.size ?? 0, meta?.[index]?.sha256 ?? '']));
    const signature = `${facts ? targetSignature(facts) : 'unknown'}|#${entry.backendNodeId}|${copies}`;
    const origin = framed ? (frameAt?.origin ?? '') : originOf(url);
    const tokenFrame = entry.frame ? `${entry.frame.frameId}|${frameAt?.origin ?? '?'}|${frameKey(entry.frame)}` : tab.mainFrameId ?? '';
    const expected: RiskTokenRecord = { attempt: attemptKeyOf(call), tabId: tab.info.id, doc: tab.doc, frame: tokenFrame, shareGen: tab.shareGen, humanGen: tab.humanGen,
      action: normalizeAction(action), target: signature, risks: risks.join(',') };
    if (action.grant !== undefined) {
      const matched = riskTokens.take(action.grant, expected);
      if (tab.info.takeover || tab.userTurn || tab.human || !matched) return riskStale(call, tab, ctx);
      return null;
    }
    if (grantsCover(origin, risks, call.actionGrants, call.riskModes)) return null;
    const token = riskTokens.issue(expected);
    const risk = buildRisk({ risks, op: 'upload', token, origin, url: redactUrl(url), facts }, tab);
    risk.files = files.map((file, index) => ({ name: basename(file), size: meta?.[index]?.size ?? 0 }));
    if (entry.frame) risk.target = { role: `iframe › ${risk.target?.role || 'element'}`, name: risk.target?.name ?? '' };
    const image = await riskImage(tab, ctx);
    if (image) risk.image = image;
    return result(call, 'needs-approval', engineText(RT.riskNeedsApproval, ctx.language)(risks.join(', ')), { tabId: tab.info.id, page: pageOf(tab, ctx), risk });
  }

  /**
   * 업로드 버튼을 누르기 전에 그 버튼의 클릭 위험 종류만 본다(upload 는 넣지 않는다). 최상위나 대상 틀이 로컬이면 null(관문 대상 아님).
   * 검사에 실패하면 judgeFacts(null) 이 돌려주는 unknown 이 들어 있다. 빈 배열이면 보통 버튼이라 누른 뒤에 관문을 거쳐도 된다.
   */
  async function buttonClickRisks(tab: T, ctx: C, entry: R): Promise<BrowserActionRisk[] | null> {
    const frameAt = entry.frame ? await frameWhere(tab, ctx, entry) : null;
    const framed = frameAt !== null && (frameAt.origin === null || !isLocalUrl(frameAt.origin));
    const url = framed ? (frameAt?.url || tab.view.webContents.getURL()) : gatedUrl(tab);
    if (!url) return null;
    let facts: RiskFacts | null = null;
    try {
      const read = readFacts(await callOnRef(tab, ctx, entry, RISK_INSPECT_FUNCTION, ['self']));
      if (read.state === 'ok') facts = read.facts;
    } catch (error) { rethrowAbort(error); }
    return judgeFacts(facts);
  }

  return { riskGate, gateUpload, buttonClickRisks };
}
