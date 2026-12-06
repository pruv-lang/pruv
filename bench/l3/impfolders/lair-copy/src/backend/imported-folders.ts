import { randomUUID } from 'node:crypto';
import type { FolderPlace, ImportedFolderOutcome, ImportedFoldersInspection, ImportedFoldersMapResult, Project, Relocation, Session, SessionFolder } from '../shared/contracts';
import { samePath } from './path-compare';

/** 옛 Lair 가져온 대화 폴더 구역이 서비스에서 받는 것만(서비스 객체 전체를 받지 않는다). 바뀌는 값은 읽기 함수로 받는다. */
export interface ImportedFoldersDeps {
  sessions: Pick<Map<string, Session>, 'values' | 'set'>;
  folders: Pick<Map<string, SessionFolder>, 'get' | 'has'>;
  workspacePath: () => string | null;
  placeFolder: (place: FolderPlace, name: string) => { path: string; created: boolean; project?: Project };
  commitFolder: (folder: SessionFolder, placed: { path: string; created: boolean; project?: Project }) => void;
  active: { has: (id: string) => boolean };
  preparing: { has: (id: string) => boolean };
  delegationRuns: { values: () => Iterable<{ sessionId: string }> };
  saveHead: (next: Session) => void;
  changed: () => void;
}

/** 옛 Lair에서 가져온 대화를 사이드바 폴더별로 모은다(docs/notes/perf-2026-10-01.md 4절). 대화 내용은 보지 않는다. */
export function importedByFolder(deps: ImportedFoldersDeps): Map<string, Session[]> {
  const byFolder = new Map<string, Session[]>();
  for (const session of deps.sessions.values()) {
    if (session.importedFrom?.source !== 'lair' || !session.folderId || !deps.folders.has(session.folderId)) continue;
    byFolder.set(session.folderId, [...(byFolder.get(session.folderId) ?? []), session]);
  }
  return byFolder;
}

/** "inspect-imported-folders": 옛 Lair 가져온 대화가 든 사이드바 폴더, 그 대화 수, 작업 루트 그대로인 수, 이은 실제 폴더. 이름이 같은 폴더를 짐작해 추천하지 않는다(docs/notes/folder-paths-2026-10-01.md 8번). */
export function inspectImportedFolders(deps: ImportedFoldersDeps): ImportedFoldersInspection {
  const root = deps.workspacePath();
  const rows = [...importedByFolder(deps)].map(([folderId, sessions]) => ({ folderId, name: deps.folders.get(folderId)!.name, conversations: sessions.length,
    atRoot: root ? sessions.filter(session => samePath(session.projectPath, root)).length : 0, path: deps.folders.get(folderId)!.path ?? null }));
  return { folders: rows };
}

/**
 * "map-imported-folders": 폴더마다 경로를 기존 프로젝트 등록 규칙(projectFolder)으로 검사하고, 작업 폴더 밖이며 등록한 프로젝트 안이 아니면 등록한 뒤
 * 그 사이드바 폴더의 실제 폴더를 그 경로로 잇고(프로젝트 등록과 함께 확정), 그 폴더의 옛 Lair 가져온 대화 중 실행·첨부 확인 중이 아닌 대화의 프로젝트 폴더를 바꾼다.
 * 빈 폴더를 새로 만들어 옮기는 길은 없다(field-check-2026-10-01.md 4번). 지금 폴더가 정상이어도 바꾸고(relocatable 조건 없음),
 * 가져온 뒤 새 요청이 있었던 대화에는 작업 폴더 옮기기 기록을 남겨 다음 요청이 엔진에 알린다. 대화가 건너뛰어져도 폴더 잇기는 linked로 따로 알린다.
 */
export function mapImportedFolders(deps: ImportedFoldersDeps, items: Array<{ folderId: string; path: string }>, trust: boolean): ImportedFoldersMapResult {
  const byFolder = importedByFolder(deps);
  const results: ImportedFolderOutcome[] = [];
  const done = new Set<string>();
  for (const item of items) {
    const folder = deps.folders.get(item.folderId);
    const name = folder?.name ?? '';
    const outcome: ImportedFolderOutcome = { folderId: item.folderId, name, changed: 0, skipped: [] };
    results.push(outcome);
    if (done.has(item.folderId)) { outcome.failed = '같은 폴더가 두 번 들어 있어.'; continue; }
    done.add(item.folderId);
    const sessions = byFolder.get(item.folderId);
    if (!folder || !sessions) { outcome.failed = '옛 Lair에서 가져온 대화가 든 폴더를 찾을 수 없어.'; continue; }
    let target: string;
    try {
      const placed = deps.placeFolder({ path: item.path, trust }, folder.name);
      target = placed.path;
      if (folder.path !== target || placed.project) {
        deps.commitFolder({ ...folder, path: target }, placed);
        if (folder.path !== target) outcome.linked = true;
      }
    } catch (error) { outcome.failed = error instanceof Error ? error.message : String(error); continue; }
    const skip = (reason: string) => {
      const row = outcome.skipped.find(entry => entry.reason === reason);
      if (row) row.count++; else outcome.skipped.push({ reason, count: 1 });
    };
    for (const session of sessions) {
      if (deps.active.has(session.id) || deps.preparing.has(session.id)) { skip('실행이나 첨부 확인 중'); continue; }
      if ([...deps.delegationRuns.values()].some(run => run.sessionId === session.id)) { skip('위임 실행 중'); continue; }
      if (session.projectPath === target) { skip('이미 그 경로'); continue; }
      const importedAt = Date.parse(session.importedFrom!.importedAt);
      const used = session.turns.some(turn => Date.parse(turn.createdAt) > importedAt);
      const next = { ...session };
      next.projectPath = target;
      // 실제 폴더로 이었으니 폴더 없음 칸을 지운다. 남기면 다음 요청 때 중립 폴더로 되돌아간다(B-1029 12번).
      delete next.noFolder;
      if (used) {
        const last = session.turns.at(-1);
        const record: Relocation = { id: randomUUID(), from: session.projectPath, to: target, at: new Date().toISOString(), ...(last ? { afterTurnId: last.id } : {}) };
        next.relocations = [...(next.relocations ?? []), record].slice(-20);
      }
      try { deps.saveHead(next); } catch { skip('저장하지 못함'); continue; }
      deps.sessions.set(next.id, next);
      outcome.changed++;
    }
  }
  deps.changed();
  return { results };
}
