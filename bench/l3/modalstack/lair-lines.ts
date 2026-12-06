function focusables(root: HTMLElement) {
  const found = root.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), a[href], summary, [contenteditable="true"], [tabindex]:not([tabindex="-1"])');
  const shown = Array.from(found).filter(item => !item.closest('[hidden], .hidden, [inert]') && item.getClientRects().length > 0);
  // 같은 name 라디오 묶음은 브라우저가 Tab 으로 한 곳만 거친다: 선택된 것, 선택이 없으면 첫 것만 센다(다른 문서의 요소도 있어 instanceof 대신 속성으로 본다).
  const radio = (item: HTMLElement): item is HTMLInputElement => item.tagName === 'INPUT' && (item as HTMLInputElement).type === 'radio' && Boolean((item as HTMLInputElement).name);
  const targets = new Map<Element, Map<string, HTMLInputElement>>();
  for (const item of shown) {
    if (!radio(item)) continue;
    const group = targets.get(item.form ?? root) ?? new Map<string, HTMLInputElement>();
    targets.set(item.form ?? root, group);
    const held = group.get(item.name);
    if (!held || (item.checked && !held.checked)) group.set(item.name, item);
  }
  return shown.filter(item => !radio(item) || targets.get(item.form ?? root)?.get(item.name) === item);
}
let focusReturn: (previous: HTMLElement | null) => HTMLElement | null = previous => previous;
interface ModalEntry { overlay: HTMLElement; root: HTMLElement; previous: HTMLElement | null }
const stack: ModalEntry[] = [];
let titleSeq = 0;
const marked = new Set<HTMLElement>();
/** 모달이 떠 있는 문서마다 새로 붙는 최상위 요소를 지켜보는 관찰자(주 창과 미리보기 브라우저 별도 창 문서) */
const watchers = new Map<Document, MutationObserver>();
function topIn(doc: Document): ModalEntry | undefined {
  for (let index = stack.length - 1; index >= 0; index--) if (stack[index].overlay.ownerDocument === doc) return stack[index];
  return undefined;
}

function blockBehind(): void {
  const docs = new Set(stack.map(entry => entry.overlay.ownerDocument));
  const want = new Set<HTMLElement>();
  // 자식 창 문서의 요소는 주 창의 HTMLElement 생성자 소속이 아니라 instanceof 대신 nodeType 으로 거른다.
  for (const doc of docs) {
    const top = topIn(doc)!.overlay;
    for (const element of Array.from(doc.body?.children ?? [])) if (element.nodeType === 1 && element !== top && !element.hasAttribute('data-lair-overlay-free')) want.add(element as HTMLElement);
  }
  for (const element of Array.from(marked)) if (!want.has(element)) { setInert(element, 'modal', false); marked.delete(element); }
  for (const element of want) if (!marked.has(element)) { setInert(element, 'modal', true); marked.add(element); }
  for (const [doc, watcher] of Array.from(watchers)) if (!docs.has(doc)) { watcher.disconnect(); watchers.delete(doc); }
  for (const doc of docs) {
    if (watchers.has(doc) || !doc.body) continue;
    const watcher = new MutationObserver(blockBehind);
    watcher.observe(doc.body, { childList: true });
    watchers.set(doc, watcher);
  }
}
export function isTopModal(overlay: HTMLElement): boolean {
  const doc = overlay.ownerDocument;
  if (topIn(doc)?.overlay !== overlay) return false;
  const active = doc.activeElement;
  return !active || active === doc.body || overlay.contains(active);
}
export const MODAL_OPEN_EVENT = 'lair-modal-open';
export function openModal(overlay: HTMLElement, root: HTMLElement, initial: HTMLElement | null): () => void {
  const doc = overlay.ownerDocument;
  // 네이티브 모달(명령 팔레트)이 떠 있으면 먼저 닫는다. 브라우저 최상위 층 아래에서는 모달이 보이지도 닿지도 않는데
  // 문서에 건 키 처리는 받아, 팔레트를 향한 Enter가 보이지 않는 확인을 승인할 수 있다(구현 감사 3차 1번).
  for (const open of Array.from(doc.querySelectorAll<HTMLDialogElement>('dialog[open]'))) open.close();
  doc.defaultView?.dispatchEvent(new Event(MODAL_OPEN_EVENT));
  const previous = doc.activeElement as HTMLElement | null;
  // 이름표가 없는 대화 상자는 제목 요소를 가리킨다. aria-label 이 이미 있으면 그대로 둔다.
  const heading = root.querySelector<HTMLElement>('.modal-title, .rename-modal-title');
  if (heading && !root.hasAttribute('aria-label') && !root.hasAttribute('aria-labelledby')) {
    if (!heading.id) heading.id = `modal-title-${++titleSeq}`;
    root.setAttribute('aria-labelledby', heading.id);
  }
  const onKey = (event: KeyboardEvent) => {
    if (event.key !== 'Tab') return;
    const items = focusables(root);
    if (!items.length) return;
    const first = items[0]; const last = items[items.length - 1];
    if (event.shiftKey && doc.activeElement === first) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && doc.activeElement === last) { event.preventDefault(); first.focus(); }
  };
  root.addEventListener('keydown', onKey);
  const entry: ModalEntry = { overlay, root, previous };
  stack.push(entry);
  overlay.style.zIndex = String(10000 + stack.length);
  blockBehind();
  initial?.focus();
  let released = false;
  return () => {
    if (released) return;
    released = true;
    root.removeEventListener('keydown', onKey);
    const index = stack.indexOf(entry);
    const wasTop = topIn(doc) === entry;
    if (index >= 0) stack.splice(index, 1);
    blockBehind();
    if (!wasTop) return;
    const below = topIn(doc);
    if (below) {
      // 같은 문서의 아래 모달로 돌아간다. 열기 전 요소가 그 모달 밖이면 그 모달의 첫 자리로.
      const back = previous && below.root.contains(previous) ? previous : focusables(below.root)[0] ?? null;
      back?.focus();
      return;
    }
    focusWhenReady(focusReturn(previous));
  };
}
function focusWhenReady(target: HTMLElement | null, tries = 6): void {
  if (!target?.isConnected) return;
  const doc = target.ownerDocument;
  target.focus();
  if (doc.activeElement === target || tries <= 0) return;
  (doc.defaultView ?? window).requestAnimationFrame(() => {
    const now = doc.activeElement;
    if (now && now !== doc.body) return;
    focusWhenReady(target, tries - 1);
  });
}
