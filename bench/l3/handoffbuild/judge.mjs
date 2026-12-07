// LMAP-QS output judge. Usage: node judge.mjs <lair copy dir> <cases.json> <labels.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (a prelude standing in for the host imports, then the exact lines of
// src/backend/handoff.ts at Lair 5f14b25b, asserted by line range, with the `handoff.en` table of engine-text.ts pasted
// verbatim) and spec.ts, which is lair.ts with the port's byte rule (README KD-1: lengths and cuts are UTF-8 bytes, cuts
// floor/ceil to a char boundary). Node strips the types and runs the lines as written.
// Host stand-ins (README "Host side"): existsSync is `!path.startsWith('/gone')` (the generator's gone flag is that
// prefix), asyncReplyDisplay / originLabel / withJosa are the identity (English, display text in), clipNotice reads a
// `clipNotice` property the judge sets on each attachments array.
// Outputs: text is hex ('-' for empty); buildHandoff `TOO_LARGE` for HandoffTooLargeError; restartDocumentsFit 1 / 0;
// retainedLines as the retained zone text of buildHandoff (head, lines, blank line) or '-'.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath, labelsPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');
const L = JSON.parse(readFileSync(labelsPath, 'utf8'));

const hx = s => (s === undefined || s === '') ? '-' : Buffer.from(s, 'utf8').toString('hex');
const STATUS = ['completed', 'interrupted', 'failed', 'unknown', 'running'];
const STEER = ['sending', 'accepted', 'delivered', 'unknown', 'failed'];
const TOOL = ['completed', 'declined', 'failed'];
const AKIND = ['question', 'command', 'browser-origin', 'browser-handoff', 'mcp-tool', 'elicitation', 'file-change'];
const ASTATUS = ['pending', 'accepted', 'declined', 'expired', 'other'];
const CHANGE = ['added', 'deleted', 'renamed', 'modified'];

// labels.json (the hand / Pruv pieces) composed back into the engine-text.ts templates must be the table's text
{
  const T = ts.HANDOFF_EN;
  const eq = (a, b, what) => { if (a !== b) throw new Error(`labels.json ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`); };
  for (const k of ['intro', 'deltaIntro', 'retainedHead', 'statusAppExit', 'statusInterrupted', 'statusUnknown', 'toolDeclined', 'toolFailed',
    'noTextAttachOnly', 'noReply', 'toolSummaryHead', 'changedFilesHead', 'reportHead', 'fileCopy', 'fileReference', 'fileResult', 'fileGone',
    'askedHead', 'approvedHead', 'askClosedNoAnswer', 'askNotAnswered', 'approvalAllowedAuto', 'approvalAllowed', 'approvalDeclined', 'approvalClosed',
    'madeBySummary', 'madeByCompact']) {
    eq(L[k.replace(/[A-Z]/g, c => '_' + c.toLowerCase())], T[k], k);
  }
  for (const r of ['', 'why']) {
    const tail = r ? `${L.reason_sep}${r}${L.status_close}` : L.status_close;
    eq(L.status_not_sent + tail, T.statusNotSent(r), 'statusNotSent');
    eq(L.status_failed + tail, T.statusFailed(r), 'statusFailed');
  }
  eq(`${L.more_pre}7${L.more_post}`, T.more(7), 'more');
  eq(`${L.attached_pre}a, b${L.paren_close}`, T.attachedNames('a, b'), 'attachedNames');
  eq(`${L.refs_pre}x${L.paren_close}`, T.chatRefs('x'), 'chatRefs');
  eq(`${L.delivered_pre}0${L.delivered_post}`, T.delivered(0), 'delivered');
  eq(`${L.user_line}hi (f)`, T.userLine('hi', ' (f)'), 'userLine');
  for (const u of [false, true]) eq(`${L.steer_pre}${u ? L.steer_unknown : ''}${L.steer_sep}t`, T.steerLine(u, 't'), 'steerLine');
  eq(`${L.assistant_pre}E${L.assistant_sep}t`, T.assistantLine('E', 't'), 'assistantLine');
  eq(`${L.clip_pre}1,234${L.clip_post}`, T.clipNote('1,234'), 'clipNote');
  for (const g of ['', ', gone']) {
    eq(`${L.attached_line}n: p (k${g}${L.paren_close}`, T.attachedLine('n', 'p', 'k', g), 'attachedLine');
    eq(`${L.doc_line}n: p (k${g}${L.paren_close}`, T.docLine('n', 'p', 'k', g), 'docLine');
  }
  for (const k of CHANGE) eq(L[`change_${k}`], T.changeLabels[k], `changeLabels.${k}`);
  for (const k of ['verified', 'unverified', 'remaining']) eq(L[k], ts.REPORT_HEADINGS.en[k], `REPORT_HEADINGS.en.${k}`);
  eq(`${L.browser_handoff}r`, T.browserHandoffTarget('r'), 'browserHandoffTarget');
  eq(`${L.summary_head_pre}E m${L.summary_head_close}`, T.summaryBlockHead('E', 'm'), 'summaryBlockHead');
  eq(`${L.gap_pre}3${L.gap_post}`, T.summarySkippedGap(3), 'summarySkippedGap');
  eq(`${L.omitted_pre}4${L.omitted_post}`, T.omittedNote(4), 'omittedNote');
  for (const g of ['', ' G.']) {
    eq(`${L.all_pre}4${L.all_mid}m${L.all_by}E${L.all_dot}${g}${L.paren_close}`, T.omittedAllSummary(4, 'E', 'm', g), 'omittedAllSummary');
    eq(`${L.part_pre}4${L.part_mid}2${L.part_end}${g}${L.paren_close}`, T.omittedPartSummary(4, 2, g), 'omittedPartSummary');
  }
}

const withNotice = (list, notice) => Object.assign(list, { clipNotice: notice });

function approval(a) {
  const o = { id: 'a', kind: AKIND[a.kind], status: ASTATUS[a.status] };
  if (a.auto) o.auto = true;
  const f = a.f;
  for (const k of ['command', 'origin', 'url', 'reason', 'details', 'cwd']) if (f[k] !== undefined) o[k] = f[k];
  if (f.server !== undefined || f.message !== undefined) {
    o.elicitation = {};
    if (f.server !== undefined) o.elicitation.serverName = f.server;
    if (f.message !== undefined) o.elicitation.message = f.message;
  }
  if (a.kind === 0) {
    o.questions = a.qs.map(([q]) => ({ question: q }));
    const answers = {};
    for (const [q, ans] of a.qs) if (ans !== null) answers[q] = ans;
    o.answers = answers;
  }
  return o;
}

function turn(t) {
  const o = { id: 't', prompt: t.prompt, reply: t.reply, status: STATUS[t.status],
    attachments: withNotice(t.atts.map(a => ({ name: a.name, path: a.path, mode: a.copy ? 'copy' : 'reference' })), t.clip) };
  if (t.delivery !== null) o.delivery = { delegationIds: Array(t.delivery).fill('d') };
  if (t.refs.length) o.chatRefs = t.refs.map(r => ({ sessionId: 's', title: r.title, ...(r.missing ? { missing: true } : {}) }));
  if (t.steers.length) {
    o.steers = t.steers.map(s => ({ id: 's', text: s.text, status: STEER[s.status], ...(s.cancelled ? { cancelled: true } : {}),
      ...(s.delivery ? { delivery: { delegationIds: ['d'] } } : {}), attachments: withNotice([], s.clip) }));
  }
  if (t.app_exit) o.interruption = 'app-exit';
  if (t.pending) o.dispatch = 'pending';
  if (t.error !== null) o.error = t.error;
  if (t.engine !== null) o.execution = { engine: t.engine };
  if (t.approvals.length) o.approvals = t.approvals.map(approval);
  if (t.tools.length) o.activity = t.tools.map(x => ({ id: 'x', kind: x.kind, title: x.title, status: TOOL[x.status], ...(x.detail !== null ? { detail: x.detail } : {}) }));
  if (t.changes.length) o.changes = t.changes.map(c => ({ path: c.path, kind: CHANGE[c.kind], added: c.added, removed: c.removed }));
  if (t.dropped) o.changesDropped = t.dropped;
  if (t.report) o.report = { verified: t.report.v, unverified: t.report.u, remaining: t.report.r };
  return o;
}

function judge(m, c) {
  switch (c.p) {
    case 'B': {
      const s = c.src;
      const source = s ? { compactionId: 'c', engine: s.engine, afterIndex: s.after, text: s.text, ...(s.summary ? { kind: 'summary' } : {}),
        ...(s.skipped ? { skipped: s.skipped } : {}) } : undefined;
      try {
        return hx(m.buildHandoff(c.turns.map(turn), c.delta ? 'delta' : 'full', 'en', false, source, c.unknown).text);
      } catch (e) {
        if (e instanceof m.HandoffTooLargeError) return 'TOO_LARGE';
        throw e;
      }
    }
    case 'T': return hx(m.turnBlock(turn(c.turn), c.unknown, 'en'));
    case 'C': return hx(m.clip(c.block, c.limit, 'en'));
    case 'R': {
      const { decisions, files } = m.retainedLines(c.turns.map(turn), 'en');
      return hx(decisions.length || files.length ? `${m.HANDOFF_EN.retainedHead}\n${[...decisions, ...files].join('\n')}\n\n` : '');
    }
    case 'U': return hx(m.turnUserText(turn(c.turn)));
    case 'D': return m.restartDocumentsFit(c.docs.map(d => ({ name: d.name, path: d.path, source: d.result ? 'result' : 'attachment',
      mode: d.copy ? 'copy' : 'reference' })), 'en', c.new) ? '1' : '0';
    default: throw new Error(`bad case ${c.p}`);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${judge(ts, c)}\t${judge(spec, c)}`);
process.stdout.write(out.join('\n') + '\n');
