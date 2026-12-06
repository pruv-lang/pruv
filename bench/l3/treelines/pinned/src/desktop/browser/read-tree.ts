import { engineText } from '../../shared/engine-text';
import { BROWSER_RESULT_TEXT as RT } from '../../shared/engine-text-browser-results';
import type { BrowserCall, BrowserOutcome, BrowserResult } from '../../shared/preview-agent';
import { editCandidate } from './agent-type';
import { draggableBackends, type DraggableScope } from './read-extra-targets';
import { frameKey, frameOrigin, refOf, type FrameFact, type FrameRef, type FrameSend, type FrameSessions } from './frames';
import { AUX_LINE_LIMIT, DIFF_MAX_BYTES, DIFF_MAX_LINES, DRAGGABLE_LIMIT, FRAME_DEPTH, FRAME_LIMIT, READ_OUTPUT_BYTES } from './read-limits';
import { baselineProblem, buildBaseline, formatTree, keysOf, lineCost, mostlyChanged, planDiff, renderDiff, TOP_FRAME, type Baseline, type DiffMeta, type WalkLine } from './read-diff';
import { createScopeResolver, type ScopeRequest, type ScopeResolver, type ScopeTarget } from './read-scope';
import { sensitiveField } from './sensitive-field';
import { redactSecretText, secretCaptureState, secretCaptureNodes, secretRevision } from './secret-guard';

// 접근성 트리·차이 읽기(tree·diff). preview-browser.ts 의 readTree 에서 옮겼다. 탭·Electron 을 모르고 필요한 칸과 함수만 받는다.

/** 접근성 읽기에서 ref 를 다는 역할. 이름이 없어도 단다(레이블 없는 파일 칸·선택 상자를 채우기·올리기가 못 고르던 일, docs/notes/agent-browser-2026-10-03.md 확인 2·7). */
/** 날짜·시간 입력칸(date·time·datetime-local·month·week) 자체의 역할. 안쪽 연·월·일 spinbutton 은 읽지 않고 이 줄 하나로 채운다(B-1132). */
const DATE_ROLES = new Set(['Date', 'DateTime', 'InputTime']);
const INTERACTIVE_ROLES = new Set(['button', 'link', 'textbox', 'checkbox', 'radio', 'combobox', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'tab', 'searchbox',
  'slider', 'spinbutton', 'switch', 'option', 'listbox', 'treeitem', 'PopUpButton', 'DisclosureTriangle', 'ListBoxOption', ...DATE_ROLES]);
const SKIPPED_ROLES = new Set(['generic', 'none', 'InlineTextBox', 'LineBreak', 'RootWebArea']);
// AX 속성에 HTML autocomplete 용도가 없을 수 있어 입력 역할은 DOM 속성도 확인한다.
const TEXT_INPUT_ROLES = new Set(['textbox', 'searchbox', 'spinbutton', 'combobox']);
type ReadBaseline = Baseline & { secretRevision?: number };

type Params = Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any

/** frame 은 틀 안 요소일 때만: 어느 틀(세션·틀 문서 세대)의 backendNodeId 인지. 틀 문서가 바뀌면 이 ref 는 무효다. */
export interface TreeRefEntry { backendNodeId: number; doc: number; read: number; frame?: FrameRef }

/** 트리·차이 읽기가 읽고 쓰는 탭의 칸 */
export interface TreeTab {
  doc: number;
  readSeq: number;
  refs: Map<string, TreeRefEntry>;
  readBase: ReadBaseline | 'over' | null;
  restoreGen: number;
  shareGen: number;
  mainFrameId: string | null;
  frames: FrameSessions;
}

/** 트리·차이 읽기가 보는 호출 맥락의 칸 */
export interface TreeContext {
  language: BrowserCall['language'];
}

export interface TreeReaderDeps<T extends TreeTab, C extends TreeContext> {
  /** 읽기 순번을 하나 올려 돌려준다(옛 ref 무효) */
  nextRead(): number;
  /** 디버거 명령 하나(호출마다 중단 확인·시간 제한) */
  cdp(tab: T, ctx: C, method: string, params?: Params): Promise<Params>;
  /** 중단 검사 없는 명령 하나(객체 놓기용, 시간 제한만) */
  sendQuiet(tab: T, method: string, params?: Params, sessionId?: string): Promise<Params>;
  /** 틀 세션 명령을 보내는 함수를 만든다 */
  frameSend(tab: T, ctx: C): FrameSend;
  /** 접근성 읽기 하나가 도는 동안만 Accessibility 를 켠다 */
  withAccessibility<R>(tab: T, work: () => Promise<R>): Promise<R>;
  /** 중단·시간 초과는 삼키지 않고 위로 던져야 하는 오류인가 */
  isFatal(error: unknown): boolean;
  /** 이 출처가 탐색 출처 판정을 통과하는가 */
  framePasses(tab: T, origin: string): boolean;
  /** 읽기 결과 머리(주소·제목) */
  readHeadOf(tab: T, language: BrowserCall['language']): string;
  /** 읽기에 참여한 틀을 최종 결과 직전에 다시 가려 어긋난 틀 id 집합을 돌려준다 */
  staleFrames(tab: T, ctx: C, refs: readonly FrameRef[]): Promise<Set<string>>;
  /** ref 가 지금 읽기·문서·틀 문서의 유효한 이름이면 그 항목, 아니면 null(대상 한정 읽기가 ref 를 풀 때) */
  refEntry(tab: T, ref: string): TreeRefEntry | null;
  /** 탭·결과 머리를 붙여 페이지 결과를 만든다 */
  pageResult(call: BrowserCall, tab: T, ctx: C, outcome: BrowserOutcome, body: string): BrowserResult;
}

/** tree·diff 읽기 함수를 만든다. 마크다운 읽기는 다루지 않는다. */
export function createTreeReader<T extends TreeTab, C extends TreeContext>(deps: TreeReaderDeps<T, C>): (call: BrowserCall, tab: T, ctx: C) => Promise<BrowserResult> {
  const resolveScope = createScopeResolver<T, C>({ refEntry: deps.refEntry, cdp: deps.cdp, sendQuiet: deps.sendQuiet });
  return (call, tab, ctx) => readTreeLines(deps, resolveScope, call, tab, ctx);
}

/** ref 표에서 같은 노드를 알아보는 열쇠: 틀 문서(틀 id·틀 문서 세대, 최상위는 빈 칸)와 backendNodeId */
const nodeKey = (frame: FrameRef | undefined, node: number): string => `${frame ? `${frame.frameId}:${frame.frameDoc}:${frame.sessionId ?? ''}:${frame.targetGen}` : ''}|${node}`;

/**
 * 접근성 트리(최상위 프레임)를 들여쓰기 줄로 읽고 ref 표를 만든다.
 * 처음부터 읽는 전체 tree 는 새 읽기 번호로 표를 새로 만들고, 이어 읽기(offset)·대상 한정 읽기(ref·selector)는 유효한 표가 있으면 읽기 번호를 올리지 않고 앞 이름을 그대로 쓰며 새 노드만 더한다.
 */
async function readTreeLines<T extends TreeTab, C extends TreeContext>(deps: TreeReaderDeps<T, C>, resolveScope: ScopeResolver<T, C>, call: BrowserCall, tab: T, ctx: C): Promise<BrowserResult> {
  const { cdp, frameSend, withAccessibility, isFatal, framePasses, readHeadOf, staleFrames, pageResult } = deps;
  const doc = tab.doc;
  const revision = secretRevision(tab);
  const fields = secretCaptureNodes(tab);
  const recorded = fields.length ? new Set(fields.map(field => field.backendNodeId)) : undefined;
  const mode = call.action.op === 'read' ? call.action.mode ?? 'tree' : 'tree';
  const asked = call.action.op === 'read' ? call.action : null;
  // 이어 읽기(offset)·대상 한정 읽기(ref·selector)는 tree 에만 있다(diff 는 인자 검사가 거절한다).
  const offset = mode === 'tree' ? asked?.offset ?? 0 : 0;
  const scopeAsked: ScopeRequest | null = mode !== 'tree' ? null : asked?.ref !== undefined ? { ref: asked.ref } : asked?.selector !== undefined ? { selector: asked.selector } : null;
  let target: ScopeTarget | null = null;
  if (scopeAsked) {
    const found = await resolveScope(tab, ctx, scopeAsked);
    if ('fail' in found) {
      const stale = found.fail === 'stale';
      return pageResult(call, tab, ctx, stale ? 'stale' : 'refused', engineText(stale ? RT.staleRef : found.fail === 'none' ? RT.scopeNone : RT.selectorUnreadable, ctx.language));
    }
    target = found;
  }
  /** 이어 읽기·한정 읽기가 앞 ref 이름을 잇는다(읽기 번호를 올리지 않는다). 유효한 표가 있을 때만: 같은 문서의 현재 읽기 번호 항목이 하나라도 있어야 한다. */
  const seq = tab.readSeq;
  const carried = new Map<string, string>();
  let renamed = false;
  if ((offset > 0 || scopeAsked) && seq > 0) {
    const invalid: string[] = [];
    for (const [name, entry] of tab.refs) {
      if (entry.doc === tab.doc && entry.read === seq && (!entry.frame || tab.frames.valid(entry.frame))) carried.set(nodeKey(entry.frame, entry.backendNodeId), name);
      else invalid.push(name);
    }
    // 표가 너무 커졌으면 이어 쓰지 않고 새 읽기로 간다(아래에서 읽기 번호를 올리고 표를 새로 만든다).
    if (carried.size > 0 && tab.refs.size > DIFF_MAX_LINES * 2) { carried.clear(); renamed = true; }
    else for (const name of invalid) tab.refs.delete(name);
  }
  const keeping = carried.size > 0;
  const send = frameSend(tab, ctx);
  const release = (group: string, session?: string): Promise<unknown> => deps.sendQuiet(tab, 'Runtime.releaseObjectGroup', { objectGroup: group }, session);
  let walked: WalkLine[] = [];
  /** 틀 열쇠(줄 열쇠의 틀 칸) → 그 틀 표지. 틀 안 줄의 ref 가 이 표지를 달고 등록된다. */
  const frameByKey = new Map<string, FrameRef>();
  /** 틀 열쇠 → 그 틀을 알리는 iframe 줄과 이름. 읽는 도중 틀이 바뀌면 이 줄을 '바뀌어 읽지 않음' 으로 바꾼다. */
  const frameLines = new Map<string, { line: WalkLine; name: string }>();
  let read = 0;
  let cost = 0;
  let overflow = false;
  let framesRead = 0;
  let framesTried = 0;
  let framesUnread = 0;
  let facts: Map<string, FrameFact> | null = null;
  let attachTried = false;
  const oneLine = (value: unknown, limit: number): string => redactSecretText(tab, String(value ?? '')).replace(/\s+/g, ' ').trim().slice(0, limit);
  const head = readHeadOf(tab, ctx.language);
  let counted = 0;
  let auxUsed = 0;
  let dragLeft = DRAGGABLE_LIMIT;
  /** 줄 하나를 더한다. 기준 상한(3,000줄·256KB)을 넘으면 거짓(걷기를 멈춘다). 보조 줄(초점·끌기 때문에만 보이는 줄)은 기준에 세지 않아 기존 줄을 밀어내지 않는다. */
  const emit = (line: WalkLine, aux = false): boolean => {
    walked.push(line);
    if (aux) { auxUsed++; return true; }
    cost += lineCost(line, doc);
    if (++counted > DIFF_MAX_LINES || cost > DIFF_MAX_BYTES) { overflow = true; return false; }
    return true;
  };
  /**
   * iframe 요소 하나를 읽을 수 있는지 가른다(G5): 실제 틀 출처가 탐색 출처 판정을 통과할 때만 안을 읽고 ref 를 단다.
   * 불투명 출처(sandbox·data:)와 한도(틀 10개·깊이 3) 밖은 읽지 않는다. 교차 프로세스 틀(최상위 세션 트리에 없는 틀)을 처음 만나면 자동 붙기를 켠다.
   */
  type FrameVerdict = { kind: 'read'; fact: FrameFact; origin: string } | { kind: 'denied'; origin: string } | { kind: 'opaque' } | { kind: 'skipped' };
  const frameVerdict = async (session: string | undefined, nesting: number, backend: number | undefined): Promise<FrameVerdict> => {
    // 읽은 틀이 10개 안이어도 iframe 이 많은 페이지에서 틀마다 명령을 보내지 않도록 살펴보는 횟수에도 상한을 둔다.
    if (backend === undefined || framesRead >= FRAME_LIMIT || nesting + 1 > FRAME_DEPTH || ++framesTried > FRAME_LIMIT * 4) return { kind: 'skipped' };
    try {
      const frameId = await tab.frames.ownerFrame(send, session, backend);
      if (frameId === null) return { kind: 'skipped' };
      let known = facts ??= await tab.frames.scan(send);
      let fact = known.get(frameId);
      if (!fact && !attachTried) {
        attachTried = true;
        if (await tab.frames.acquire('frames')) { known = facts = await tab.frames.scan(send); fact = known.get(frameId); }
      }
      if (!fact) return { kind: 'skipped' };
      const origin = frameOrigin(fact, known);
      if (origin === null) return { kind: 'opaque' };
      return framePasses(tab, origin) ? { kind: 'read', fact, origin } : { kind: 'denied', origin };
    } catch (error) {
      if (isFatal(error)) throw error;
      return { kind: 'skipped' };
    }
  };
  interface Scope { frameId: string | undefined; key: string; session: string | undefined; nesting: number; drag?: DraggableScope }
  /** 틀 문서 하나의 접근성 노드를 문서 순서로 걷는다. 다른 틀 문서의 노드는 건너뛰고(그 틀은 iframe 줄 아래에서 따로 읽는다) 거짓이면 기준 상한에 걸려 멈춘 것이다. */
  const backendOf = (node: Params): number | undefined => typeof node.backendDOMNodeId === 'number' ? node.backendDOMNodeId : undefined;
  const walkTree = async (nodes: Params[], scope: Scope, startDepth: number, rootNode?: Params): Promise<boolean> => {
    const byId = new Map<string, Params>();
    const root = rootNode ?? nodes.find(node => !node.parentId) ?? nodes[0];
    const protectedFields = new Set<Params>();
    // 부모의 AX 이름도 자식 입력칸의 값에서 합성될 수 있다.
    const containsField = new Set<string>();
    const inspections: Promise<void>[] | undefined = secretCaptureState(tab) ? [] : undefined;
    for (const node of nodes) {
      byId.set(String(node.nodeId), node);
      const isField = (scope.session === undefined && recorded?.has(node.backendDOMNodeId))
        || (node.properties ?? []).some((property: Params) =>
          (property.name === 'protected' && property.value?.value === true)
          || (property.name === 'autocomplete' && String(property.value?.value).toLowerCase().split(/\s+/).includes('one-time-code')));
      if (isField) protectedFields.add(node);
      else if (inspections && node.backendDOMNodeId && (TEXT_INPUT_ROLES.has(node.role?.value) || node.role?.value === 'button')) {
        inspections.push(send('DOM.describeNode', { backendNodeId: node.backendDOMNodeId }, scope.session).then(({ node: element }) => {
          const attributes = element.attributes ?? [];
          const attrs = new Map<string, string>();
          for (let i = 0; i < attributes.length; i += 2) attrs.set(attributes[i], attributes[i + 1]);
          if (sensitiveField(element.nodeName, attrs.get('type') ?? '', attrs.get('autocomplete') ?? '')) protectedFields.add(node);
        }));
      }
    }
    if (inspections) await Promise.all(inspections);
    for (const node of protectedFields) {
      let parent = node.parentId;
      while (parent !== undefined && !containsField.has(String(parent))) {
        containsField.add(String(parent));
        parent = byId.get(String(parent))?.parentId;
      }
    }
    // selector나 ref가 입력칸 안의 StaticText에 직접 닿아도 전체 읽기와 같은 가림을 적용한다.
    if (rootNode) {
      let parent = byId.get(String(rootNode.parentId));
      while (parent) {
        if (protectedFields.has(parent)) return true;
        parent = byId.get(String(parent.parentId));
      }
    }
    const shown = new Map<string, string>();
    // 접근성 역할이 없는 끌기 대상은 이 읽기 범위(문서·읽기를 허용한 틀·한정 요소)에서만 DOM 으로 따로 찾고, 읽기 전체가 후보 예산을 함께 쓴다.
    const picked = scope.drag && dragLeft > 0 ? await draggableBackends(send, release, isFatal, scope.drag, dragLeft) : { found: new Set<number>(), tried: 0 };
    const draggable = picked.found;
    dragLeft -= picked.tried;
    // 8KB 출력과 따로 기준 상한(3,000줄·256KB)까지 걷는다. 넘으면 기준을 두지 않는다.
    const stack: Array<{ node: Params; depth: number }> = root ? [{ node: root, depth: startDepth }] : [];
    while (stack.length) {
      const { node, depth } = stack.pop()!;
      if (typeof node.frameId === 'string' && scope.frameId !== undefined && node.frameId !== scope.frameId) continue;
      let childDepth = depth;
      const role = String(node.role?.value ?? '');
      const hiddenValue = protectedFields.has(node);
      // input을 button으로 바꾸면 AX가 value를 name으로 제공하기도 한다.
      const valueName = (hiddenValue && (node.name?.value === node.value?.value || role === 'button')) ||
        (node.name?.sources ?? []).some((source: Params) => !source.superseded && source.value !== undefined && (
          hiddenValue && source.attribute === 'value' || source.type === 'contents' && (hiddenValue || containsField.has(String(node.nodeId)))));
      const name = valueName ? '' : oneLine(node.name?.value, 120);
      const backend = backendOf(node);
      if (/^iframe/i.test(role)) {
        // 틀 안은 이 노드의 자식이 아니라 틀 문서를 따로 읽어 이 줄 아래에 넣는다(허용하지 않은 틀의 안쪽은 어떤 경로로도 싣지 않는다).
        if (node.ignored) continue;
        const verdict = await frameVerdict(scope.session, scope.nesting, backend);
        const body = verdict.kind === 'read' ? engineText(RT.frameRead, ctx.language)(name, verdict.origin)
          : verdict.kind === 'denied' ? engineText(RT.frameDenied, ctx.language)(name, verdict.origin)
            : verdict.kind === 'opaque' ? engineText(RT.frameOpaque, ctx.language)(name) : engineText(RT.frameSkipped, ctx.language)(name);
        const frameLine: WalkLine = { frame: scope.key, depth, node: backend, eligible: false, body };
        if (!emit(frameLine)) return false;
        let inner: Params[] | null = null;
        if (verdict.kind === 'read') {
          try { inner = await tab.frames.tree(send, verdict.fact); } catch (error) { if (isFatal(error)) throw error; }
        }
        if (verdict.kind === 'read' && inner) {
          framesRead++;
          const ref = refOf(verdict.fact);
          const key = frameKey(ref);
          frameByKey.set(key, ref);
          frameLines.set(key, { line: frameLine, name });
          const drag: DraggableScope = ref.sessionId !== undefined ? { session: ref.sessionId } : { session: scope.session, frameOwner: backend };
          if (!await walkTree(inner, { frameId: ref.frameId, key, session: ref.sessionId, nesting: scope.nesting + 1, drag }, depth + 1)) return false;
        } else framesUnread++;
        continue;
      }
      // 편집 후보(editable 이 richtext·plaintext 이고 focusable): 역할이 generic·none 이어도 줄을 건너뛰지 않고 textbox 로 보이며 ref 를 받는다. 이미 받은 속성만 본다.
      const { editor, richtext, focusable } = editCandidate(node.properties as Params[] | undefined);
      // tabindex 로 초점을 받는 요소(hover 메뉴 트리거)와 draggable 요소도 ref 를 받는다(B-1134). 보여 줄 역할은 그대로 둔다.
      const dragTarget = backend !== undefined && draggable.has(backend);
      const focusTarget = !editor && focusable;
      // 이 요소가 초점·끌기 때문에만 보이는 줄이면 보조 줄이다. 초점만 받는 줄은 읽기당 상한을 넘으면 더하지 않고(문서 순서 앞쪽 우선), 끌기 대상 줄은 그 상한과 따로 후보 예산(60)만큼 늘 싣는다.
      const aux = !editor && SKIPPED_ROLES.has(role) && (dragTarget || focusTarget);
      if (!node.ignored && role && (!SKIPPED_ROLES.has(role) || editor || (aux && (dragTarget || auxUsed < AUX_LINE_LIMIT)))) {
        const parentName = shown.get(String(node.parentId));
        if (!(role === 'StaticText' && (!name || (parentName && parentName.includes(name))))) {
          const states: string[] = richtext ? ['richtext'] : [];
          if (dragTarget) states.push('draggable');
          for (const property of (node.properties ?? []) as Params[]) {
            const value = property.value?.value;
            if (property.name === 'checked' && (value === true || value === 'true')) states.push('checked');
            else if (property.name === 'checked' && value === 'mixed') states.push('checked=mixed');
            else if (property.name === 'disabled' && value === true) states.push('disabled');
            else if (property.name === 'focused' && value === true) states.push('focused');
          }
          const value = hiddenValue ? '' : oneLine(node.value?.value, 120);
          // ref 는 읽기마다 다른 이름(r<읽기 번호>-<n>)이라 옛 ref 가 새 요소를 가리키지 못한다. 틀 안 줄도 읽을 수 있다고 가른 틀의 것만 여기까지 온다.
          const line: WalkLine = { frame: scope.key, depth, node: backend, eligible: (INTERACTIVE_ROLES.has(role) || editor || dragTarget || focusTarget) && backend !== undefined,
            body: `${SKIPPED_ROLES.has(role) ? (editor ? 'textbox' : dragTarget ? 'draggable' : 'focusable') : role}${name ? ` "${name}"` : ''}${value ? engineText(RT.readValue, ctx.language)(JSON.stringify(value)) : ''}${states.length ? ` (${states.join(', ')})` : ''}` };
          if (!emit(line, aux)) return false;
          if (name) shown.set(String(node.nodeId), name);
          childDepth = depth + 1;
        }
      }
      if (hiddenValue || DATE_ROLES.has(role)) continue;
      const children = ((node.childIds ?? []) as string[]).map(id => byId.get(String(id))).filter((child): child is Params => Boolean(child));
      for (let index = children.length - 1; index >= 0; index--) stack.push({ node: children[index]!, depth: childDepth });
    }
    return true;
  };
  // 접근성은 틀 읽기까지 켜 둔다(읽기마다 이유가 따로라 다른 읽기가 끝나도 끄지 않는다).
  let missing = false;
  await withAccessibility(tab, async () => {
    const tree = target?.frame ? null : await cdp(tab, ctx, 'Accessibility.getFullAXTree');
    const mainFrame = target?.frame ? undefined : (await cdp(tab, ctx, 'Page.getFrameTree')).frameTree?.frame?.id as string | undefined;
    // 이어 읽기·대상 한정 읽기는 유효한 표가 있으면 읽기 번호를 올리지 않는다(새 노드의 이름 접두만 따로 받는다).
    if (keeping) read = seq;
    else read = tab.readSeq = deps.nextRead();
    if (!target) {
      await walkTree((tree?.nodes ?? []) as Params[], { frameId: mainFrame ?? tab.mainFrameId ?? undefined, key: TOP_FRAME, session: undefined, nesting: 0, drag: {} }, 0);
      return;
    }
    if (!target.frame) {
      const nodes = (tree?.nodes ?? []) as Params[];
      const root = nodes.find(node => node.backendDOMNodeId === target!.backendNodeId);
      if (!root) { missing = true; return; }
      await walkTree(nodes, { frameId: mainFrame ?? tab.mainFrameId ?? undefined, key: TOP_FRAME, session: undefined, nesting: 0, drag: { element: target!.backendNodeId } }, 0, root);
      return;
    }
    // 틀 안 요소: 그 틀 문서의 트리에서 찾고, 끝의 틀 재검사에 그 틀을 넣는다.
    const want = target.frame;
    const fact = (facts ??= await tab.frames.scan(send)).get(want.frameId);
    if (!fact || !tab.frames.valid(want) || fact.frameDoc !== want.frameDoc || fact.targetGen !== want.targetGen || fact.sessionId !== want.sessionId) { missing = true; return; }
    const inner = await tab.frames.tree(send, fact);
    const root = inner.find(node => node.backendDOMNodeId === target!.backendNodeId);
    if (!root) { missing = true; return; }
    const ref = refOf(fact);
    const key = frameKey(ref);
    frameByKey.set(key, ref);
    await walkTree(inner, { frameId: ref.frameId, key, session: ref.sessionId, nesting: Math.max(1, fact.depth), drag: { session: ref.sessionId, element: target!.backendNodeId } }, 0, root);
  });
  if (missing) return pageResult(call, tab, ctx, scopeAsked && 'ref' in scopeAsked ? 'stale' : 'refused', engineText(scopeAsked && 'ref' in scopeAsked ? RT.staleRef : RT.scopeNotInTree, ctx.language));
  // 최종 결과를 만들기 직전에 참여한 틀을 모두 다시 검사한다(G3): 틀 문서 세대·세션·출처 판정이 어긋난 틀은 본문을 빼고 그 틀의 iframe 줄만 남긴다.
  const staleIds = await staleFrames(tab, ctx, [...frameByKey.values()]);
  if (secretRevision(tab) !== revision) return pageResult(call, tab, ctx, 'stale', engineText(RT.staleRef, ctx.language));
  const staleKeys = new Set([...frameByKey].filter(([, ref]) => staleIds.has(ref.frameId)).map(([key]) => key));
  const frameChanged = staleKeys.size > 0;
  if (frameChanged) {
    walked = walked.filter(line => !staleKeys.has(line.frame));
    for (const key of staleKeys) {
      const found = frameLines.get(key);
      if (found) found.line.body = engineText(RT.frameStale, ctx.language)(found.name);
    }
  }
  const frameTail = [framesUnread > 0 ? engineText(RT.frameUnreadable, ctx.language)(framesUnread) : '', frameChanged ? engineText(RT.frameChanged, ctx.language) : ''].filter(Boolean);
  const meta: DiffMeta = { sessionId: call.sessionId, doc, restoreGen: tab.restoreGen, shareGen: tab.shareGen };
  const keys = overflow ? [] : keysOf(walked, doc);
  /** 읽은 줄 번호와 같은 자리의 ref 이름 표(formatTree·renderDiff 의 refAt)를 ref 표로 만든다. 틀 안 줄은 틀 표지를 단다. */
  const registered = (refAt: ReadonlyArray<string | undefined>, entries = new Map<string, TreeRefEntry>()): Map<string, TreeRefEntry> => {
    walked.forEach((line, index) => {
      const ref = refAt[index];
      if (ref === undefined || line.node === undefined) return;
      const frame = line.frame === TOP_FRAME ? undefined : frameByKey.get(line.frame);
      entries.set(ref, { backendNodeId: line.node, doc, read, ...(frame ? { frame } : {}) });
    });
    return entries;
  };
  let intro = '';
  // 틀이 바뀐 읽기는 줄이 빠진 결과라 차이를 내지도 기준으로 두지도 않는다.
  if (mode === 'diff' && !frameChanged) {
    const previous = tab.readBase;
    const base = previous && previous !== 'over' && (previous.secretRevision ?? 0) !== revision ? null : previous;
    let problem = baselineProblem(base, meta) ?? (overflow ? 'limit' : null);
    if (!problem && base && base !== 'over') {
      const plan = planDiff(base, keys, walked);
      if (mostlyChanged(plan, base.keys.length, walked.length)) problem = 'half';
      else {
        const out = renderDiff(plan, walked, { language: ctx.language, head, read, limit: READ_OUTPUT_BYTES });
        tab.refs = registered(out.refAt);
        // 잘린 차이 읽기는 기준을 지워 다음 diff 가 전체 읽기로 가게 한다.
        tab.readBase = out.truncated || tab.doc !== doc ? null : buildBaseline(meta, walked, keys, out.refAt);
        if (tab.readBase && revision) tab.readBase.secretRevision = revision;
        return pageResult(call, tab, ctx, 'done', [out.text, ...frameTail].join('\n'));
      }
    }
    if (problem) intro = `${engineText(RT.diffFull, ctx.language)(engineText(RT.diffReason, ctx.language)(problem))}\n`;
  }
  const total = walked.length;
  const scopeLine = scopeAsked ? engineText(RT.treeScope, ctx.language)('ref' in scopeAsked ? 'ref' : 'selector', oneLine('ref' in scopeAsked ? scopeAsked.ref : scopeAsked.selector, 120)) : '';
  // 이어 읽기·한정 읽기가 유효한 표를 이으면 앞 이름을 그대로 쓰고 새 노드만 새 접두(읽기 번호는 올리지 않고 받은 번호)로 이름을 짓는다.
  let fresh = 0;
  let prefix = 0;
  const keepName = (line: WalkLine): string | undefined => {
    if (!line.eligible || line.node === undefined) return undefined;
    const key = nodeKey(line.frame === TOP_FRAME ? undefined : frameByKey.get(line.frame), line.node);
    let name = carried.get(key);
    if (name === undefined) {
      if (!prefix) prefix = deps.nextRead();
      name = `r${prefix}-${++fresh}`;
      carried.set(key, name);
    }
    return name;
  };
  const renamedLine = renamed ? engineText(RT.refsRenamed, ctx.language) : '';
  // 400: 끝 줄 몫
  const output = formatTree(walked, read, Buffer.byteLength(head) + (scopeLine ? Buffer.byteLength(scopeLine) + 1 : 0) + (renamedLine ? Buffer.byteLength(renamedLine) + 1 : 0) + 400, READ_OUTPUT_BYTES, offset, keeping ? keepName : undefined);
  // 한정 읽기만 앞 표에 더한다. 전체를 다시 걸은 읽기는 이번 걸음의 이름으로 표를 바꿔 없어진 노드 항목이 사라지게 한다.
  if (keeping && scopeAsked) registered(output.refAt, tab.refs);
  else tab.refs = registered(output.refAt);
  // 차이 읽기 기준은 전체 tree(처음·이어 읽기)만 새로 둔다. 한정 읽기는 건드리지 않는다.
  if (!scopeAsked) {
    tab.readBase = tab.doc !== doc || frameChanged ? null : overflow ? 'over' : buildBaseline(meta, walked, keys, output.refAt);
    if (tab.readBase && tab.readBase !== 'over' && revision) tab.readBase.secretRevision = revision;
  }
  const shown = offset > 0 && offset >= total ? [engineText(RT.treeNoMore, ctx.language)(total)] : output.out;
  const tail = [output.truncated ? engineText(RT.treeMore, ctx.language)(output.next, total) : '', overflow ? engineText(RT.treeOverflow, ctx.language)(total) : '', ...frameTail].filter(Boolean);
  return pageResult(call, tab, ctx, 'done', intro + [head, ...(renamedLine ? [renamedLine] : []), ...(scopeLine ? [scopeLine] : []), ...shown, ...tail].join('\n'));
}
