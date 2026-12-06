import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// LMAP-O cuts from update-pair.ts at 8bd72631. Unicode escapes preserve the
// upstream comments for the line-by-line check.
const cuts = new Map([
  [14, [
    "function sideOf(status: UpdateStatus): Side {",
    "  if (status.waiting || status.available?.downloadUrl || status.available?.savedPath || !status.canApply) return 'other';",
    "  switch (status.phase) {",
    "    case 'available': return 'get';",
    "    case 'downloading': case 'verifying': return 'prep';",
    "    case 'ready': return 'ready';",
    "    default: return 'other';",
    "  }",
    "}",
  ]],
  [25, [
    "export function pairPlan(input: { host: UpdateStatus | null | undefined; own: UpdateStatus | null | undefined; hostControl: boolean; waiting: boolean }): PairPlan {",
    "  if (input.waiting) return 'waiting';",
    "  if (!input.hostControl || !input.host || !input.own) return 'own';",
    "  const host = sideOf(input.host);",
    "  const own = sideOf(input.own);",
    "  if (host === 'other' || own === 'other') return 'own';",
    "  if (host === 'ready' && own === 'ready') return 'both-ready';",
    "  if (host === 'get' || own === 'get') return 'both-get';",
    "  return 'preparing';",
    "}",
  ]],
  [37, [
    "export const keepsApplyError = (phase: UpdateStatus['phase'] | undefined): boolean => phase === 'ready' || phase === 'downloading' || phase === 'verifying';",
  ]],
  [80, [
    "const POLL_MS = 5000;",
    "const GIVE_UP_MS = 600_000;",
  ]],
  [94, [
    "const clearFlow = () => {",
    "  pending = undefined;",
    "  if (timer !== undefined) { clearTimeout(timer); timer = undefined; }",
    "};",
    "",
    "function stop(reason: Exclude<StopReason, 'ownFailed'>) {",
    "  clearFlow();",
    "  notice = reason;",
    "  noticeDetail = '';",
    "  toast(spText(STOP_KEY[reason]), 10000);",
    "  latest?.redraw();",
    "}",
  ]],
  [108, [
    "function judge(flow: Pending, status: UpdateStatus): 'go' | 'stop' | 'wait' {",
    "  const result = status.lastResult;",
    "  const fresh = result !== undefined && result.jobId !== flow.fromResult;",
    "  if (fresh && result.outcome !== 'updated') return 'stop';",
    "  // \ud655\uc815\uc740 \uc774\ubc88 \uae30\ub3d9\uc758 \uc791\uc5c5 \uacb0\uacfc\ub9cc \ubcf8\ub2e4. \uac19\uc740 \ud310\uc73c\ub85c \uc62c\ub9b0 \uc801\uc774 \uc788\uc73c\uba74 \uc9c0\ub09c \uc791\uc5c5\uc758 updated \uacb0\uacfc\uac00 \ub0a8\uc544 \uc788\uc5b4 lastResult \ub85c\ub294 \ud310\ub2e8\ud558\uc9c0 \ubabb\ud55c\ub2e4.",
    "  return status.current.build !== flow.fromBuild && status.startupUpdate === 'confirmed' ? 'go' : 'wait';",
    "}",
  ]],
  [116, [
    "function schedule(flow: Pending) {",
    "  timer = setTimeout(() => { timer = undefined; void step(flow); }, POLL_MS);",
    "}",
    "",
    "async function step(flow: Pending) {",
    "  if (pending !== flow) return;",
    "  const overdue = (): boolean => {",
    "    if (Date.now() - flow.startedAt <= GIVE_UP_MS) return false;",
    "    stop('unconfirmed');",
    "    return true;",
    "  };",
    "  if (overdue()) return;",
    "  let state: { phase?: unknown } | null = null;",
    "  try { state = await window.lair.remote.guest({ kind: 'state' }) as { phase?: unknown } | null; } catch { state = null; }",
    "  if (pending !== flow) return;",
    "  if (overdue()) return;",
    "  const phase = state?.phase;",
    "  if (phase === 'version-mismatch') { stop('mismatch'); return; }",
    "  if (phase !== 'connected' && phase !== 'connecting' && phase !== 'reconnecting') { stop('lost'); return; }",
    "  if (phase === 'connected') {",
    "    let status: UpdateStatus | null = null;",
    "    try { status = await window.lair.remote.guest({ kind: 'update', action: 'status' }) as UpdateStatus | null; } catch { status = null; }",
    "    if (pending !== flow) return;",
    "    if (overdue()) return;",
    "    const verdict = status ? judge(flow, status) : 'wait';",
    "    if (verdict === 'stop') { stop('hostFailed'); return; }",
    "    if (verdict === 'go') {",
    "      const apply = latest?.applyOwn;",
    "      clearFlow();",
    "      latest?.redraw();",
    "      if (!apply) return;",
    "      const result = await apply();",
    "      // \uae30\ub2e4\ub9ac\ub294 \ub3d9\uc548 \ub2e4\ub978 \ud750\ub984\uc774 \uc2dc\uc791\ub410\uc73c\uba74(\uc0c8 pending) \uadf8 \ud654\uba74\uc744 \ub36e\uc9c0 \uc54a\ub294\ub2e4.",
    "      if (!result.ok && pending === undefined) {",
    "        notice = 'ownFailed';",
    "        noticeDetail = result.reason ?? spText('settingsPanels.update.pair.ownBusy');",
    "        latest?.redraw();",
    "      }",
    "      return;",
    "    }",
    "  }",
    "  schedule(flow);",
    "}",
  ]],
  [338, [
    "  if ((notice === 'ownFailed' && (input.ownApplying || !keepsApplyError(input.own.phase))) || (notice === 'requestFailed' && (input.hostApplying || input.plan !== 'both-ready'))) {",
  ]],
]);

const source = readFileSync(join(process.argv[2], 'src/renderer/panels/update-pair.ts'), 'utf8').split(/\r?\n/);
for (const [start, lines] of cuts) {
  lines.forEach((line, i) => assert.equal(source[start + i - 1], line, `Lair line ${start + i}`));
}

const piece = start => cuts.get(start).join('\n').replace(/^export /, '');
const program = [
  ...[14, 25, 37, 80, 94, 108, 116].map(piece),
  `function clears(notice, input) {
${piece(338)}
    return true;
  }
  return false;
}`,
  `let pending, timer, notice, noticeDetail, latest;
const flow = { fromBuild: 'old', fromResult: 'old', startedAt: 100 };
const replacement = {};
const Date = { now: () => time };
let time, events, scenario;
function checkpoint(index) {
  time = flow.startedAt + scenario[index + 3];
  if (!scenario[index]) pending = replacement;
}
const spText = key => key;
const STOP_KEY = { unconfirmed: 'U', mismatch: 'M', lost: 'L', hostFailed: 'F' };
const toast = key => events.push(key);
const setTimeout = () => { events.push('R'); return 1; };
const clearTimeout = () => {};
const window = { lair: { remote: { async guest(request) {
  if (request.kind === 'state') {
    events.push('Q');
    await Promise.resolve();
    checkpoint(1);
    const conn = scenario[6];
    if (conn === -2) throw new Error('state');
    if (conn === -1) return null;
    return { phase: connection[conn] ?? 'unknown' };
  }
  assert.deepEqual(request, {kind: 'update', action: 'status'});
  events.push('S');
  await Promise.resolve();
  checkpoint(2);
  const reply = scenario[7];
  if (reply === -2) throw new Error('status');
  if (reply === -1) return null;
  return [
    hostStatus(1, 0, 1, 0, 1),
    hostStatus(1, 0, 0, 0, 1),
    hostStatus(1, 0, 1, 0, 0),
  ][reply];
} } } };
async function trace(args) {
  scenario = args;
  const [, , , , , , , , hasApply, ok, newPending] = args;
  events = [];
  pending = flow;
  timer = undefined;
  notice = undefined;
  noticeDetail = '';
  latest = {
    redraw: () => events.push(notice === 'ownFailed' ? 'N' : 'D'),
    applyOwn: hasApply ? async () => {
      events.push('A');
      await Promise.resolve();
      if (newPending) pending = replacement;
      return {ok: Boolean(ok)};
    } : undefined,
  };
  checkpoint(0);
  await step(flow);
  return events.join('') + ':' + (pending === flow ? 'old' : pending ? 'new' : 'none');
}
`,
].join('\n');

const phases = ['off', 'idle', 'checking', 'available', 'downloading', 'verifying', 'ready', 'applying', 'error'];
const sides = ['other', 'get', 'prep', 'ready'];
const plans = ['waiting', 'both-get', 'preparing', 'both-ready', 'own'];
const verdicts = ['go', 'stop', 'wait'];
const notices = [undefined, 'hostFailed', 'mismatch', 'lost', 'unconfirmed', 'ownFailed', 'requestFailed'];
const connection = ['version-mismatch', 'connected', 'connecting', 'reconnecting'];
const has = (flags, bit) => Boolean(flags & bit);
const statusOf = (phase, flags) => ({
  phase: phases[phase],
  waiting: has(flags, 1) ? 'other' : undefined,
  available: { downloadUrl: has(flags, 2) ? 'url' : '', savedPath: has(flags, 4) ? 'path' : '' },
  canApply: has(flags, 8),
});
const hostStatus = (hasResult, sameJob, updated, sameBuild, confirmed) => ({
  lastResult: hasResult ? { jobId: sameJob ? 'old' : 'new', outcome: updated ? 'updated' : 'failed' } : undefined,
  current: { build: sameBuild ? 'old' : 'new' },
  startupUpdate: confirmed ? 'confirmed' : 'observing',
});
const lair = new Function('assert', 'connection', 'hostStatus', stripTypeScriptTypes(program) +
  "\nreturn {sideOf, pairPlan, keepsApplyError, judge, clears, trace, GIVE_UP_MS};")(
  assert, connection, hostStatus,
);

function* grid(...domains) {
  if (!domains.length) {
    yield [];
    return;
  }
  const [first, ...rest] = domains;
  for (const value of first) {
    for (const tail of grid(...rest)) yield [value, ...tail];
  }
}

const range = (start, end) => Array.from({length: end - start + 1}, (_, i) => start + i);
const bits = [0, 1];
const phaseCodes = range(-1, 9);
const flags = [...range(0, 15), ...range(-16, -1)];
const output = [];
function row(op, args, expected) {
  output.push([op, ...args, '|', typeof expected === 'boolean' ? Number(expected) : expected].join(' '));
}

for (const [phase, mask] of grid(phaseCodes, flags)) {
  row('side', [phase, mask], sides.indexOf(lair.sideOf(statusOf(phase, mask))));
}
for (const [mask, host, own] of grid(flags, range(-1, 4), range(-1, 4))) {
  if ((mask & 15) === 14 && (sides[host] === undefined || sides[own] === undefined)) continue;
  const asStatus = side => statusOf([0, 3, 4, 6][side] ?? -1, 8);
  row('plan', [mask, host, own], plans.indexOf(lair.pairPlan({
    waiting: has(mask, 1), hostControl: has(mask, 2),
    host: has(mask, 4) ? asStatus(host) : null,
    own: has(mask, 8) ? asStatus(own) : undefined,
  })));
}
for (const phase of phaseCodes) row('keeps', [phase], lair.keepsApplyError(phases[phase]));
for (const args of grid(bits, bits, bits, bits, bits)) {
  row('judge', args, verdicts.indexOf(lair.judge({fromResult: 'old', fromBuild: 'old'}, hostStatus(...args))));
}
row('limit', [], lair.GIVE_UP_MS);
for (const elapsed of ['-9223372036854775808', '-1', '0', '599999', '600000', '600001', '9223372036854775807']) {
  row('overdue', [elapsed], BigInt(elapsed) > BigInt(lair.GIVE_UP_MS));
}
for (const args of grid(range(-1, 7), bits, phaseCodes, bits, range(-1, 5))) {
  const [notice, ownApplying, phase, hostApplying, plan] = args;
  row('notice', args, lair.clears(notices[notice], {
    ownApplying, own: {phase: phases[phase]}, hostApplying, plan: plans[plan],
  }));
}

const times = [600000, 600001];
for (const args of grid(bits, bits, bits, times, times, times, range(-2, 4), range(-2, 2), bits, bits, bits)) {
  row('step', args, await lair.trace(args));
}
// The verdict slot is irrelevant for missing status. Exercise a sentinel and
// each valid verdict with both flow identities and both timeout decisions.
for (const args of grid(bits, bits, range(-1, 2))) {
  const [same, overdue] = args;
  const trace = await lair.trace([1, 1, same, 600000, 600000, times[overdue], 1, -1, 1, 0, 0]);
  const outcome = new Map([["QS:new", 0], ["QSUD:none", 1], ["QSR:old", 4]]).get(trace);
  assert.notEqual(outcome, undefined, trace);
  row("missing", args, outcome);
}
process.stdout.write(output.join('\n') + '\n');
