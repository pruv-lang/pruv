// LMAP-EF output judge (re-pinned by LMAP-AAR). Usage: node judge.mjs <lair copy dir> <cases.json> -> one
// `<ts>\t<spec>` line per case. run.py's lair copy holds branch.ts: the exact Lair lines at run.py's LAIR_COMMIT (its
// docstring names every file and judged name), each asserted once, after a preamble of stubs for the plumbing
// (randomUUID counter, wire / WireError, git lookups). spec.ts is branch.ts with KD-1 / KD-2 edited in.
//
//   P case: one small fn called directly (start / end / fill / web / cweb)
//   C case: copiedTurnOf on one turn with an ids map and a filled attachmentIds map
//   K case: copiedCompactions over a list with an ids map (covered = its values)
//   B case: createBranchRequest with fake deps -> R:<refusal> | CHECK | OK <fields> (README.md "Cases")
// Control characters in an output line print as <hex> (harness.rs `esc`).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('branch.ts'), await load('spec.ts')];

const STATUS = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const ENGINES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor', 'zzz', ''];
const KINDS = ['rewind', 'edit', 'regenerate', 'compare'];
const MODES = [undefined, 'execute', 'plan', 'research'];
const eng = e => e === -1 ? undefined : ENGINES[e];
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const caps = c => c === -1 ? {} : { web: { sites: c === 0 ? 'none' : 'list' } };
const webOf = w => w.present ? { sites: Array.from({ length: w.sites }, (_, i) => `s${i}.example`), ...(w.off ? { off: true } : {}) } : undefined;

function small(m, c) {
  if (c.f === 'start') return String({ undefined: 0, copied: 1, running: 2 }[m.branchStartRefusal(Boolean(c.whole), STATUS[c.status], Boolean(c.copied))]);
  if (c.f === 'end') return String(m.branchCopyEnd(Boolean(c.whole), c.at));
  if (c.f === 'fill') {
    const input = [undefined, {}, { text: 'IN' }, { attachments: true }, { attachments: false }, { text: 'IN', attachments: false }][c.input];
    const r = m.branchFill(Boolean(c.whole), Boolean(c.sending), KINDS[c.kind], input, c.prompt ? 'AT' : undefined);
    return `${r.text ?? '-'},${r.attachments ? 1 : 0}`;
  }
  if (c.f === 'web') return String({ undefined: 0, acp: 1, engine: 2 }[m.webRefusalKind(eng(c.engine) ?? 'codex', caps(c.cap), webOf(c.web))]);
  if (c.f === 'cweb') {
    const web = webOf(c.web);
    const request = { ...(web ? { web } : {}), ...(eng(c.engine) !== undefined ? { engine: eng(c.engine) } : {}) };
    try { return m.createWebOf(request, () => caps(c.cap)) === undefined ? '-' : 'K'; } catch (e) {
      if (e instanceof globalThis.__lmapef.WireError) return e.i18n.key.endsWith('.acp') ? 'R:acp' : 'R:engine';
      throw e;
    }
  }
  throw new Error('small ' + c.f);
}

function copied(m, c) {
  const ids = new Map(c.ids);
  const attachmentIds = new Map(c.attachmentIds);
  const t = { id: c.turn.id, status: STATUS[c.turn.status], prompt: 'p', attemptId: 'a', ...(c.turn.resolved ? { unknownResolvedAt: 'OLD' } : {}) };
  const ev = c.turn.evidence;
  if (ev) t.evidence = { sources: ev.sources.map(a => (a === null ? {} : { attachmentId: a })), cited: ev.cited.map(x => (x === null ? { n: 1 } : { turnId: x, n: 1 })),
    ...(ev.web ? { web: { cited: ev.web.map((x, i) => (x === null ? { url: `u${i}` } : { url: `u${i}`, ref: { turnId: x, n: i } })) } } : {}) };
  for (const k of ['planOf', 'reviseOf']) if (c.turn[k] !== undefined) t[k] = c.turn[k];
  if (c.turn.exec !== undefined) t.plan = { executionTurnId: c.turn.exec };
  const r = m.copiedTurnOf(t, 'S', ids, undefined, 'NOW', attachmentIds);
  const out = [`s=${r.status}${r.unknownResolvedAt ? ',' + r.unknownResolvedAt : ''}`];
  if (r.evidence) {
    out.push('src=' + r.evidence.sources.map(s => s.attachmentId ?? '~').join(','));
    out.push('cited=' + r.evidence.cited.map(s => s.turnId ?? '~').join(','));
    if (r.evidence.web) out.push('web=' + r.evidence.web.cited.map(s => s.ref ? `${s.url}>${s.ref.turnId}` : s.state ? `${s.url}?${s.state}` : s.url).join(','));
  }
  out.push(`plan=${r.planOf ?? '-'} revise=${r.reviseOf ?? '-'} exec=${r.plan ? r.plan.executionTurnId ?? '-' : '-'}`);
  return out.join(' ');
}

function compactions(m, c) {
  const ids = new Map(c.ids);
  const list = c.items.map((x, i) => ({ id: `k${i}`, kind: x.kind ? 'summary' : 'other', ...(x.restart ? { restart: { askId: 'q', next: 'n', why: 'w' } } : {}),
    status: x.done ? 'completed' : 'failed', ...(x.summary !== null ? { summary: x.summary } : {}),
    ...(x.after !== null ? { afterTurnId: x.after } : {}), ...(x.covers !== null ? { coversTurnId: x.covers } : {}), threadId: 'th', usage: {} }));
  const r = m.copiedCompactions(c.none ? undefined : list, ids, new Set(ids.values()));
  return r.length ? r.map(x => `${x.afterTurnId}>${x.coversTurnId ?? '-'}`).join(' ') : '_';
}

async function branch(m, c) {
  const H = globalThis.__lmapef;
  H.uuid = 0;
  const source = { id: 'S', title: c.title, projectPath: '/p', ...(eng(c.srcEngine) !== undefined ? { engine: eng(c.srcEngine) } : {}), model: 'm1',
    ...(c.srcEffort ? { effort: 'low' } : {}), ...(MODES[c.srcMode] ? { mode: MODES[c.srcMode] } : {}), account: 'acc',
    ...(webOf(c.web) ? { web: webOf(c.web) } : {}), ...(c.assistant ? { settingsAssistant: { target: 'x' } } : {}),
    ...(c.worktree ? { worktreeId: 'W' } : {}), turns: [] };
  let name = 0;
  for (let i = 0; i < c.turnAtts.length; i++) {
    const t = { id: `t${i}`, status: 'completed', prompt: `p${i}` };
    if (i === c.at) {
      t.status = STATUS[c.status];
      if (c.copied) t.copiedFrom = { sessionId: 'X', turnId: 'y' };
      if (MODES[c.execMode]) t.execution = { mode: MODES[c.execMode] };
      if (c.prompt !== null) t.prompt = c.prompt; else delete t.prompt;
    }
    if (c.turnAtts[i] >= 0) t.attachments = Array.from({ length: c.turnAtts[i] }, () => ({ id: `f${name}`, name: `a${name++}` }));
    source.turns.push(t);
  }
  const sessions = new Map([['S', source]]);
  const seen = { keep: undefined, draft: undefined, sessionIds: undefined, first: undefined, compare: undefined };
  const refuse = new Set(MODES.filter((_, i) => c.refuse & (1 << i)));
  let copyAt = 0;
  H.top = c.top; H.commit = c.commit;
  const deps = {
    sessions: () => sessions, closing: () => false, workspacePath: () => (c.ws ? '/ws' : null), hasProject: () => false,
    snapshot: id => (id === 'S' ? 'CHECK' : id), textLanguageOf: () => 'ko', assistantMode: () => 'research',
    modeRefusal: (_e, mode) => (refuse.has(mode) ? new H.WireError(H.wire('mode:' + mode), 'mode') : undefined),
    engineCapabilities: () => caps(c.cap),
    keepEffort: (_e, _m, effort) => { seen.keep = effort === null ? 'N' : effort === undefined ? 'U' : effort; return effort ?? null; },
    reproduceInput: () => ({ mode: MODES[c.rmode], text: c.rtext, keep: Array.from({ length: c.keep }, () => ({ id: `f${name}`, name: `a${name++}` })),
      ...(c.delivery ? { delivery: { kind: 'x' } } : {}), missing: Array.from({ length: c.missing }, (_, i) => `m${i}`) }),
    sendFirst: async (_s, _id, spec) => { seen.first = spec.attachments.length; },
    compareStart: async () => (c.found ? { ok: true, before: { id: 'cp' }, oid: 'o', rel: '' } : { ok: false, reason: 'r' }),
    duplicateCopies: async (_w, _s, _id, wanted) => ({ discard: async () => undefined,
      results: wanted.map(f => (c.copies[copyAt++] ? { ...f, id: 'c' + f.id } : 'no')) }),
    readRestoreOp: () => (c.op === 1 ? { sessionId: 'S', stage: 'done' } : undefined),
    saveSession: () => undefined, saveSessionWithWorktree: (_s, record) => { seen.sessionIds = record.sessionIds.join(','); },
    saveDraft: (_id, text) => { seen.draft = hex(text); }, saveBranch: (_s, _session, f) => f(undefined),
    worktreeRecord: () => (c.worktree ? { id: 'W', sessionIds: c.record } : undefined), commitWorktree: () => undefined,
    reportError: () => undefined, changed: () => undefined,
  };
  const request = { kind: 'branch-create', requestId: 'r', sessionId: 'S', atTurnId: `t${c.at}`, branchKind: KINDS[c.kind],
    ...(c.whole ? { whole: true } : {}), ...(c.op ? { startOp: 'op' } : {}), ...(eng(c.reqEngine) !== undefined ? { engine: eng(c.reqEngine) } : {}),
    ...(c.reqModel >= 0 ? { model: ['m1', 'm2', ''][c.reqModel] } : {}), ...(c.reqEffort === 1 ? { effort: 'high' } : c.reqEffort === 2 ? { effort: null } : {}),
    ...([undefined, {}, { text: c.itext }, { attachments: true }, { attachments: false }, { text: c.itext, attachments: false }][c.input] ?? {}) && c.input
      ? { input: { ...[undefined, {}, { text: c.itext }, { attachments: true }, { attachments: false }, { text: c.itext, attachments: false }][c.input],
        ...(c.sending ? { send: { ...(c.allow ? { allowMissing: true } : {}), ...(c.check ? { check: true } : {}) } } : {}) } }
      : c.sending ? { input: { send: { ...(c.allow ? { allowMissing: true } : {}), ...(c.check ? { check: true } : {}) } } } : {} };
  let r;
  try { r = await m.createBranchRequest(deps, request); } catch (e) {
    if (e instanceof H.WireError) {
      const k = e.i18n.key.replace(/^wire(Requests\.service|Work\.request)\./, '');
      return 'R:' + k + (k === 'branchAttachCopyFailed' ? ':' + e.i18n.params.names : '');
    }
    if (e.message.startsWith('LAIR_BRANCH_MISSING:\n')) return 'R:missing:' + e.message.split('\n').length;
    throw e;
  }
  if (r === 'CHECK') return 'CHECK';
  const s = sessions.get(r);
  return `OK t=${hex(s.title)} k=${seen.keep ?? '-'} e=${s.effort ?? '-'} a=${s.account ?? '-'} m=${s.branch.missing ? s.branch.missing.length : '-'}`
    + ` w=${seen.sessionIds ?? '-'} d=${seen.draft ?? '-'} f=${seen.first ?? '-'} n=${s.turns.length}`;
}

const esc = s => s.replace(/[\x00-\x1f]/g, ch => `<${ch.charCodeAt(0).toString(16).padStart(2, '0')}>`);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) {
  const row = [];
  for (const m of mods) {
    row.push(c.p === 'P' ? small(m, c) : c.p === 'C' ? copied(m, c) : c.p === 'K' ? compactions(m, c) : await branch(m, c));
  }
  out.push(row.map(esc).join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
