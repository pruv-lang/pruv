// @source src/backend/migrate/work-undo.ts 34-40
/** 가져온 직후 있어도 되는 대화 칸. 앞으로 Session 칸이 늘어도 모르는 칸은 건너뜀이 되게 허용 목록으로 둔다. */
const THREAD_ALLOWED: ReadonlySet<string> = new Set([
  'id', 'title', 'projectPath', 'engine', 'model', 'account', 'effort', 'speed', 'mode', 'web', 'createdAt', 'updatedAt', 'seenAt', 'turns',
  'instructionLanguage', 'folderId', 'projectId', 'externalThread', 'engineThreads',
]);
/** 프로젝트에 있어도 되는 칸 */
const PROJECT_ALLOWED: ReadonlySet<string> = new Set(['id', 'name', 'path', 'createdAt', 'defaultFolderId', 'rolePolicyRevision']);
// @source src/backend/migrate/work-undo.ts 103-134
function undoRecord(item: MigrateItemRow): Record<string, unknown> {
  return typeof item.undo === 'object' && item.undo !== null && !Array.isArray(item.undo) ? item.undo as Record<string, unknown> : {};
}
/** 이 실행이 만들었고 아직 되돌리지 않은 항목 */
const isOpen = (item: MigrateItemRow): boolean => undoRecord(item).created === true && undoRecord(item).undoneAt === undefined;
/** 되돌리기 실행 대상: 대상이 없어졌다고 적힌 항목은 뺀다 */
const isTarget = (item: MigrateItemRow): boolean => isOpen(item) && undoRecord(item).skipped !== 'gone';

/** 기억을 뒤 seq 부터(프로젝트보다 먼저), 그다음 MCP 를 뒤 seq 부터, 그다음 대화를 뒤 seq 부터, 그다음 프로젝트를 뒤 seq 부터 */
function orderOf(items: MigrateItemRow[]): MigrateItemRow[] {
  const down = (a: MigrateItemRow, b: MigrateItemRow): number => b.seq - a.seq;
  return [
    ...items.filter(item => item.kind === 'memory').sort(down),
    ...items.filter(item => item.kind === 'mcp').sort(down),
    ...items.filter(item => item.kind === 'thread').sort(down),
    ...items.filter(item => item.kind === 'project').sort(down),
  ];
}

function emptyValue(value: unknown): boolean {
  if (value === undefined || value === null || value === false || value === '') return true;
  if (Array.isArray(value)) return value.length === 0;
  if (typeof value === 'object') return Object.keys(value as object).length === 0;
  return false;
}

/** 허용 밖 칸에 빈 값이 아닌 것이 있는가 */
function foreignField(value: object, allowed: ReadonlySet<string>): string | undefined {
  for (const [key, entry] of Object.entries(value)) if (!allowed.has(key) && !emptyValue(entry)) return key;
  return undefined;
}

// @source src/backend/migrate/work-undo.ts 136-143
export function threadBaseline(session: Session): Record<string, unknown> {
  const source = session as unknown as Record<string, unknown>;
  const out: Record<string, unknown> = {};
  for (const key of ['model', 'account', 'effort', 'speed', 'mode', 'web', 'folderId', 'projectId']) {
    if (source[key] !== undefined) out[key] = source[key];
  }
  return out;
}
// @source src/backend/migrate/work-undo.ts 162-265
/** 대화 판정. 통과면 undefined, 못 지우면 까닭 코드. 예외는 unknown */
export function judgeThread(item: MigrateItemRow, ctx: UndoCtx): MigrateUndoCode | undefined {
  try {
    const { deps } = ctx;
    const session = item.targetRef ? deps.session(item.targetRef) : undefined;
    if (!session) return 'gone';
    if (deps.deleteBlocked(session)) return 'running';
    // 턴 뼈대에는 imported 표지와 status 가 그대로 남아 있어(세 무거운 칸만 따로 저장) 본문을 읽지 않는다.
    if (session.turns.some(turn => !turn.imported || turn.status !== 'completed')) return 'thread-requests';
    if (deps.store.readDraft(session.id).text.trim()) return 'thread-draft';
    let attachments = false;
    let changed = false;
    for (const [key, value] of Object.entries(session)) {
      if (THREAD_ALLOWED.has(key) || emptyValue(value)) continue;
      if (key === 'pendingAttachments' || key === 'excludedScenes') attachments = true; else changed = true;
    }
    if (attachments) return 'thread-attachments';
    if (changed) return 'thread-changed';
    // 기준값이 없으면 사람이 바꿨는지 알 수 없어 지우지 않는다
    const baseline = undoRecord(item).baseline;
    if (typeof baseline !== 'object' || baseline === null || Array.isArray(baseline)) return 'thread-changed';
    if (JSON.stringify(baseline) !== JSON.stringify(threadBaseline(session))) return 'thread-changed';
    const split = item.sourceRef.indexOf('\n');
    const thread = split < 0 ? '' : item.sourceRef.slice(split + 1);
    const folder = typeof item.detail.folder === 'string' ? item.detail.folder : '';
    if (!thread || !folder) return 'unknown';
    const origin = session.externalThread;
    // importedAt 이 실행 시작보다 앞이면 이 실행이 만든 대화가 아니다
    if (!origin || origin.thread !== thread || origin.importedAt < ctx.startedAt) return 'thread-changed';
    if (!samePath(session.projectPath, folder)) return 'thread-changed';
    const slots = Object.values(session.engineThreads ?? {});
    const slot = slots[0];
    if (slots.length !== 1 || !slot || slot.threadId !== thread || slot.lastTurnId !== session.turns.at(-1)?.id) return 'thread-changed';
    const id = session.id;
    if (ctx.shared.has(id) || ctx.sessionRefs.has(id) || ctx.scheduleRefs.has(id)) return 'thread-linked';
    if (deps.store.listMessageCommentThreads(id).length || deps.store.commonMemory.listSession(id).length || deps.store.readIssueLink(id)) return 'thread-linked';
    return undefined;
  } catch { return 'unknown'; }
}

/** MCP 서버 판정. 통과면 undefined, 못 지우면 까닭 코드. 예외는 unknown. 마지막 연결 시험(lastCheck)은 판정에 넣지 않는다 */
export function judgeMcp(item: MigrateItemRow, ctx: UndoCtx): MigrateUndoCode | undefined {
  try {
    const { deps } = ctx;
    const server = item.targetRef ? deps.mcp.mcpServerList().find(entry => entry.id === item.targetRef) : undefined;
    if (!server) return 'gone';
    if (Object.values(server.engines).some(on => on) || server.engineApplied === true) return 'mcp-applied';
    if (deps.store.mcpCallExists(server.id)) return 'mcp-called';
    const record = undoRecord(item);
    const baseline = record.baseline;
    if (typeof baseline !== 'object' || baseline === null || Array.isArray(baseline)) return 'mcp-changed';
    if (JSON.stringify(baseline) !== JSON.stringify(mcpBaseline(server))) return 'mcp-changed';
    if (Object.keys(server.tools).length > 0) return 'mcp-changed';
    const own = new Set(Array.isArray(record.secretKeys) ? record.secretKeys.filter((key): key is string => typeof key === 'string') : []);
    // 가져온 뒤 사람이 채운 비밀 칸이나 로그인은 지우면 잃는다
    if (mcpSecretKeysOf(server).some(key => !own.has(key) && deps.mcp.mcpHasSecret(key))) return 'mcp-changed';
    // 가져올 때 넣지 않은 OAuth 비밀(client-secret·client)을 사람이 나중에 채웠으면 지우면 잃는다
    for (const part of ['client-secret', 'client'] as const) {
      const key = mcpOAuthSecretKey(server.id, part);
      if (!own.has(key) && deps.mcp.mcpHasSecret(key)) return 'mcp-changed';
    }
    if (deps.mcp.mcpHasSecret(mcpOAuthSecretKey(server.id, 'token'))) return 'mcp-changed';
    return undefined;
  } catch { return 'unknown'; }
}

/** 기억 판정. 통과면 undefined, 못 지우면 까닭 코드. 기억이 없으면 gone, 판이 저장 때와 다르면(고치기·옮기기도 판을 올린다) memory-changed. 동기라 판정과 지우기 사이에 틈이 없다 */
export function judgeMemory(item: MigrateItemRow, ctx: UndoCtx): MigrateUndoCode | undefined {
  try {
    const memory = item.targetRef ? ctx.deps.store.commonMemory.get(item.targetRef) : undefined;
    if (!memory) return 'gone';
    const rev = undoRecord(item).rev;
    return typeof rev === 'number' && memory.rev === rev ? undefined : 'memory-changed';
  } catch { return 'unknown'; }
}

/** 프로젝트 판정. willGo 는 이번에 같이 없어질 대화 번호 */
export function judgeProject(item: MigrateItemRow, ctx: UndoCtx, willGo: ReadonlySet<string>): MigrateUndoCode | undefined {
  try {
    const { deps } = ctx;
    const project = item.targetRef ? deps.project(item.targetRef) : undefined;
    if (!project) return 'gone';
    if (project.createdAt < ctx.startedAt) return 'project-existed';
    const scope = relocateScope(deps.relocate, project, project.path);
    if (scope.sessionIds.some(id => !willGo.has(id))) return 'project-chats';
    if (deps.store.readProjectSources(project.id).length) return 'project-sources';
    if (project.folders?.length) return 'project-folders';
    const rules = projectRulesState(project);
    if (rules === 'rules') return 'project-rules';
    const registered = undoRecord(item).path;
    if (foreignField(project, PROJECT_ALLOWED) !== undefined || project.name !== deps.projectName(project.path)
      || (typeof registered === 'string' && registered !== project.path)) return 'project-changed';
    const counts = scope.counts;
    if (counts.worktrees > 0 || counts.schedules > 0 || counts.browserKeys > 0 || counts.checkpoints > 0 || counts.githubPrs > 0
      || counts.ruleTargets > 0 || counts.delegations > 0) return 'project-linked';
    const settings = deps.settings();
    if (ctx.memoryProjects.has(project.id) || deps.store.hasDocumentComments(project.id)
      || (settings.mcpServers ?? []).some(server => server.scope.kind === 'project' && server.scope.projectId === project.id)
      || (settings.lairCustomSkills ?? []).some(skill => skill.projectId === project.id)
      || deps.participantHomePeople(project.id).length > 0 || deps.coeditBusyWithin(project.path)) return 'project-linked';
    if (rules === 'unknown') return 'unknown';
    return undefined;
  } catch { return 'unknown'; }
}
