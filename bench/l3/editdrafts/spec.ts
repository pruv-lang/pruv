export interface Draft { text: string; version: string; name: string }
interface LiveEditor { abs: string; name: string; dirty(): boolean; find(action: 'open' | 'next' | 'previous'): void; element(): HTMLElement | null }

export const drafts = new Map<string, Draft>();
/** 지금 패널에 떠 있는 편집기들. 변경 탭은 파일마다 하나씩 여럿이 뜬다(docs/notes/file-panel-2026-09-27.md 5.4절 14번). */
const lives = new Set<LiveEditor>();
export function liveEditorOn(abs: string): boolean {
  for (const live of lives) if (pathWithin(live.abs, abs, false)) return true;
  return false;
}

export function unsavedEditFiles(): string[] {
  const names = [...drafts.values()].map(draft => draft.name);
  for (const live of lives) if (live.dirty() && !drafts.has(live.abs)) names.push(live.name);
  return names;
}

export function unsavedEditPaths(): string[] {
  const paths = [...drafts.keys()];
  for (const live of lives) if (live.dirty() && !drafts.has(live.abs)) paths.push(live.abs);
  return paths;
}

export function pathWithin(candidate: string, target: string, dir: boolean): boolean {
  const fold = (path: string) => {
    const slashed = path.replace(/\\/g, '/').replace(/\/+$/, '');
    return window.lair.hostPlatform === 'linux' ? slashed : slashed.replace(/[A-Z]/g, c => c.toLowerCase());
  };
  const one = fold(candidate);
  const two = fold(target);
  return one === two || (dir && one.startsWith(`${two}/`));
}

/** 이름을 바꾼 뒤: fromAbs(dir 이면 아래 전부)의 초안 열쇠를 새 경로 열쇠로 옮긴다. 초안 글은 디스크 내용으로 덮이지 않고 그대로 따라간다. */
export function moveDrafts(fromAbs: string, toAbs: string, dir: boolean): void {
  const base = fromAbs.replace(/[\\/]+$/, '');
  const target = toAbs.replace(/[\\/]+$/, '');
  for (const [key, draft] of [...drafts]) {
    if (!pathWithin(key, base, dir)) continue;
    const next = target + key.slice(base.length);
    drafts.delete(key);
    drafts.set(next, { ...draft, name: next.slice(Math.max(next.lastIndexOf('/'), next.lastIndexOf('\\')) + 1) });
  }
}
