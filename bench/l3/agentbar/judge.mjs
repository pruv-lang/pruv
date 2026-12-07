import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(new URL('./lair-lines.json', import.meta.url), 'utf8'));
const path = 'src/renderer/browser-agent-bar.ts';
const actual = readFileSync(copy ? join(copy, path) :
  new URL('../../../.lair-delegation-notes/browser-agent-bar.ts', import.meta.url), 'utf8').split(/\r?\n/);
const ranges = pin[path];
for (const [range, lines] of Object.entries(ranges)) {
  const [first, last] = range.split(':').map(Number);
  assert.deepEqual(actual.slice(first - 1, last), lines, path + ':' + range);
}
const source = Object.values(ranges).flat().join('\n').replace(/^export /gm, '');
const makeOracle = runInNewContext(stripTypeScriptTypes(`(function () {
  let turn, nowMs;
  const app = { snapshot: { sessions: [] } };
  const runningTurn = () => turn;
  const active = status => status === 'running';
  const realDate = globalThis.Date;
  const Date = { now: () => nowMs, parse: realDate.parse };
  const t = (key, values) => key + (values ? ':' + Object.values(values).join(',') : '');
  ${source}
  return {
    label: (kind, op) => kind === 'D' ? doneOpText(op) : nowOpText(op),
    scopedLabel: (agentOp) => opLabelFor({ agentOp }, 'owner'),
    clock: (now, start) => { nowMs = now; return clockText(0, start); },
    work(tab, facts) {
      ({ turn, nowMs } = facts);
      app.snapshot.sessions = [{ id: tab.ownerSessionId ?? tab.sharedSessionId, status: facts.status }];
      const work = agentWork(tab);
      const run = agentRuns.get(tab.id);
      return work ? [work.start, work.steps, run.turnId, run.start, ...run.seqs].join(',') : 'Off';
    }
  };
})`));

const bit = value => Number(Boolean(value));
function labelKind(key) {
  const label = key.split('.').at(-1);
  return label === 'opChecking' ? 'Checking' : label[0].toUpperCase() + label.slice(1);
}

function judge([kind, arg, start]) {
  const oracle = makeOracle();
  if (kind === 'D' || kind === 'N') {
    return [[kind + '\t' + Buffer.from(arg).toString('hex'),
      labelKind(oracle.label(kind, arg))]];
  }
  if (kind === 'L') {
    const label = oracle.scopedLabel(arg);
    return [[['L', Buffer.from(arg?.op ?? '').toString('hex'), bit(arg?.sessionId === 'owner')].join('\t'),
      label === undefined ? 'None' : 'Some(' + labelKind(label) + ')']];
  }
  if (kind === 'C') {
    const clock = oracle.clock(arg, start).split(' · ')[1];
    const [key, numbers] = clock.split(':');
    return [['C\t' + arg + '\t' + start, (key.endsWith('nowMinutes') ? 'M,' : 'S,') + numbers]];
  }

  assert.equal(kind, 'W');
  return arg.map(facts => {
    const tab = { id: 'tab', ...facts.tab };
    const session = tab.ownerSessionId ?? tab.sharedSessionId;
    const startMs = facts.turn ? Date.parse(facts.turn.dispatchedAt ?? facts.turn.createdAt) : NaN;
    const fields = [bit(session), bit(tab.handoff), bit(tab.userTurn), bit(tab.takeover),
      bit(tab.agentActive), bit(facts.turn), bit(facts.status === 'running'),
      facts.turn?.id ?? '', Number.isFinite(startMs) ? startMs : '-', facts.nowMs];
    fields.push(...(tab.agentOp ? [
      bit(tab.agentOp.sessionId === session), tab.agentOp.at, tab.agentOp.seq, tab.agentOp.step ?? '-'
    ] : ['-', 0, 0, '-']));
    fields.push(...(tab.agentNow ? [
      bit(tab.agentNow.sessionId === session), tab.agentNow.step ?? '-'
    ] : ['-', '-']));
    return [['W', ...fields].join('\t'), oracle.work(tab, facts)];
  });
}
for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(JSON.stringify(judge(item)));
