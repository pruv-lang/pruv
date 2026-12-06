function parseDetail(text: string | null): Record<string, unknown> {
  if (text === null) return {};
  try {
    const value = JSON.parse(text) as unknown;
    return typeof value === 'object' && value !== null && !Array.isArray(value) ? value as Record<string, unknown> : {};
  } catch { return {}; }
}

function parseUndo(text: string | null): unknown {
  if (text === null) return undefined;
  try { return JSON.parse(text) as unknown; } catch { return undefined; }
}

function toRun(row: RunSqlRow): MigrateRunRow {
  const run: MigrateRunRow = {
    id: row.id, kind: row.kind, startedAt: row.started_at, state: row.state, folders: Number(row.folders),
    counts: { imported: Number(row.imported), already: Number(row.already), needsAction: Number(row.needs_action), failed: Number(row.failed), planned: Number(row.planned), undone: Number(row.undone), undoable: Number(row.undoable) },
  };
  if (row.ended_at !== null) run.endedAt = row.ended_at;
  return run;
}

function toItem(row: ItemSqlRow): MigrateItemRow {
  const item: MigrateItemRow = {
    seq: Number(row.seq), kind: row.kind, sourceRef: row.source_ref, state: row.state, detail: parseDetail(row.detail_json),
  };
  if (row.target_ref !== null) item.targetRef = row.target_ref;
  if (row.outcome !== null) item.outcome = row.outcome;
  if (row.code !== null) item.code = row.code;
  const undo = parseUndo(row.undo_json);
  if (undo !== undefined) item.undo = undo;
  return item;
}
export interface MemoryOriginRow { tool?: string; app?: string; display?: string; at: string }
export function readMemoryOrigins(db: DatabaseSync, ids: ReadonlySet<string>): Map<string, MemoryOriginRow> {
  const found = new Map<string, MemoryOriginRow>();
  const all = [...ids];
  for (let from = 0; from < all.length; from += 500) {
    const chunk = all.slice(from, from + 500);
    const rows = db.prepare(
      "SELECT i.target_ref AS target_ref, i.detail_json AS detail_json, r.started_at AS started_at FROM migrate_items i JOIN migrate_runs r ON r.id = i.run_id"
      + ` WHERE i.kind='memory' AND i.target_ref IN (${chunk.map(() => '?').join(',')}) AND (i.undo_json IS NULL OR json_valid(i.undo_json)=0 OR json_extract(i.undo_json,'$.undoneAt') IS NULL)`
      + ' ORDER BY r.started_at, i.seq',
    ).all(...chunk) as unknown as Array<{ target_ref: string; detail_json: string | null; started_at: string }>;
    for (const row of rows) {
      const origin = parseDetail(row.detail_json).origin;
      const source = typeof origin === 'object' && origin !== null && !Array.isArray(origin) ? origin as Record<string, unknown> : {};
      const text = (value: unknown): string | undefined => (typeof value === 'string' && value ? value : undefined);
      const tool = text(source.tool);
      const app = text(source.app);
      const display = text(source.display);
      found.set(row.target_ref, { ...(tool ? { tool } : {}), ...(app ? { app } : {}), ...(display ? { display } : {}), at: row.started_at });
    }
  }
  return found;
