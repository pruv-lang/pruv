import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// The wrapper supplies Electron-free host facts. The selected function bodies
// are the pinned Lair lines: run.py checks each range by number and hash and
// writes them to the JSON file read here.
const [linesPath, casesPath] = process.argv.slice(2);
const lines = JSON.parse(readFileSync(linesPath, 'utf8'));
const range = (a, b = a) => lines[a + ':' + b].join('\n');
const make = new Function('return ' + stripTypeScriptTypes(`(function (input) {
  const {wait, now, deadline, received, total} = input;
  const RT = { dlProgress: 'Progress', dlDone: 'Done', dlFailed: 'Failed',
    dlCancelled: 'Cancelled', dlLimit: 'Limit', dlNone: 'Empty', dlStillRunning: 'StillRunning' };
  type AgentDownload = any;
  type BrowserCall = any;
  type BrowserResult = any;
  type AgentDownloadContext = any;
  type BrowserOutcome = any;
  const engineText = key => key;
  const formatBytes = n => String(n);
  const requestKeyOf = call => call.key;
  const result = (_, __, body) => body;
  const t = key => key;
  let ticks = 0;
  const Date = { now: () => ticks++ === 0 ? deadline - wait * 1000 : now };
  const agentDls = new Map();
  const running = new Map();
  const retiredLists = new Set();
  ${range(17, 19)}
  ${range(94)}
  ${range(113, 126)}
  function countRefused(list) {
    const entry = { state: 'progress' };
    list.push(entry);
    const total = () => undefined;
    let refused = false;
    const refuse = () => { refused = true; };
    function checkStart() {
    ${range(157, 160)}
    }
    checkStart();
    return refused;
  }
  const entry = { received };
  const list = [{ state: 'done', received: total }];
  ${range(178)}
  ${range(210, 212)}
  ${range(214, 215)}
  ${range(217, 230)}
  return {agentDls, retiredLists, running, requestBytes, dropRetiredLists,
    retireLists, anyRunning, downloadState, downloadsForAgent, overLimit,
    countRefused,
    limits: [DL_FILE_MAX, DL_REQUEST_MAX, DL_REQUEST_FILES]};
})`))();
const STATES = ['progress', 'done', 'failed', 'cancelled', 'limit'];
const observed = state => ({state: STATES[state], name: 'file', shown: 'file', received: 0});
const bit = Number;
const positions = xs => '[' + xs.join(',') + ']';

async function judge({op, args}) {
  const [a, b, c, d] = args;
  const oracle = make({
    wait: op === 'W' ? a : 0, now: b, deadline: c,
    received: op === 'O' ? a : 0, total: op === 'O' ? b : 0,
  });
  switch (op) {
    case 'L': return oracle.limits.join(' ');
    case 'O': return bit(oracle.overLimit());
    case 'B': return oracle.requestBytes(a.map(([state, received, total]) =>
      ({state: STATES[state], received, total})));
    case 'C': return bit(oracle.countRefused(a.map(observed)));
    case 'A':
      a.forEach((state, i) => { if (state !== null) oracle.running.set(String(i), observed(state)); });
      return bit(oracle.anyRunning(a.map((_, i) => String(i))));
    case 'D':
    case 'R': {
      const lists = a;
      const seen = new Set();
      lists.forEach(([retired, matches, states], i) => {
        if (states !== null) oracle.agentDls.set(String(i), states.map(observed));
        if (retired) oracle.retiredLists.add(String(i));
      });
      if (op === 'D') {
        oracle.dropRetiredLists();
        return positions(lists.flatMap(([retired], i) =>
          retired && !oracle.retiredLists.has(String(i)) ? [i] : []));
      }
      oracle.retireLists(key => {
        if (!lists[Number(key)][1]) return false;
        seen.add(Number(key));
        return true;
      });
      return positions([...seen]);
    }
    case 'd':
      if (a) oracle.retiredLists.add('0');
      if (b) oracle.agentDls.set('0', [observed(0)]);
      oracle.dropRetiredLists();
      return bit(a && !oracle.retiredLists.has('0'));
    case 'r': {
      if (a) oracle.agentDls.set('0', [observed(0)]);
      let selected = false;
      oracle.retireLists(() => (selected = b));
      return bit(selected);
    }
    case 'S': {
      const entry = {...observed(a), total: b ? 2 : undefined, path: c ? '/file' : ''};
      oracle.agentDls.set('k', [entry]);
      const [line] = (await oracle.downloadsForAgent({key: 'k'}, {}, 0)).split('\n');
      const [, state, size, path] = line.split(' · ');
      if (state !== oracle.downloadState(entry.state)) throw new Error(line);
      return state + (size.includes('/') ? 'WithTotal' : path ? 'WithPath' : '');
    }
    case 'F': {
      oracle.agentDls.set('k', a ? [] : [observed(b ? 0 : 1)]);
      const lines = (await oracle.downloadsForAgent({key: 'k'}, {}, 0)).split('\n');
      return a ? lines[0] : lines.length > 1 ? lines.at(-1) : 'End';
    }
    case 'W': {
      oracle.agentDls.set('k', [observed(d ? 0 : 1)]);
      let slept = false;
      await oracle.downloadsForAgent({key: 'k'}, {sleep: async () => {
        slept = true;
        oracle.agentDls.delete('k');
      }}, a);
      return bit(slept);
    }
    default: throw new Error(op);
  }
}
for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  console.log(await judge(item));
}
