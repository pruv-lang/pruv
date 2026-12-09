// LMAP-XC judge: Lair src/remote/phone-shapes.ts `viewOf` at dc75b4738, run as Lair. The pinned `src/` tree is read with `git archive` (or from
// --lair-copy DIR), bundled with Lair's own esbuild into a temp folder and imported, so every callee (rowOf, queueOf, budgetViewOf,
// settingsTopicsView, ...) is the real one. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <contract> <View fields> <Rev fields>".
// The packet is the host model of root.pruv's `View` / `Rev`, encoded field by field from the declarations in root.pruv.
// Host scope (both lanes alike): the `names` lookups, `isWireText` for the row texts, the `typeof` reads of a queue WireText, the settings
// catalog lookup (`def`), `Date.now()` (`now`), `JSON.stringify` of usage / startChoice / turns / the delegation views, the running-with-progress
// filter, `String(turn.id)`, the settings topic codes. The spec lane is the toWellFormed text of the Lair object: it differs only where a Lair
// `slice` cuts a surrogate pair (KD-TN1); every other row must agree. Integer-like and `__proto__` object keys are not generated.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync, existsSync, cpSync, mkdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { homedir, tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '2500'}, 'print-cells': {type: 'boolean'}},
});
const HERE = dirname(fileURLToPath(import.meta.url));
const PIN = 'dc75b4738';
const SHA = {
  'src/remote/phone-shapes.ts': '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
};
const REPO = process.env.LAIR_REPO || join(homedir(), 'Projects/lair');

// ---- the Lair oracle ----
const work = mkdtempSync(join(tmpdir(), 'phonehead-lair-'));
let LAIR;
try {
  if (source) cpSync(join(source, 'src'), join(work, 'src'), {recursive: true});
  else {
    const tar = execFileSync('git', ['-C', REPO, 'archive', PIN, 'src'], {maxBuffer: 1 << 28});
    execFileSync('tar', ['-x', '-C', work], {input: tar});
  }
  for (const [f, want] of Object.entries(SHA)) {
    const sha = createHash('sha256').update(readFileSync(join(work, f))).digest('hex');
    if (sha !== want) throw new Error(`${f} sha256 ${sha} is not the pinned ${want}`);
  }
  writeFileSync(join(work, 'entry.ts'), [
    "export { viewOf } from './src/remote/phone-shapes';",
    "export { SETTINGS, isSettingId } from './src/shared/settings-catalog';",
    "export { isWireText } from './src/shared/i18n/wire';"].join('\n'));
  const esbuild = process.env.ESBUILD || join(REPO, 'node_modules/.bin/esbuild');
  execFileSync(esbuild, [join(work, 'entry.ts'), '--bundle', '--platform=node', '--format=esm', `--outfile=${join(work, 'lair.mjs')}`, '--log-level=error']);
  LAIR = await import(pathToFileURL(join(work, 'lair.mjs')).href);
} finally {
  rmSync(work, {recursive: true, force: true});
}

// ---- the packet: encoded from the declarations of root.pruv ----
const decl = readFileSync(join(HERE, 'root.pruv'), 'utf8').replace(/\/\/[^\n]*/g, '');
const STRUCTS = {}, ENUMS = {};
for (const m of decl.matchAll(/^pub struct (\w+) \{([^}]*)\}/gm))
  STRUCTS[m[1]] = m[2].split(',').map(s => s.trim()).filter(Boolean).map(s => s.split(':').map(x => x.trim()));
for (const m of decl.matchAll(/^pub enum (\w+) \{([^}]*)\}/gm))
  ENUMS[m[1]] = Object.fromEntries([...m[2].matchAll(/(\w+)(?:\(\w+: (\w+)\))?/g)].map(v => [v[1], v[2]]));
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
function enc(type, v, out, at) {
  const bad = () => { throw new Error(`bad ${type} at ${at}: ${JSON.stringify(v)}`); };
  let m;
  if ((m = type.match(/^Option<(.*)>$/))) { if (v === undefined || v === null) out.push('-'); else { out.push('+'); enc(m[1], v, out, at); } return; }
  if (v === undefined || v === null) bad();
  if ((m = type.match(/^Vec<(.*)>$/))) { out.push(String(v.length)); v.forEach(x => enc(m[1], x, out, at)); return; }
  if (type === 'String') { if (typeof v !== 'string') bad(); out.push(T(v)); return; }
  if (type === 'bool') { if (typeof v !== 'boolean') bad(); out.push(v ? '1' : '0'); return; }
  if (type === 'usize' || type === 'i64') { if (!Number.isSafeInteger(v)) bad(); out.push(String(v)); return; }
  if (ENUMS[type]) {
    const [name, payload] = Array.isArray(v) ? v : [v];
    if (!(name in ENUMS[type])) bad();
    out.push(name);
    if (ENUMS[type][name]) enc(ENUMS[type][name], payload, out, `${at}.${name}`);
    return;
  }
  if (!STRUCTS[type]) bad();
  for (const [field, t] of STRUCTS[type]) enc(t, v[field], out, `${at}.${field}`);
}

// ---- host mapping: Lair values -> the host model ----
const Cap = s => s.split('-').map(w => w[0].toUpperCase() + w.slice(1)).join('');
const opt = (v, f) => (v === undefined || v === null ? null : f(v));
const str = v => v ?? null;
const rowWire = v => (LAIR.isWireText(v) ? {key: v.key, has_args: v.args !== undefined,
  args: Object.entries(v.args ?? {}).map(([name, x]) => ({name, value: typeof x === 'string' ? ['Str', x] : ['Num', String(x)]}))} : null);
const queueWire = v => {
  if (!v || typeof v !== 'object' || Array.isArray(v) || typeof v.key !== 'string') return null;
  if (v.args !== undefined && (!v.args || typeof v.args !== 'object' || Array.isArray(v.args))) return null;
  return {key: v.key, has_args: v.args !== undefined, args: Object.entries(v.args ?? {}).map(([name, x]) =>
    ({name, value: typeof x === 'string' ? ['Str', x] : typeof x === 'number' ? ['Num', String(x)] : 'Other'}))};
};
function hRow(row, names) {
  const id = row.projectId, origin = row.worktreeOriginProjectId;
  return {
    id: row.id, title: row.title, pinned: row.pinned === true, project_path: row.projectPath, model: row.model, updated_at: row.updatedAt,
    status: Cap(row.status), unread: row.unread === true, queued: row.queued ?? 0, held: row.held ?? 0, compacting: row.compacting === true,
    summarizing: row.summarizing === true, asking: row.asking === true, delegating: row.delegating ?? 0, preview: row.preview,
    folder_id: str(row.folderId), tag_id: str(row.tagId), parent_id: str(row.parentId), open_question: row.openQuestion === true,
    browser_wait: row.browserWait === true, comment_count: row.commentCount ?? 0, sync_foreign: str(row.syncForeign),
    delegating_commands: row.delegatingCommands ?? 0, chat_folder_path: str(row.chatFolderPath),
    marks: (row.scheduleMarks ?? []).map(m => ({id: m.id, name: m.name, kind: Cap(m.kind), next_at: str(m.nextAt), paused: !!m.paused})),
    run_as: opt(row.runAs, r => ({person_id: r.personId, name: r.name})), branch_root: str(row.branch?.rootId),
    origin: origin === undefined ? 'NotWorktree' : origin === null ? 'Unregistered' : ['Project', origin],
    origin_name: origin === undefined || origin === null ? null : str(names?.get(origin)),
    project_id: str(id), project: !names ? 'NoNames' : id !== undefined && names.has(id) ? ['Known', names.get(id)] : 'Missing',
    engine: str(row.engine), account: str(row.account), created_at: str(row.createdAt), working_since: str(row.workingSince),
    preview_kind: opt(row.previewKind, Cap), preview_i18n: rowWire(row.previewI18n), approval: opt(row.approval, Cap), effort: str(row.effort),
    locked_reason: str(row.lockedReason), locked_reason_i18n: rowWire(row.lockedReasonI18n),
    terminal: opt(row.terminal, t => ({state: opt(t.state, Cap), started: t.started ?? null, done_at: str(t.doneAt)})),
  };
}
const hAttachment = a => ({id: a.id, name: a.name, path: a.path, size: a.size, mode: Cap(a.mode), created_at: a.createdAt,
  scene: opt(a.scene, s => ({clip_id: s.clipId, ms: s.ms, kind: Cap(s.kind), duration_ms: s.durationMs})), duration_ms: a.durationMs ?? null});
const hQueued = q => ({id: q.id, text: q.text, created_at: q.createdAt, state: Cap(q.state), held_reason: str(q.heldReason),
  held_reason_i18n: queueWire(q.heldReasonI18n), has_delivery: !!q.delivery, delivery: q.delivery ?? [], continuation: str(q.continuation),
  attachments: (q.attachments ?? []).map(hAttachment),
  waiting_for: opt(q.waitingFor || undefined, w => ({session_id: w.sessionId, title: w.title, title_i18n: queueWire(w.titleI18n), prep: !!w.prep,
    stuck: str(w.stuck), stuck_i18n: queueWire(w.stuckI18n), admin: str(w.admin), engine_update: !!w.engineUpdate, children: !!w.children}))});
const RUN = ['running', 'completed', 'failed', 'interrupted', 'unknown', 'timeout', 'stopped'];
const hCompaction = c => ({id: c.id, engine: c.engine, model: c.model, status: RUN.includes(c.status) ? Cap(c.status) : ['Other', c.status],
  created_at: c.createdAt, trigger: c.trigger ? 'Auto' : null, kind: c.kind ? 'Summary' : null, source: opt(c.source, Cap),
  completed_at: str(c.completedAt), pre_tokens: c.preTokens ?? null, post_tokens: c.postTokens ?? null, has_summary: c.hasSummary ?? null,
  summary_chars: c.summaryChars ?? null, error: str(c.error), error_i18n: queueWire(c.errorI18n), after_turn_id: str(c.afterTurnId),
  duration_ms: c.durationMs ?? null,
  restart: opt(c.restart, r => ({documents: r.documents.map(d => ({name: d.name, path: d.path, source: Cap(d.source), mode: opt(d.mode, Cap)})),
    auto: r.auto ?? null, reason: str(r.reason), new_work: !!r.newWork}))});
const hRelocation = r => ({id: r.id, from: r.from, to: r.to, at: r.at, after_turn_id: str(r.afterTurnId), delivered_turn_id: str(r.deliveredTurnId)});
const hBudget = b => ({id: b.id, opened_at: b.openedAt, state: Cap(b.state),
  limits: {time_minutes: b.limits.timeMinutes, delegations: b.limits.delegations, commands: b.limits.commands, reviews: b.limits.reviews, checks: b.limits.checks},
  used: {active_ms: b.used.activeMs, delegations: b.used.delegations, commands: b.used.commands, reviews: b.used.reviews, checks: b.used.checks,
    tools: b.used.tools, failures: b.used.failures, retries: b.used.retries},
  unlimited: !!b.unlimited, active_since: str(b.activeSince), halt: opt(b.halt, h => ({reason: Cap(h.reason), at: h.at})),
  auto_continue: opt(b.autoContinue, a => ({count: a.count, stopped: !!a.stopped}))});
const hRestore = m => ({id: m.id, kind: Cap(m.kind), target_turn_id: str(m.targetTurnId), stage: Cap(m.stage), wrote: m.wrote, trashed: m.trashed,
  skipped: m.skipped, unknown: m.unknown ?? null, at: m.at, resolved: opt(m.resolved, Cap)});
const sval = v => (typeof v === 'boolean' ? ['Flag', v] : ['Text', v]);
const hItem = i => {
  const def = LAIR.isSettingId(i.id) ? LAIR.SETTINGS[i.id] : undefined;
  return {id: i.id, def: opt(def, d => ({apply: Cap(d.apply), page: d.page ?? '', row: str(d.row)})),
    target: opt(i.target, t => ({session_id: str(t.sessionId), project_id: str(t.projectId)})), from: opt(i.from, sval), to: opt(i.to, sval),
    risk: Cap(i.risk), reason: i.reason, state: Cap(i.state), actual: opt(i.actual, sval), needs: opt(i.needs, Cap), problem: opt(i.problem, Cap),
    detail: str(i.detail), at: str(i.at)};
};
const hProposal = p => ({id: p.id, turn_id: p.turnId, created_at: p.createdAt, items: p.items.map(hItem), note: str(p.note), topic: str(p.topic),
  reverted_at: str(p.revertedAt)});
const TOPICS = ['check', 'approval', 'engine', 'delegation', 'comfort', 'session'];
const topicCode = (t, others) => { if (!t) return -1; const k = TOPICS.indexOf(t); if (k >= 0) return k; if (!others.includes(t)) others.push(t); return 6 + others.indexOf(t); };
const RUNNING = ['running', 'waiting-approval', 'stopping'];

function hView(open, turns, names, expected, now) {
  const state = open.state, s = state.session;
  const budget = s.budget, card = budget && budget.state !== 'closed' && budget.card ? budget.card : undefined;
  const a = s.settingsAssistant, others = [];
  const last = s.turns.at(-1);
  return {
    row: hRow(open.row, names), custom_title: s.customTitle ?? null, created_at: s.createdAt, seen_at: str(s.seenAt),
    lock_reason: str(state.sessionLockReason), relocatable: state.sessionRelocatable === true, steerable: state.steerable === true,
    handoff: opt(state.handoffPlan, h => ({to: h.to, by: h.by, omitted: h.omitted, covered: h.covered, source: Cap(h.source)})),
    draft: opt(open.draft, d => ({text: d.text ?? '', revision: d.revision ?? 0})),
    pending: (s.pendingAttachments ?? []).map(hAttachment), excluded: (s.excludedScenes ?? []).map(hAttachment),
    approval_override: opt(s.approvalOverride, Cap), settings_assistant: !!a, run_as: !!s.runAs, speed: str(s.speed), mcp_off: s.mcpOff ?? [],
    sync: opt(s.sync, x => ({owner: x.owner, owner_name: x.ownerName, origin_project_path: str(x.originProjectPath)})),
    foreign: open.row.syncForeign !== undefined,
    last_canceled: opt(s.lastCanceled, c => ({id: c.id, at: c.at, title: c.title, files: c.files, fresh_thread: !!c.freshThread, steer: !!c.steer})),
    budget: opt(budget, hBudget), now,
    queue: (s.queue ?? []).map(hQueued), compactions: (s.compactions ?? []).map(hCompaction), relocations: (s.relocations ?? []).map(hRelocation),
    delegations_json: JSON.stringify(expected.delegations),
    progress: (s.delegations ?? []).filter(d => d.status === 'running' && d.progress)
      .map(d => ({id: d.id, tools: d.progress.tools, last: str(d.progress.last), at: d.progress.at})),
    has_card: !!card, card_halted: budget?.state === 'halted', card_auto: opt(card ? budget.autoContinue : undefined, x => ({count: x.count, stopped: !!x.stopped})),
    card_deliverable: card?.deliverable ?? '', card_done: card?.done ?? [],
    card_targets: opt(card?.targets, t => ({confirmed: t.confirmed, candidate: t.candidate, unknown: t.unknown, note: str(t.note)})),
    card_has_verify: !!card?.verify, card_verify: (card?.verify ?? []).map(v => ({label: v.label, status: Cap(v.status)})),
    card_has_conflicts: !!card?.conflicts, card_conflicts: card?.conflicts ?? [], card_state: opt(card?.state, Cap),
    card_by_turn: str(card?.by?.turnId), card_updated_at: card?.updatedAt ?? '',
    scope: opt(state.recordScope, x => ({delegations: x.delegations, compactions: x.compactions})),
    terminal: opt(s.terminal, t => ({state: opt(t.state, Cap), started: t.started ?? null, state_at: str(t.stateAt), last_prompt: str(t.lastPrompt),
      done_at: str(t.doneAt), launched_at: str(t.launchedAt)})),
    usage_json: opt(state.usage, x => JSON.stringify(x)),
    folder: opt(open.folderStatus, f => ({missing: f.missing === true, branch: str(f.branch), commit: str(f.commit), worktree: f.worktree === true})),
    sources_off: s.sourcesOff === true, has_web: !!s.web, web_off: s.web?.off === true, has_sites: !!s.web?.sites, sites: s.web?.sites ?? [],
    memory_off: s.memoryOff === true, mode: opt(s.mode, Cap), restores: (s.restores ?? []).map(hRestore),
    start_choice_json: opt(s.startChoice, x => JSON.stringify(x)),
    branch: opt(s.branch, b => ({root_id: b.rootId, from_session_id: b.fromSessionId, at_turn_id: b.atTurnId, kind: Cap(b.kind), start_op: str(b.startOp)})),
    proposals: (s.settingsProposals ?? []).map(hProposal),
    topic_turn_ids: a ? s.turns.map(t => t.id) : [], turn_topics: a ? s.turns.map(t => topicCode(t.settingsTopic, others)) : [],
    last_status: !a || !last ? 2 : last.status === 'completed' ? 0 : RUNNING.includes(last.status) ? 1 : 2,
    from_session: !!a?.fromSessionId, done_topics: (a?.doneTopics ?? []).map(t => TOPICS.indexOf(t)).filter(k => k >= 0),
    stored: opt(a?.topics, t => ({turn_id: t.turnId, show: t.show})),
    turns_json: turns.map(t => JSON.stringify(t)), shown_ids: turns.map(t => String(t.id)),
    session_turns: s.turns.map(t => ({id: t.id, status: Cap(t.status), attachments: t.attachments?.length ?? 0, result_files: t.resultFiles?.length ?? 0})),
    older_ids: state.olderTurns?.ids ?? [], older_files: state.olderTurns?.files === true,
  };
}

const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [wf(k), wf(x)])) : v;
const rows = [];
const COUNTS = {fixed: 0, random: 0};
let phase = 'fixed';
function emit({row, session, state = {}, draft, folderStatus, turns = [], names, rev = {epoch: 'e-1', n: 7}, contract = 1, now = 1781000000000}) {
  const open = {row, draft, folderStatus, state: {...state, session}};
  Date.now = () => now;
  const out = LAIR.viewOf(open, rev, turns, names, contract);
  const expected = JSON.parse(JSON.stringify(out));
  const lair = JSON.stringify(out);
  const spec = JSON.stringify(wf(out));
  const tokens = [spec === lair ? '-' : 'KD-TN1', String(contract)];
  enc('View', hView(open, turns, names, expected, now), tokens, 'View');
  enc('Rev', rev, tokens, 'Rev');
  rows.push([JSON.stringify(spec), JSON.stringify(lair), tokens.join(' ')].join('\t'));
  COUNTS[phase]++;
}

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", ':', '=', ',', '/', '\\', '~', '.', '-', '#', '*', '가', '😀', 'é', '\u0000', '\u001f', '\u007f',
  ' ', ' ', '　', '﻿', '</script>'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'plain', 'x"y\\z', '한글 제목', '😀', 'a\nb', '# 제목\n본문', '**굵게** 글', '/Users/a/secret.txt 를 읽음', 'see https://x.test/p?q=1',
  word(int(8)), word(int(30)), word(int(90)), rnd() < 0.2 ? '😀'.repeat(int(150)) : word(int(260))]);
const maybe = (p, f) => (rnd() < p ? f() : undefined);
const many = (max, f) => Array.from({length: int(max + 1)}, f);
const flagv = () => pick([true, false, undefined]);
const num = () => pick([0, 1, 2, 7, 42, 1500, 1234567890123]);
const time = () => pick(['2026-12-10T00:00:00.000Z', '2026-12-09T23:59:59.999Z', '', 'not a date']);
// An object with only the members that are defined.
const obj = o => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined));
const wire = () => {
  if (rnd() < 0.15) return pick([{key: ''}, {key: 1}, [], 'str', {key: 'k', args: []}, {key: 'k', args: {a: true}}, {key: 'k'.repeat(201)}]);
  return obj({key: pick(['k', 'row.preview', 'x"y', '키']), args: maybe(0.6, () => Object.fromEntries(['a', 'name', '한글', 'x"y'].filter(() => rnd() < 0.4)
    .map(n => [n, rnd() < 0.5 ? text() : pick([0, 1, -5, 0.1, 1e21])])))});
};
const STATUSES = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const randomRow = () => obj({
  id: pick(['s1', 'sess-😀', text()]), title: text(), pinned: flagv(), projectPath: text(), model: pick(['gpt-6', text()]), updatedAt: time(),
  status: pick(['idle', ...STATUSES]), unread: flagv(), queued: maybe(0.5, num), held: maybe(0.5, num), compacting: flagv(), summarizing: flagv(),
  asking: flagv(), delegating: maybe(0.5, num), preview: text(), folderId: maybe(0.5, text), tagId: maybe(0.5, text), parentId: maybe(0.5, text),
  openQuestion: maybe(0.3, () => true), browserWait: maybe(0.3, () => true), commentCount: maybe(0.5, num), syncForeign: maybe(0.4, text),
  delegatingCommands: maybe(0.5, num), chatFolderPath: maybe(0.4, text),
  scheduleMarks: maybe(0.4, () => many(3, () => obj({id: 'm', name: text(), kind: pick(['same', 'new']), nextAt: maybe(0.5, time), paused: flagv()}))),
  runAs: maybe(0.3, () => ({personId: 'p', name: text()})), branch: maybe(0.3, () => ({rootId: text(), fromSessionId: 'f', atTurnId: 'a', kind: 'edit'})),
  worktreeOriginProjectId: pick([undefined, null, 'proj-1', 'proj-x']), projectId: pick([undefined, 'proj-1', 'proj-2', 'proj-x', '']),
  engine: maybe(0.6, text), account: maybe(0.4, text), createdAt: maybe(0.5, time), workingSince: maybe(0.3, time),
  previewKind: maybe(0.5, () => pick(['reply', 'approval', 'question', 'sub', 'tool', 'progress', 'working', 'failed', 'stopping', 'interrupted', 'unknown', 'prompt'])),
  previewI18n: maybe(0.3, wire), approval: maybe(0.4, () => pick(['ask', 'workspace', 'full'])), effort: maybe(0.4, () => pick(['high', ''])),
  lockedReason: maybe(0.3, text), lockedReasonI18n: maybe(0.3, wire),
  terminal: maybe(0.4, () => obj({state: maybe(0.6, () => pick(['working', 'waiting', 'asking', 'ended'])), started: maybe(0.5, () => rnd() < 0.5), doneAt: maybe(0.4, time)})),
});
const int53 = () => pick([0, 1, -1, 42, 1500, 9007199254740991, -9007199254740991]);
const attachment = () => obj({id: pick(['a1', '', 'att-😀']), name: text(), path: text(), size: int53(), mode: pick(['reference', 'copy']), createdAt: time(),
  scene: maybe(0.3, () => ({clipId: text(), ms: int53(), kind: pick(['start', 'change', 'interval', 'end']), durationMs: int53()})), durationMs: maybe(0.3, int53)});
const queued = () => obj({id: pick(['q1', '', 'q-😀"']), text: text(), createdAt: time(), state: pick(['pending', 'held', 'waiting']),
  heldReason: maybe(0.3, text), heldReasonI18n: maybe(0.3, wire), delivery: maybe(0.3, () => many(3, text)), continuation: maybe(0.3, text),
  attachments: maybe(0.4, () => many(3, attachment)),
  waitingFor: maybe(0.4, () => obj({sessionId: 's2', title: text(), titleI18n: maybe(0.3, wire), prep: flagv(), stuck: maybe(0.3, text),
    stuckI18n: maybe(0.3, wire), admin: maybe(0.3, text), engineUpdate: flagv(), children: flagv()}))});
const compaction = () => obj({id: pick(['c1', text()]), engine: pick(['codex', 'claude', text()]), model: text(),
  status: pick(['running', 'completed', 'failed', 'interrupted', 'unknown', 'timeout', 'stopped', 'weird', '']), createdAt: time(),
  trigger: maybe(0.4, () => 'auto'), kind: maybe(0.4, () => 'summary'), source: maybe(0.4, () => pick(['thread', 'record'])), completedAt: maybe(0.4, time),
  preTokens: maybe(0.4, num), postTokens: maybe(0.4, num), hasSummary: maybe(0.4, () => rnd() < 0.5), summaryChars: maybe(0.4, num),
  error: maybe(0.3, text), errorI18n: maybe(0.3, wire), afterTurnId: maybe(0.3, text), durationMs: maybe(0.3, num),
  restart: maybe(0.3, () => obj({documents: many(3, () => obj({name: text(), path: text(), source: pick(['attachment', 'result', 'project']),
    mode: maybe(0.5, () => pick(['reference', 'copy']))})), auto: maybe(0.4, () => rnd() < 0.5), reason: maybe(0.4, text), newWork: flagv()}))});
const relocation = () => obj({id: 'r1', from: text(), to: text(), at: time(), afterTurnId: maybe(0.5, text), deliveredTurnId: maybe(0.5, text)});
const canceled = () => obj({id: text(), at: time(), title: text(), files: num(), freshThread: flagv(), steer: flagv()});
const card = () => obj({deliverable: text(), done: many(3, text), updatedAt: time(),
  targets: maybe(0.5, () => obj({confirmed: num(), candidate: num(), unknown: num(), note: maybe(0.5, text)})),
  verify: maybe(0.6, () => many(4, () => ({label: text(), status: pick(['planned', 'done', 'skipped'])}))), conflicts: maybe(0.4, () => many(3, text)),
  state: maybe(0.5, () => pick(['working', 'done', 'waiting-user', 'blocked'])), by: maybe(0.5, () => ({turnId: text()}))});
const budget = (state = pick(['open', 'open', 'halted', 'closed'])) => obj({id: 'b1', openedAt: time(), state,
  limits: {timeMinutes: pick([0, 120]), delegations: pick([0, 24]), commands: num(), reviews: num(), checks: num()},
  used: {activeMs: pick([0, 59999, 60000, 7200000, 281474976710656]), delegations: num(), commands: num(), reviews: num(), checks: num(), tools: num(), failures: pick([0, 2]), retries: pick([0, 3])},
  unlimited: maybe(0.2, () => true), activeSince: maybe(0.4, () => pick(['2026-06-09T00:00:00.000Z', '2030-01-01T00:00:00.000Z', 'nope', ''])),
  halt: maybe(0.4, () => ({reason: pick(['time', 'delegations', 'commands', 'reviews', 'checks']), at: time()})),
  autoContinue: maybe(0.4, () => obj({count: num(), stopped: flagv()})), card: maybe(0.6, card)});
const restore = (i = 0) => obj({id: `op${i}`, kind: pick(['rewind', 'undo', 'apply']), targetTurnId: maybe(0.5, text),
  stage: pick(['planned', 'writing', 'done', 'failed', 'interrupted']), wrote: num(), trashed: num(), skipped: num(), unknown: maybe(0.4, num), at: time(),
  resolved: maybe(0.3, () => pick(['undone', 'redone']))});
const SETTING_IDS = Object.keys(LAIR.SETTINGS);
const settingId = () => pick([pick(SETTING_IDS), pick(SETTING_IDS), pick(SETTING_IDS), 'no.such', '']);
const sv = () => pick([true, false, '', 'on', text()]);
const item = () => obj({id: settingId(), target: maybe(0.3, () => obj({sessionId: maybe(0.5, text), projectId: maybe(0.5, text)})), from: maybe(0.5, sv), to: maybe(0.5, sv),
  risk: pick(['normal', 'caution']), reason: text(), state: pick(['pending', 'applied', 'applied', 'failed', 'declined', 'reverted', 'stale']), actual: maybe(0.3, sv),
  needs: maybe(0.2, () => 'recovery-order'), problem: maybe(0.2, () => pick(['changed', 'rejected', 'mismatch', 'target', 'unavailable'])),
  detail: maybe(0.3, text), at: maybe(0.3, time)});
const TIDS = ['t0', 't1', 't2', 't3', 't4', 't5', '한', ''];
const proposal = () => obj({id: 'p1', turnId: pick(TIDS), createdAt: time(), items: many(3, item), note: maybe(0.4, text),
  topic: maybe(0.4, () => pick([...TOPICS, 'other'])), revertedAt: maybe(0.2, time)});
const sessionTurn = () => obj({id: pick(TIDS), status: pick([...STATUSES, 'completed', 'completed']),
  attachments: maybe(0.3, () => many(2, () => ({}))), resultFiles: maybe(0.3, () => many(2, () => ({}))),
  settingsTopic: maybe(0.4, () => pick([...TOPICS, 'other', 'else', '']))});
const delegation = () => {
  const d = {id: pick(['d-a', 'd-b', 'd-c', '위임']), status: pick(['running', 'running', 'completed', 'failed']), mode: 'research', task: text(),
    engine: 'codex', model: 'm', createdAt: time()};
  if (rnd() < 0.6) d.progress = obj({tools: num(), last: maybe(0.5, text), at: time()});
  return d;
};
const sessionValue = (rich = 0.5) => {
  const p = () => rich;
  const turns = many(rnd() < 0.1 ? 25 : 6, sessionTurn);
  return obj({
    id: 's1', turns, createdAt: time(), customTitle: maybe(p(), () => rnd() < 0.5), seenAt: maybe(p(), time),
    pendingAttachments: maybe(p(), () => many(3, attachment)), excludedScenes: maybe(p(), () => many(2, attachment)),
    approvalOverride: maybe(p(), () => pick(['ask', 'workspace', 'full'])), runAs: maybe(0.2, () => ({personId: 'p', name: 'n'})),
    speed: maybe(p(), () => pick(['fast', ''])), mcpOff: maybe(p(), () => many(3, text)),
    sync: maybe(p(), () => obj({owner: text(), ownerName: text(), originProjectPath: maybe(0.5, text)})), lastCanceled: maybe(p(), canceled),
    budget: maybe(p(), budget), queue: maybe(p(), () => many(3, queued)), compactions: maybe(p(), () => many(3, compaction)),
    relocations: maybe(p(), () => many(2, relocation)), delegations: maybe(p(), () => many(5, delegation)),
    terminal: maybe(p(), () => obj({state: maybe(0.5, () => pick(['working', 'waiting', 'asking', 'ended'])), started: maybe(0.5, () => rnd() < 0.5),
      stateAt: maybe(0.5, time), lastPrompt: maybe(0.5, text), doneAt: maybe(0.5, time), launchedAt: maybe(0.5, time), cliSession: 'hidden'})),
    sourcesOff: maybe(p(), () => pick([true, false])), web: maybe(p(), () => obj({off: maybe(0.5, () => pick([true, false])), sites: maybe(0.6, () => many(3, text))})),
    memoryOff: maybe(p(), () => pick([true, false])), mode: maybe(p(), () => pick(['research', 'plan', 'execute'])),
    restores: maybe(p(), () => Array.from({length: pick([0, 1, 3, 19, 20, 21, 27])}, (_, i) => restore(i))),
    startChoice: maybe(0.3, () => obj({engine: 'codex', reason: 'limit', toModel: maybe(0.5, text), credit: maybe(0.3, () => true)})),
    branch: maybe(p(), () => obj({rootId: text(), fromSessionId: text(), atTurnId: text(), kind: pick(['rewind', 'edit', 'regenerate', 'compare']), startOp: maybe(0.5, text), requestId: 'hidden'})),
    settingsProposals: maybe(p(), () => many(3, proposal)),
    settingsAssistant: maybe(0.45, () => obj({fromSessionId: maybe(0.5, () => pick(['s0', ''])), doneTopics: maybe(0.6, () => TOPICS.filter(() => rnd() < 0.3).concat(rnd() < 0.2 ? ['other'] : [])),
      topics: maybe(0.3, () => ({turnId: pick([turns.at(-1)?.id ?? 't0', 't1']), show: rnd() < 0.5}))})),
  });
};
const stateValue = (p = 0.5) => obj({
  sessionLockReason: maybe(p, text), sessionRelocatable: pick([true, false, undefined]), steerable: pick([true, false, undefined]),
  handoffPlan: maybe(p, () => ({to: pick(['codex', text()]), by: 'claude', omitted: num(), covered: num(), source: pick(['thread', 'record'])})),
  recordScope: maybe(p, () => ({delegations: num(), compactions: num()})),
  usage: maybe(p, () => ({engines: [{engine: 'codex', input: pick([0, 1.5, 1e21]), note: text()}]})),
  olderTurns: maybe(p, () => ({ids: many(3, () => pick([...TIDS, 'old'])), files: rnd() < 0.3})),
});
const NAMES = new Map([['proj-1', '프로젝트'], ['proj-2', '']]);
const randomCase = () => {
  const session = sessionValue(pick([0.15, 0.5, 0.9]));
  const ids = session.turns.map(t => t.id);
  const turns = rnd() < 0.2 ? [] : [...ids.filter(() => rnd() < 0.5), ...(rnd() < 0.15 ? ['extra'] : [])].map(id => ({id, text: text()}));
  return {row: randomRow(), session, state: stateValue(), draft: pick([undefined, null, {text: text(), revision: num()}]),
    folderStatus: maybe(0.4, () => obj({missing: maybe(0.4, () => true), branch: maybe(0.5, text), commit: maybe(0.5, text), worktree: maybe(0.4, () => true)})),
    turns, names: pick([undefined, NAMES]), rev: {epoch: pick(['e-1', '', text()]), n: num()}, contract: pick([1, 2, 2, 3]),
    now: pick([1781000000000, 0, 1900000000000])};
};

// ---- fixed cases (GAPS LMAPWXWY-T1) ----
const baseRow = o => obj({id: 's1', title: 't', projectPath: '/p', model: 'm', updatedAt: '2026-12-10T00:00:00.000Z', status: 'idle', preview: 'pv', ...o});
const minimal = (session = {}, over = {}) => ({row: baseRow({}), session: {id: 's1', turns: [], createdAt: 'c', ...session}, ...over});
emit(minimal());
emit(minimal({}, {contract: 2}));
// every flag true over empty lists
const flagsOnly = {customTitle: true, pendingAttachments: [], excludedScenes: [], runAs: {personId: '', name: ''}, mcpOff: [], queue: [], compactions: [], relocations: [], delegations: [],
  budget: {...budget('halted'), card: {deliverable: '', done: [], updatedAt: '', verify: [], conflicts: []}}, sourcesOff: true, web: {off: true, sites: []}, memoryOff: true,
  restores: [], settingsProposals: [], settingsAssistant: {fromSessionId: 'x', doneTopics: []}, terminal: {}};
for (const contract of [1, 2]) emit(minimal(flagsOnly, {contract, state: {sessionRelocatable: true, steerable: true, olderTurns: {ids: [], files: true}}, folderStatus: {}}));
for (const web of [{}, {off: true}, {off: false}, {sites: []}, {sites: ['a', 'b']}, {off: true, sites: ['a']}]) emit(minimal({web}));
for (const f of [undefined, {}, {missing: true}, {branch: 'b'}, {commit: 'c'}, {worktree: true}, {missing: true, branch: 'b', commit: 'c', worktree: true}]) emit(minimal({}, {folderStatus: f}));
const TERM = {state: 'working', started: false, stateAt: 'a', lastPrompt: 'p', doneAt: 'd', launchedAt: 'l'};
emit(minimal({terminal: {}}));
for (const key of Object.keys(TERM)) { emit(minimal({terminal: {[key]: TERM[key]}})); const t = {...TERM}; delete t[key]; emit(minimal({terminal: t})); }
// row createdAt and row terminal, present and absent
for (const createdAt of [undefined, '', 'row-c']) for (const terminal of [undefined, {state: 'ended', started: true}]) for (const sterm of [undefined, {state: 'asking'}])
  for (const customTitle of [undefined, false]) emit({...minimal({terminal: sterm, customTitle}), row: baseRow({createdAt, terminal})});
for (const n of [0, 1, 19, 20, 21, 22, 45]) emit(minimal({restores: Array.from({length: n}, (_, i) => restore(i))}));
for (const state of ['open', 'halted', 'closed']) for (const withCard of [false, true]) { const b = budget(state); if (withCard) b.card = card(); else delete b.card; emit(minimal({budget: b})); }
for (const approvalOverride of [undefined, 'ask', 'workspace', 'full']) for (const runAs of [undefined, {personId: 'p', name: 'n'}]) for (const sa of [undefined, {}])
  emit(minimal({approvalOverride, runAs, settingsAssistant: sa}));
for (const mode of [undefined, 'research', 'plan', 'execute']) emit(minimal({mode}));
for (const kind of ['rewind', 'edit', 'regenerate', 'compare']) for (const startOp of [undefined, 'o']) emit(minimal({branch: obj({rootId: 'r', fromSessionId: 'f', atTurnId: 'a', kind, startOp})}));
for (const source of ['thread', 'record']) emit(minimal({}, {state: {handoffPlan: {to: 'codex', by: 'claude', omitted: 3, covered: 1, source}}}));
for (const draft of [undefined, null, {text: '', revision: 0}, {text: 'd', revision: 9}]) emit(minimal({}, {draft}));
for (const row of [{}, {syncForeign: ''}, {syncForeign: 'x'}]) emit({...minimal({sync: {owner: 'o', ownerName: 'n'}}), row: baseRow(row)});
// delegation progress: contract, duplicates, non-running, no progress
const dg = (id, status, tools) => ({id, status, mode: 'research', task: 't', engine: 'codex', model: 'm', createdAt: 'c', ...(tools === undefined ? {} : {progress: {tools, at: 'a', ...(tools % 2 ? {last: 'l'} : {})}})});
for (const contract of [1, 2, 3]) for (const list of [[], [dg('a', 'running')], [dg('a', 'completed', 1)], [dg('a', 'running', 1)], [dg('a', 'running', 1), dg('b', 'running', 2), dg('a', 'running', 3)],
  [dg('a', 'running', 1), dg('a', 'running', 2)], [dg('a', 'completed', 9), dg('b', 'running', 2), dg('a', 'running', 5), dg('b', 'running', 6)]]) emit(minimal({delegations: list}, {contract}));
// older turns / shown ids
const tl = (id, extra = {}) => ({id, status: 'completed', ...extra});
for (const shown of [[], ['a'], ['b'], ['a', 'b', 'c'], ['zz'], ['a', 'a']]) for (const extra of [{}, {attachments: [{}]}, {resultFiles: [{}]}, {attachments: []}])
  for (const olderTurns of [undefined, {ids: ['o1', 'a'], files: false}, {ids: [], files: true}])
    emit(minimal({turns: [tl('a', extra), tl('b'), tl('a'), tl('c')]}, {turns: shown.map(id => ({id})), state: obj({olderTurns})}));
// settings topics: status x busy x stored x proposals x topic
for (const status of STATUSES) for (const queue of [undefined, [], [queued()]]) for (const sa of [{}, {fromSessionId: 'x'}, {fromSessionId: ''}, {topics: {turnId: 'b', show: true}}, {topics: {turnId: 'b', show: false}}, {topics: {turnId: 'a', show: true}}])
  emit(minimal({turns: [tl('a', {settingsTopic: 'check'}), {id: 'b', status}], queue, settingsAssistant: sa}));
for (const topic of [undefined, '', ...TOPICS, 'other']) for (const status of ['completed', 'running']) for (const states of [null, [], ['pending'], ['applied'], ['declined', 'applied'], ['applied', 'pending']])
  emit(minimal({turns: [tl('a', topic === undefined ? {} : {settingsTopic: topic}), {id: 'b', status}], settingsAssistant: {doneTopics: topic ? [topic] : [], fromSessionId: 'f'},
    settingsProposals: states === null ? undefined : [{id: 'p', turnId: 'b', createdAt: 'c', items: states.map(s => ({id: 'x', risk: 'normal', reason: 'r', state: s}))}]}));
emit(minimal({turns: [{id: 'a', status: 'running'}, {id: 'b', status: 'completed'}], settingsAssistant: {}}));
emit(minimal({turns: [], settingsAssistant: {}}));
// an earlier busy turn hides the end card even when the last turn is completed
for (const status of STATUSES) emit(minimal({turns: [{id: 'a', status}, tl('b', {settingsTopic: 'check'})], settingsAssistant: {}}));
// every control character, quote, backslash and line separators in every copied text field
for (const c of [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' ']) {
  const s = `a${c}b`;
  const att = {id: s, name: s, path: s, size: 1, mode: 'copy', createdAt: s, scene: {clipId: s, ms: 1, kind: 'end', durationMs: 2}};
  emit({row: baseRow({id: s, title: s, projectPath: s, model: s, updatedAt: s, preview: s, folderId: s, createdAt: s}), contract: 2, rev: {epoch: s, n: 1}, names: new Map([[s, s]]),
    draft: {text: s, revision: 1}, folderStatus: {branch: s, commit: s}, turns: [{id: s, text: s}],
    state: {sessionLockReason: s, handoffPlan: {to: s, by: s, omitted: 1, covered: 1, source: 'record'}, olderTurns: {ids: [s], files: false}, usage: {note: s}},
    session: {id: 's1', turns: [{id: s, status: 'completed'}, {id: `${s}2`, status: 'completed'}], createdAt: s, seenAt: s, speed: s, mcpOff: [s], pendingAttachments: [att], excludedScenes: [att],
      sync: {owner: s, ownerName: s, originProjectPath: s}, lastCanceled: {id: s, at: s, title: s, files: 1},
      budget: {...budget('halted'), id: s, openedAt: s, activeSince: s, halt: {reason: 'time', at: s}, card: {deliverable: s, done: [s], updatedAt: s, targets: {confirmed: 1, candidate: 1, unknown: 1, note: s}, verify: [{label: s, status: 'planned'}], conflicts: [s], by: {turnId: s}}},
      queue: [{id: s, text: s, createdAt: s, state: 'held', heldReason: s, delivery: [s], continuation: s, attachments: [att], waitingFor: {sessionId: s, title: s, stuck: s, admin: s}}],
      compactions: [{id: s, engine: s, model: s, status: s, createdAt: s, completedAt: s, error: s, afterTurnId: s, restart: {documents: [{name: s, path: s, source: 'project'}], reason: s, newWork: true}}],
      relocations: [{id: s, from: s, to: s, at: s, afterTurnId: s, deliveredTurnId: s}], delegations: [{...dg(s, 'running', 1), progress: {tools: 1, last: s, at: s}}],
      terminal: {stateAt: s, lastPrompt: s, doneAt: s, launchedAt: s}, web: {sites: [s]}, restores: [{...restore(), id: s, targetTurnId: s, at: s}], startChoice: {engine: s, reason: 'limit'},
      branch: {rootId: s, fromSessionId: s, atTurnId: s, kind: 'edit', startOp: s},
      settingsProposals: [{id: s, turnId: s, createdAt: s, note: s, topic: s, revertedAt: s, items: [{id: s, risk: 'normal', reason: s, state: 'applied', from: s, to: s, actual: s, detail: s, at: s, target: {sessionId: s, projectId: s}}]}]}});
}
// every setting id once (the catalog lookup)
emit(minimal({settingsProposals: [{id: 'p', turnId: 't', createdAt: 'c', items: SETTING_IDS.map(id => ({id, risk: 'normal', reason: 'r', state: 'pending'}))}]}));
// ---- perf inputs (--print-cells): S minimal; M the usual open chat; L a long chat ----
function perfCell(size) {
  if (size === 'S') return {row: baseRow({}), session: {id: 's1', turns: [], createdAt: '2026-12-10T00:00:00.000Z'}};
  const L = size === 'L';
  const at = '2026-12-10T00:00:00.000Z';
  const turns = Array.from({length: L ? 200 : 20}, (_, i) => ({id: `turn-${String(i).padStart(4, '0')}`, status: 'completed'}));
  const att = i => ({id: `att-${i}`, name: `화면 ${i}.png`, path: `/Users/a/project/shots/${i}.png`, size: 120000 + i, mode: 'reference', createdAt: at});
  const shown = turns.slice(-(L ? 100 : 10)).map(t => ({id: t.id, status: t.status, prompt: '요청 한 줄 "quoted"\n둘째 줄', text: '답변 본문 '.repeat(20), createdAt: at}));
  const q = i => ({id: `queue-${i}`, text: '다음에 할 일: 테스트를 돌리고 결과를 알려 줘', createdAt: at, state: 'pending'});
  const comp = i => ({id: `comp-${i}`, engine: 'codex', model: 'gpt-6', status: 'completed', createdAt: at, completedAt: at, preTokens: 120000, postTokens: 30000, hasSummary: true, summaryChars: 4200, afterTurnId: turns[i].id});
  const rest = i => ({id: `op-${i}`, kind: 'rewind', targetTurnId: turns[i % turns.length].id, stage: 'done', wrote: 3, trashed: 1, skipped: 0, at});
  return {
    row: baseRow({title: '휴대폰에서 보는 대화', preview: '마지막 답변 첫 줄', engine: 'codex', account: 'main', createdAt: at, effort: 'high', approval: 'workspace', projectId: 'proj-1'}),
    names: new Map([['proj-1', '프로젝트']]), contract: 2, draft: {text: '보내기 전 초안', revision: 4}, turns: shown,
    session: {id: 's1', turns, createdAt: at, seenAt: at, mode: 'execute', pendingAttachments: [att(1), att(2), att(3)], queue: [q(1), q(2)], compactions: [comp(1), comp(2)],
      restores: Array.from({length: L ? 30 : 5}, (_, i) => rest(i)),
      settingsProposals: [{id: 'prop-1', turnId: turns.at(-1).id, createdAt: at, items: Object.keys(LAIR.SETTINGS).slice(0, 3).map(id => ({id, risk: 'normal', reason: '이 대화에 맞아서', state: 'applied', from: false, to: true, at}))}],
      budget: {id: 'budget-1', openedAt: at, state: 'open', limits: {timeMinutes: 120, delegations: 24, commands: 3, reviews: 2, checks: 1},
        used: {activeMs: 3600000, delegations: 4, commands: 1, reviews: 0, checks: 0, tools: 31, failures: 2, retries: 1},
        card: {deliverable: '휴대폰 대화 머리말 이식', done: ['차이 0', '돌연변이 전부 잡힘'], updatedAt: at, verify: [{label: '심판', status: 'done'}], state: 'working'}}},
  };
}
for (const size of ['S', 'M', 'L']) emit(perfCell(size));
if (values['print-cells']) { await new Promise(done => process.stdout.write(rows.slice(-3).join('\n') + '\n', done)); process.exit(0); }
// ---- random ----
phase = 'random';
for (let i = 0, total = Number(values.random); i < total; i++) emit(randomCase());
process.stderr.write(`cases fixed ${COUNTS.fixed} random ${COUNTS.random}\n`);
process.stdout.write(rows.join('\n') + '\n');
