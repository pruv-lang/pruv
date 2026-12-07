import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/schedules.ts + src/shared/schedules.ts constants, assembled and sha256-checked by
// run.py) under TZ=UTC. Host callees are stubs: localMs (Date.UTC), occurrencesBetween (asserts its arguments and returns
// the case's sorted due list), wire / WireError (key based).
const [source, data] = process.argv.slice(2);
if (process.env.TZ !== 'UTC') throw new Error('run the judge with TZ=UTC');
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

let onceArgs;
let dueList = [];
let expectFrom;
let expectTo;
globalThis.ENGINE_IDS = ['codex', 'claude'];
globalThis.PATH_MAX = 4096;
globalThis.WireError = class WireError extends Error {
  constructor(wireValue) { super('wire'); this.wire = wireValue; }
};
globalThis.wire = (key, args) => ({ key, args });
globalThis.localMs = (year, month, day, hour, minute) => {
  onceArgs = [year, month + 1, day, hour, minute];
  return Date.UTC(year, month, day, hour, minute);
};
globalThis.occurrencesBetween = (_repeat, from, to) => {
  if (from !== expectFrom || to !== expectTo) throw new Error(`occurrencesBetween(${from}, ${to}) expected (${expectFrom}, ${expectTo})`);
  for (let i = 0; i < dueList.length; i++) {
    if (!(dueList[i] > from && dueList[i] <= to)) throw new Error('due outside the asked range');
    if (i && dueList[i] <= dueList[i - 1]) throw new Error('due list is not strictly ascending');
  }
  return dueList;
};

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const optional = value => value === null ? undefined : value;
const keyName = error => {
  if (!(error instanceof WireError)) throw error;
  return error.wire.key.split('.').pop();
};
const REPEAT = {
  repeatShape: 'shape', timeShape: 'timeShape', minuteRange: 'minute', weekday: 'weekday', onceAt: 'onceAt',
  oncePast: 'oncePast', everySeconds: 'seconds',
};
const LOCAL = { localCommandLength: 'commandLength', localCommandOneLine: 'commandOneLine', localTimeout: 'timeout' };
const PRECHECK = {
  precheckInvalid: 'invalid', precheckRepeatOnly: 'repeatOnly', precheckCommandLength: 'commandLength',
  precheckCommandOneLine: 'commandOneLine',
};
const STOP = { stopShape: 'shape', stopRuns: 'runs', stopUntil: 'until', stopWhen: 'when' };
const GITHUB = {
  githubEventRequired: 'eventRequired', baseBranchPrOnly: 'baseBranchPrOnly', baseBranchLength: 'baseBranchLength',
  labelsCount: 'labelsCount', labelLength: 'labelLength', labelsIssueOnly: 'labelsIssueOnly', actorsCount: 'actorsCount',
  actorLogin: 'actorLogin', draftPrOpenedOnly: 'draftPrOpenedOnly', anyoneInvalid: 'anyoneInvalid',
};
const named = (table, run) => {
  try { return run(); } catch (error) {
    const key = keyName(error);
    if (!(key in table)) throw new Error('unmapped error key ' + key);
    return table[key];
  }
};
const KINDS = ['hourly', 'daily', 'weekdays', 'weekly', 'once', 'github', 'every', 'other'];
const REASONS = [undefined, 'once', 'count', 'until', 'condition'];

function evaluate([op, ...args]) {
  switch (op) {
    case 'P': {
      const [due, nextAt, now, prev, boot, last] = args;
      dueList = due;
      expectFrom = Math.max(nextAt, now - 604_800_000) - 1;
      expectTo = now;
      const out = api.pickRun({ repeat: { kind: 'daily', time: '09:00' }, nextAt, now, prevTickAt: optional(prev),
        bootAt: boot, lastTickAt: optional(last) });
      const lines = out.skipped.map(s => `${s.reason} ${s.count ?? 0} ${s.due}`);
      return `${out.run ? `1 ${out.run.due} ${out.run.trigger}` : '0'} ${lines.length}${lines.map(line => ' ' + line).join('')}`;
    }
    case 'U': {
      onceArgs = undefined;
      return api.onceMs(args[0]) === undefined ? '~' : onceArgs.join(' ');
    }
    case 'C': {
      const [kind, object, fields, now] = args;
      const value = object ? { kind: KINDS[kind] === 'other' ? 'zzz' : KINDS[kind] } : (kind % 2 ? 'x' : null);
      if (object) {
        for (const [name, field] of Object.entries(fields)) if (field !== undefined) value[name] = field;
        if (KINDS[kind] === 'github') value.event = 'pr-opened';
      }
      return named(REPEAT, () => api.checkRepeat(value, now).kind === 'github' ? 'github' : 'good');
    }
    case 'L': {
      const [command, timeout] = args;
      const local = { command };
      if (timeout !== undefined) local.timeoutSeconds = timeout;
      return named(LOCAL, () => (api.checkLocalInput({ local, repeat: { kind: 'daily', time: '09:00' }, projectPath: '/p' }, 'n', 0), 'good'));
    }
    case 'K': {
      const [raw, github, command] = args;
      const value = raw === 0 ? null : raw === 1 ? [] : { command };
      const repeat = { kind: github ? 'github' : 'daily' };
      return named(PRECHECK, () => api.checkPrecheck(value, repeat) === undefined ? 'absent' : 'good');
    }
    case 'G': {
      return named(GITHUB, () => (api.checkGithubRepeat(args[0]), 'good'));
    }
    case 'S': {
      if (args[0] !== null && typeof args[0] === 'object' && !Array.isArray(args[0]) && typeof args[0].when === 'string'
        && args[0].when.normalize('NFC') !== args[0].when) throw new Error('when must be NFC-stable');
      return named(STOP, () => api.checkScheduleStop(args[0]) === undefined ? 'empty' : 'good');
    }
    case 'Y': {
      const [has, temporary, terminal, runAs, settings, foreign] = args;
      const session = has ? { temporary, terminal, runAs, settingsAssistant: settings } : undefined;
      return String(Number(api.sameChatUsable(session, foreign)));
    }
    case 'D': {
      const [done, reason, once] = args;
      const out = api.scheduleDoneReason({ done, doneReason: REASONS[reason], repeat: { kind: once ? 'once' : 'daily' } });
      return out ?? 'open';
    }
    case 'N': {
      const [kind, ms, now] = args;
      const until = kind === 0 ? undefined : kind === 1 ? '' : kind === 2 ? 'garbage' : new Date(ms).toISOString();
      return String(Number(api.untilPassed({ stop: until === undefined ? undefined : { until } }, now)));
    }
    case 'T': {
      const runs = args[0].map(([id, live], index) => ({ id, phase: live ? (index % 2 ? 'started' : 'starting') : 'done' }));
      const kept = api.trimRuns(runs);
      return [kept.length, ...kept.map(run => run.id)].join(' ');
    }
    case 'R': {
      const [maxRuns, started] = args;
      return String(Number(api.runsReached({ stop: maxRuns === null ? undefined : { maxRuns },
        startedRuns: started === null ? undefined : started })));
    }
    default: throw new Error('Unknown operation ' + op);
  }
}

for (const { input } of JSON.parse(readFileSync(data, 'utf8'))) {
  console.log(evaluate(input));
}
