const VIEW_BODY = new Set(['turns', 'olderTurnIds', 'draft', 'queue', 'rev']);
const delegationJson = new WeakMap<object, string>();
function headerJson(key: string, value: unknown): string {
  if (key !== 'delegations' || !Array.isArray(value)) return JSON.stringify(value);
  let json = delegationJson.get(value);
  if (json === undefined) { json = JSON.stringify(value); delegationJson.set(value, json); }
  return json;
}
  private makeBase(open: RemoteOpen, view: Json): WatchBase {
    const header: Json = {};
    for (const [key, value] of Object.entries(view)) if (!VIEW_BODY.has(key)) header[key] = value;
    delete header.rev;
    const turns = new Map<string, { json: string; turn: Json }>();
    for (const turn of view.turns as Json[]) turns.set(String(turn.id), { json: JSON.stringify(turn), turn });
    return { rowJson: JSON.stringify(open.row), header, draftJson: JSON.stringify(view.draft), queueJson: JSON.stringify(view.queue),
      olderJson: JSON.stringify(view.olderTurnIds), turns, order: (view.turns as Json[]).map(turn => String(turn.id)) };
  }
  private diff(conn: EventConn, slot: WatchSlot, open: RemoteOpen, rev: () => Rev): Json | null {
    const base = slot.base!;
    const sessionId = open.state.session!.id;
    // 새 턴은 기준이 가진 턴 뒤에만 생긴다. 기준의 가장 옛 턴부터 끝까지 비교한다.
    const all = open.state.session!.turns;
    const first = base.order[0];
    const start = first ? all.findIndex(turn => turn.id === first) : -1;
    const context = turnContextOf(open);
    const turns = (start >= 0 ? all.slice(start) : all.slice(-Math.max(10, base.order.length))).map(turn => turnOf(turn, context, conn.structured, { browser: conn.more.browser }));
    const patch: Json = {};
    const rowJson = JSON.stringify(open.row);
    const view = viewOf(open, { epoch: this.epoch, n: 0 }, turns, this.projectNames(), conn.contract);
    const header: Json = {};
    for (const [key, value] of Object.entries(view)) if (!VIEW_BODY.has(key)) header[key] = value;
    delete header.rev;
    const changedHeader: Json = {};
    for (const key of new Set([...Object.keys(base.header), ...Object.keys(header)])) {
      if (headerJson(key, base.header[key]) !== headerJson(key, header[key])) changedHeader[key] = header[key] ?? null;
    }
    const draftJson = JSON.stringify(view.draft);
    const queueJson = JSON.stringify(view.queue);
    const olderJson = JSON.stringify(view.olderTurnIds);
    const turnPatches: Json[] = [];
    const nextTurns = new Map<string, { json: string; turn: Json }>();
    for (const turn of turns) {
      const id = String(turn.id);
      const json = JSON.stringify(turn);
      nextTurns.set(id, { json, turn });
      const before = base.turns.get(id);
      if (!before) { turnPatches.push({ turnId: id, turn }); continue; }
      if (before.json === json) continue;
      turnPatches.push(turnPatch(id, before.turn, turn));
    }
    // 조각은 턴 삭제를 싣지 못한다. 기준의 턴이 사라졌으면(보낸 글 취소) 다시 맞추기를 알려 폰이 대화를 새로 읽게 한다.
    const removedTurn = base.order.some(id => !nextTurns.has(id));
    if (removedTurn) this.sendRaw(conn, { type: 'resync', epoch: this.epoch, seq: this.seq });
    const rowChanged = rowJson !== base.rowJson;
    if (!rowChanged && !removedTurn && !Object.keys(changedHeader).length && draftJson === base.draftJson && queueJson === base.queueJson && olderJson === base.olderJson && !turnPatches.length) return null;
    const current = rev();
    if (rowChanged) patch.row = rowOf(open.row!, current, this.projectNames(), typeof base.header.projectId === 'string');
    if (Object.keys(changedHeader).length) patch.view = changedHeader;
    if (draftJson !== base.draftJson) patch.draft = view.draft;
    if (queueJson !== base.queueJson) patch.queue = view.queue;
    if (olderJson !== base.olderJson) patch.olderTurnIds = view.olderTurnIds;
    if (turnPatches.length) patch.turns = turnPatches;
    slot.base = { rowJson, header, draftJson, queueJson, olderJson, turns: nextTurns, order: turns.map(turn => String(turn.id)) };
    return { sessionId, rev: current, ...patch };
  }
function turnPatch(turnId: string, before: Json, after: Json): Json {
  for (const key of Object.keys(before)) if (!(key in after)) return { turnId, turn: after };
  const patch: Json = { turnId };
  const fields: Json = {};
  for (const [key, value] of Object.entries(after)) {
    if (key === 'reply' || key === 'activity') continue;
    if (JSON.stringify(before[key]) !== JSON.stringify(value)) fields[key] = value;
  }
  const oldActivity = (before.activity as Json[] | undefined) ?? [];
  const newActivity = (after.activity as Json[] | undefined) ?? [];
  if (JSON.stringify(oldActivity) !== JSON.stringify(newActivity)) {
    const known = new Map(oldActivity.map(item => [String(item.id), JSON.stringify(item)]));
    const next = new Set(newActivity.map(item => String(item.id)));
    if ([...known.keys()].some(id => !next.has(id))) return { turnId, turn: after };
    const changed = newActivity.filter(item => known.get(String(item.id)) !== JSON.stringify(item));
    if (changed.length) patch.activity = changed;
  }
  const oldReply = String(before.reply ?? '');
  const newReply = String(after.reply ?? '');
  if (oldReply !== newReply) {
    if (newReply.startsWith(oldReply)) patch.replyAppend = newReply.slice(oldReply.length);
    else patch.reply = newReply;
  }
  if (Object.keys(fields).length) patch.fields = fields;
  return patch;
}
