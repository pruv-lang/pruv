function childIndex(sessions: SessionSummary[]): Map<string, SessionSummary[]> {
  let index = childIndexes.get(sessions);
  if (!index) {
    index = new Map();
    for (const summary of sessions) {
      if (!summary.parentId || summary.temporary) continue;
      const siblings = index.get(summary.parentId);
      if (siblings) siblings.push(summary); else index.set(summary.parentId, [summary]);
    }
    childIndexes.set(sessions, index);
  }
  return index;
}
function attentionIndex(items: AttentionItem[]): Map<string, Set<AnswerKind>> {
  let index = attentionIndexes.get(items);
  if (!index) {
    index = new Map();
    for (const item of items) {
      if (!item.sessionId || (item.kind !== 'plan' && item.kind !== 'question' && item.kind !== 'approval' && item.kind !== 'browser-wait')) continue;
      const kinds = index.get(item.sessionId);
      if (kinds) kinds.add(item.kind); else index.set(item.sessionId, new Set([item.kind]));
    }
    attentionIndexes.set(items, index);
  }
  return index;
}
function worktreeIndex(records: WorktreeView[]): Map<string, WorktreeView> {
  let index = worktreeIndexes.get(records);
  if (!index) {
    index = new Map(records.map(record => [record.id, record]));
    worktreeIndexes.set(records, index);
  }
  return index;
}
export function subRunning(summary: SessionSummary): boolean {
  return summary.status === 'running' || summary.status === 'stopping' || Boolean(summary.compacting);
}
export function mergeableWorktree(summary: SessionSummary): WorktreeView | undefined {
  const record = worktreeRecord(summary);
  return record && record.kind === 'worktree' && !record.outOfRoot && record.stage === 'ready' ? record : undefined;
}
function chipState(summary: SessionSummary): ChipState {
  const kinds = app.snapshot?.attention ? attentionIndex(app.snapshot.attention).get(summary.id) : undefined;
  if (summary.status === 'waiting-approval') return { dot: 'sdot-warn', text: sidebarText(summary.asking ? 'sidebar.row.askWait' : 'sidebar.row.approvalWait') };
  if (summary.openQuestion) return { dot: 'sdot-warn', text: sidebarText('sidebar.row.askWait') };
  // 도는 중이면 아래 도는 표시가 먼저다(돌려주길 기다리는 동안은 요청이 끝나 있어 보통 겹치지 않는다).
  if (kinds?.has('browser-wait') && summary.status !== 'running' && summary.status !== 'stopping' && !summary.compacting) {
    return { dot: 'sdot-warn', text: sidebarText('sidebar.row.browserWait') };
  }
  if (kinds?.has('plan')) return { dot: 'sdot-warn', text: attentionText('attention.kind.plan') };
  if (kinds?.has('question')) return { dot: 'sdot-warn', text: sidebarText('sidebar.row.askWait') };
  if (kinds?.has('approval')) return { dot: 'sdot-warn', text: sidebarText('sidebar.row.approvalWait') };
  if (summary.compacting) return { dot: 'sdot-live', text: sidebarText(summary.summarizing ? 'sidebar.row.compactSummary' : 'sidebar.row.compactContext') };
  if (summary.status === 'running') return { dot: 'sdot-live', text: sidebarText('sidebar.row.replying') };
  if (summary.status === 'stopping') return { dot: 'sdot-live', text: sidebarText('sidebar.row.stopping') };
  if (summary.delegating) return { dot: 'sdot-live', text: sidebarText('sidebar.row.delegPlain', { n: summary.delegating }) };
  if (summary.queued) return { dot: 'sdot-info', text: sidebarText('sidebar.sub.chipQueued') };
  if (summary.held) return { dot: 'sdot-info', text: attentionText('attention.kind.held') };
  if (summary.status === 'failed') return { dot: 'sdot-danger', text: sidebarText('sidebar.row.failed') };
  if (summary.status === 'unknown') return { dot: 'sdot-danger', text: sidebarText('sidebar.row.unknown') };
  if (summary.status === 'interrupted') return { dot: '', text: sidebarText('sidebar.row.stopped') };
  if (summary.status === 'idle') return { dot: '', text: sidebarText('sidebar.sub.chipIdle') };
  if (worktreeRecord(summary)?.merged?.length) return { dot: 'sdot-success', text: sidebarText('sidebar.sub.chipMerged') };
  return { dot: '', text: sidebarText('sidebar.sub.chipDone') };
}
