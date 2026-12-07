import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(copy + '/' + path, 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

const lines = pin['src/desktop/remote-routes/cloudflare-run.ts'];
const range = key => lines[key].join('\n');
// The pinned Lair lines run in a fresh context per case. The host pieces they call (the account state, the door
// snapshot, the poll timer, the probes, the log) are fakes that count calls; stopPoll is the host's three lines,
// faked here with a counter so the result names which calls the event makes.
const make = runInNewContext(stripTypeScriptTypes(`(function (facts, start, spy) {
  const TUNNEL_ID = 'cloudflare';
  const POLL_MS = 1000;
  const REQUEST_MS = 1000;
  const metricsPort = 1;
  const lifetime = { signal: undefined };
  const disposed = false;
  const key = 'k';
  let blocked = null;
  let info = start;
  let pollTimer = spy.timer ? { unref() {} } : null;
  let unreachableTries = 7;
  const deps = { changed() { spy.changed++; } };
  const account = { state: () => facts.state };
  const host = { now: () => facts.snapshot };
  const log = () => {};
  const pollOnce = () => {};
  const setInterval = () => { spy.interval++; return { unref() {} }; };
  const readyConnections = () => { spy.read++; return new Promise(() => {}); };
  const runPublicCheck = () => { spy.check++; };
  function stopPoll() { spy.stop++; pollTimer = null; }
  ${range('138:144')}
  ${range('191:195')}
  ${range('202:211')}
  ${range('300:332')}
  return { toRunCode, setInfo, wanted, onTunnelState, info: () => info, blocked: () => blocked, tries: () => unreachableTries };
})`));

const bool = value => String(Number(value));
const text = value => value === null || value === undefined ? '-' : String(value);
const spyOf = timer => ({ changed: 0, interval: 0, read: 0, check: 0, stop: 0, timer });
const showInfo = i => `${i.state} ${i.connections} ${text(i.code)} ${i.publicCheck}`;

function judge({ op, args }) {
  switch (op) {
    case 'C': return text(make({}, null, spyOf(false)).toRunCode(args[0]));
    case 'S': {
      const [a, b] = args;
      const spy = spyOf(false);
      make({}, a, spy).setInfo(b);
      return bool(spy.changed === 0);
    }
    case 'W': {
      const [f] = args;
      const facts = {
        state: { desiredRunning: f.desiredRunning, tunnelId: f.hasTunnel ? 'tid' : null, mode: f.mode, stage: f.stage,
          pending: f.cleanupFailed ? 'dns-cleanup-failed' : null },
        snapshot: f.hasSnapshot ? { doorOn: f.doorOn, enabled: f.enabled, via: f.via ?? undefined, port: f.port } : null,
      };
      const w = make(facts, null, spyOf(false)).wanted();
      return w.run ? `run ${w.port} ${w.mode}` : `stop ${text(w.code)}`;
    }
    case 'T': {
      const [start, state, code, timer] = args;
      const spy = spyOf(timer);
      const oracle = make({}, start, spy);
      oracle.onTunnelState('cloudflare', { state, code: code ?? null, localPort: 0 });
      return [showInfo(oracle.info()), bool(spy.stop > 0), bool(spy.interval > 0), bool(oracle.tries() === 0), bool(spy.read > 0),
        bool(spy.check > 0), bool(oracle.blocked() !== null)].join(' ');
    }
    default: throw new Error(op);
  }
}

for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(judge(item));
