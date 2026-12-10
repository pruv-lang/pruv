// Node judge for src/renderer/sub-session-strip.ts: run.py cuts the judged ranges from the pinned file (asserted there
// by line number and sha256) into one excerpt; this loads it with stub host dependencies and answers each case.
// Judged: subRunning, mergeableWorktree, hasBrowserWait's index (attentionIndex), and the internal childIndex,
// worktreeIndex, worktreeRecord and chipState.
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [excerpt, casesPath] = process.argv.slice(2);
const app = {};
const api = runInNewContext(stripTypeScriptTypes(readFileSync(excerpt, 'utf8'))
  .replaceAll('export function ', 'function ') +
  '\n({ childIndex, attentionIndex, worktreeIndex, worktreeRecord, subRunning, mergeableWorktree, chipState })', {
  childIndexes: new WeakMap(), attentionIndexes: new WeakMap(), worktreeIndexes: new WeakMap(),
  app, sidebarText: key => key, attentionText: key => key,
});
const statuses = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown', 'idle'];
const kinds = ['plan', 'question', 'approval', 'browser-wait'];
const stages = ['creating', 'preparing', 'setup-failed', 'ready', 'merging', 'recovery-needed', 'removed', 'broken'];
const dots = ['', 'sdot-warn', 'sdot-live', 'sdot-info', 'sdot-danger', 'sdot-success'];
const keys = [
  'sidebar.row.askWait', 'sidebar.row.approvalWait', 'sidebar.row.browserWait', 'attention.kind.plan',
  'sidebar.row.compactSummary', 'sidebar.row.compactContext', 'sidebar.row.replying',
  'sidebar.row.stopping', 'sidebar.row.delegPlain', 'sidebar.sub.chipQueued', 'attention.kind.held',
  'sidebar.row.failed', 'sidebar.row.unknown', 'sidebar.row.stopped', 'sidebar.sub.chipIdle',
  'sidebar.sub.chipMerged', 'sidebar.sub.chipDone',
];

function judge([op, ...a]) {
  switch (op) {
    case 'C': {
      const [parents, temporary, parent] = a;
      const rows = parents.map((id, i) => ({ parentId: id ?? undefined, temporary: temporary[i] || undefined, i }));
      return JSON.stringify((api.childIndex(rows).get(parent) ?? []).map(row => row.i));
    }
    case 'A': {
      const [ids, codes, session] = a;
      const items = ids.map((id, i) => ({ sessionId: id ?? undefined, kind: kinds[codes[i]] ?? 'ignored' }));
      // hasBrowserWait and chipState look the session up; an empty id is never indexed.
      const found = api.attentionIndex(items).get(session);
      return found ? kinds.reduce((mask, kind, i) => mask | (found.has(kind) ? 1 << i : 0), 0) : '-';
    }
    case 'W': {
      app.snapshot = { worktrees: a[0].map((id, i) => ({ id, i })) };
      const found = api.worktreeRecord({ worktreeId: a[1] ?? undefined });
      return found ? found.i : -1;
    }
    case 'R': return Number(api.subRunning({ status: statuses[a[0]], compacting: a[1] || undefined }));
    case 'M': {
      const [kind, outOfRoot, stage] = a;
      app.snapshot = { worktrees: kind === null ? []
        : [{ id: 'w', kind: ['worktree', 'copy'][kind], outOfRoot: Boolean(outOfRoot), stage: stages[stage] }] };
      return Number(Boolean(api.mergeableWorktree({ worktreeId: 'w' })));
    }
    case 'S': {
      const [status, asking, openQuestion, compacting, summarizing, hasAttention, hasWorktrees,
        mask, delegating, queued, held, mergedLen] = a;
      const id = 's';
      app.snapshot = {
        attention: hasAttention ? kinds.flatMap((kind, i) => mask & (1 << i) ? [{ kind, sessionId: id }] : []) : undefined,
        worktrees: hasWorktrees ? [{ id: 'w', merged: mergedLen ? Array(mergedLen).fill({}) : undefined }] : undefined,
      };
      const { dot, text } = api.chipState({
        id, worktreeId: 'w', status: statuses[status], asking: asking || undefined,
        openQuestion: openQuestion || undefined, compacting: compacting || undefined,
        summarizing: summarizing || undefined, delegating: delegating ?? undefined,
        queued: queued ?? undefined, held: held ?? undefined,
      });
      const d = dots.indexOf(dot), k = keys.indexOf(text);
      if (d < 0 || k < 0) throw Error(`Unknown chip output ${dot} ${text}`);
      return d * 100 + k;
    }
    default: throw Error(`Unknown operation ${op}`);
  }
}

for (const entry of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(judge(entry));
