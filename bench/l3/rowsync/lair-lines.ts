export interface SyncItem { key: string; sig: string; build: () => HTMLElement }

function makeSynced(item: SyncItem): HTMLElement {
  const element = item.build();
  element.dataset.syncKey = item.key;
  element.dataset.syncSig = item.sig;
  return element;
}
export function syncRows(host: HTMLElement, items: readonly SyncItem[]): void {
  // 메뉴를 닫으면 초점이 더보기로 돌아오므로, 초점을 기억하기 전에 닫는다. 바뀌거나 사라질 행에서 연 메뉴만 닫는다.
  const menuTarget = contextMenuTarget();
  if (menuTarget && host.contains(menuTarget)) {
    let owner: Element = menuTarget;
    while (owner.parentElement && owner.parentElement !== host) owner = owner.parentElement;
    const key = (owner as HTMLElement).dataset.syncKey;
    if (!items.some(item => item.key === key && item.sig === (owner as HTMLElement).dataset.syncSig)) closeContextMenuIn(owner);
  }
  let focusKey: string | undefined;
  let focusAct: string | undefined;
  let focusIndex = 0;
  let focusEl: HTMLElement | null = null;
  const active = document.activeElement;
  if (active instanceof HTMLElement && active !== host && host.contains(active)) {
    let child: HTMLElement = active;
    while (child.parentElement && child.parentElement !== host) child = child.parentElement;
    focusEl = active;
    focusKey = child.dataset.syncKey;
    focusAct = active.closest<HTMLElement>('[data-act]')?.dataset.act;
    focusIndex = Array.prototype.indexOf.call(host.children, child);
  }
  const existing = new Map<string, HTMLElement>();
  const wanted = new Set(items.map(item => item.key));
  for (const child of Array.from(host.children) as HTMLElement[]) {
    const key = child.dataset.syncKey;
    if (key !== undefined && wanted.has(key)) existing.set(key, child);
    else child.remove();
  }
  let cursor: Element | null = host.firstElementChild;
  for (const item of items) {
    let element = existing.get(item.key);
    if (element && element.dataset.syncSig !== item.sig) {
      const fresh = makeSynced(item);
      element.replaceWith(fresh);
      if (cursor === element) cursor = fresh;
      element = fresh;
    } else if (!element) {
      element = makeSynced(item);
    }
    if (element === cursor) cursor = element.nextElementSibling;
    else if (cursor && cursor.nextElementSibling === element) {
      host.append(cursor);
      cursor = element.nextElementSibling;
    } else host.insertBefore(element, cursor);
  }
  if (focusKey === undefined || (document.activeElement === focusEl && focusEl?.isConnected)) return;
  const rows = Array.from(host.children) as HTMLElement[];
  let target: HTMLElement | null = null;
  const row = rows.find(child => child.dataset.syncKey === focusKey);
  if (row) {
    if (focusAct) target = row.querySelector<HTMLElement>(`[data-act="${CSS.escape(focusAct)}"]:not(:disabled)`);
    if (!target) target = row.querySelector<HTMLElement>('[data-act="open"]');
  } else if (rows.length) {
    const start = Math.min(focusIndex, rows.length - 1);
    for (let i = start; i >= 0 && !target; i -= 1) target = rows[i]!.querySelector<HTMLElement>('[data-act="open"]');
    for (let i = start + 1; i < rows.length && !target; i += 1) target = rows[i]!.querySelector<HTMLElement>('[data-act="open"]');
  }
  (target ?? host).focus({ preventScroll: true });
}
