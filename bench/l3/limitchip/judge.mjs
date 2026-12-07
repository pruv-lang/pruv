import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {runInNewContext} from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(copy + '/' + path, 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, path + ':' + (first + offset)));
  }
}
const renderer = path => pin['src/renderer/' + path + '.ts'];
const block = (file, range) => file[range].join('\n').replace(/^export /gm, '');
const limits = renderer('limits-view');
const bar = renderer('status-bar');
const now = 1700000000000;
const oracle = runInNewContext(stripTypeScriptTypes(`(function () {
  const app = {};
  const panesText = key => key.split('.').at(-1);
  const ENGINE_LABELS = {demo: 'Demo'};
  const wireLocal = (_, text) => text;
  const creditsAvailable = () => false;
  const windowLabel = () => 'window';
  const windowText = () => '';
  const whenLabel = () => '';
  const tokenLabel = n => String(n);
  const engineIdOf = id => id;
  const focusedPane = () => ({});
  const paneSession = () => app.session;
  const effectiveAutoCompact = session => session.limit;
  const infoOf = () => ({capabilities: {compaction: app.canCompact}});
  ${block(pin['src/shared/context-limits.ts'], '4:4')}
  ${['15:16', '41:45', '59:73'].map(r => block(limits, r)).join('\n')}
  ${['75:75', '115:133', '140:168', '171:229', '290:297', '309:320', '339:380']
    .map(r => block(bar, r)).join('\n')}
  return {
    limitLevel, topWindow, acctView, accountLineBase, chipView, baseStatus,
    rows(sessions) { app.snapshot = {sessions}; return computeRunningRows(); },
    context(tokens, limit, canCompact) {
      app.session = {id: 'ctx', engine: 'demo', limit, turns: [{context: {tokens, max: 300000}}]};
      app.snapshot = {sessions: []};
      app.canCompact = canCompact;
      return contextView(true);
    }
  };
})()`), {Date: class extends Date { static now() { return now; } }});

const levels = {ok: 'Normal', warn: 'Warn', danger: 'Danger'};
const empty = {'': 'Present', checking: 'Checking', failed: 'Failed', unknown: 'Unknown', extra: 'Extra'};
const status = {'': 'Inactive', stopping: 'Stopping', summarizing: 'Summarizing',
  compacting: 'Compacting', replying: 'Replying', asking: 'Asking', approval: 'Approval'};
const next = {nextCap: 'Cap', nextOff: 'Off', nextOver: 'Over',
  nextOverNoCompact: 'OverNoCompact', nextOk: 'Normal'};

const windows = items => items.map(([pct, passed, scoped], index) => ({
  id: ['five_hour', 'seven_day', 'primary', 'secondary'][index % 4],
  index, usedPercent: pct,
  scope: scoped ? 'model' : '',
  resetsAt: passed ? new Date(now).toISOString() : new Date(now + 1).toISOString(),
  checkedAt: new Date(now).toISOString(),
}));

function judge({op, args}) {
  switch (op) {
    case 'level': {
      const actual = levels[oracle.limitLevel(args[0])];
      assert.equal(actual, levels[oracle.limitLevel(Math.floor(args[0]))]);
      return [actual, actual];
    }
    case 'chip': {
      const [items, base, checking, error, limited, secondary] = args;
      const account = secondary === null ? [] : [{available: true, limits: {
        windows: windows(secondary[0]), error: secondary[1] ? 'failed' : undefined,
      }}];
      const view = oracle.chipView('demo', {available: base, state: limited ? 'usage-limit' : 'ready',
        limits: {windows: windows(items), checking, error: error ? 'failed' : undefined},
        accounts: account}, true);
      const shown = base ? items.filter(([, , scoped]) => !scoped) : [];
      const kind = shown.length ? 'Present' : !base ? 'Extra' :
        checking ? 'Checking' : error ? 'Failed' : 'Unknown';
      assert.equal(empty[view.empty], kind);
      const max = Math.max(0, ...shown.filter(([, passed]) => !passed).map(([pct]) => pct));
      return [kind + ':' + levels[view.worst], kind + ':' + levels[oracle.limitLevel(max)]];
    }
    case 'top': {
      const pick = String(oracle.topWindow({windows: windows(args[0])})?.index ?? '-');
      return [pick, pick];
    }
    case 'acct': {
      const [login, required, available, items, checking, error] = args;
      const view = {name: 'Account', login: login === 'absent' ? undefined : {state: login},
        state: required ? 'login-required' : 'ready', available,
        limits: {windows: windows(items), checking, error: error ? 'failed' : undefined}};
      const slot = oracle.acctView(view, true);
      const detail = oracle.accountLineBase(view, true);
      const short = {login: 'Login', needLogin: 'NeedLogin', checking: 'Checking',
        failed: 'Failed', noValue: 'NoValue'};
      const code = slot.win ? (slot.win.pct === null ? 'EmptyWindows' :
        'Window(' + levels[slot.win.level] + ')') : short[slot.code];
      const detailKeys = {Login: 'acctLogin', NeedLogin: 'acctNeedLogin', Checking: 'acctChecking',
        Failed: 'acctCheckFailed', EmptyWindows: 'acctReset', NoValue: 'acctNoValue'};
      if (slot.win?.pct != null) {
        if (error) assert.equal(detail, 'acctRecheckFailed');
        else assert.match(detail, /^Account · /);
      } else assert.equal(detail, detailKeys[code]);
      return [code, code];
    }
    case 'rows': {
      const sessions = args[0].map(([id, ms, status, summarizing, compacting, delegating]) =>
        ({id, updatedAt: new Date(ms).toISOString(), status, summarizing, compacting, delegating}));
      const result = oracle.rows(sessions).map(row => row.id + ':' + Date.parse(row.at) + ':true').join(',');
      return [result, result];
    }
    case 'status': {
      const [state, summarizing, compacting, asking] = args;
      const result = status[oracle.baseStatus({status: state, summarizing, compacting, asking})];
      return [result, result];
    }
    case 'context': {
      const view = oracle.context(...args);
      const result = [view.warn, view.danger, next[view.next]].join(':');
      return [result, result];
    }
    default: throw new Error(op);
  }
}
for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const result = judge(item);
  assert(result.every(value => typeof value === 'string'));
  console.log(JSON.stringify(result));
}
