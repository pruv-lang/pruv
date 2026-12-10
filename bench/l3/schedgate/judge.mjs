import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const oracle = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const connector = { source: 'connector', command: 'fixture' };
const verdict = record => record === undefined ? 'none' : String(record.enabled);
const flag = word => word === '1';
const projectPath = '/project';
const scripts = {
  noscript: undefined,
  noon: { url: 'fixture' },
  webhook: { url: 'fixture', on: { source: 'webhook' } },
  connector: { url: 'fixture', on: connector },
};
const text = word => Buffer.from(word === '-' ? '' : word, 'hex').toString('utf8');
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';

// `-` is an absent item, else `wake repeat paused done doneReasonOnce`.
function schedule([wake, repeat, paused, done, once]) {
  if (wake === '-') return undefined;
  if (!(wake in scripts)) throw new Error('unknown wake ' + wake);
  return {
    projectPath, script: scripts[wake], repeat: { kind: repeat },
    paused: flag(paused), done: flag(done), doneReason: flag(once) ? 'once' : 'other',
  };
}

async function settle(state, closing, polls) {
  // Beyond the cap the host cannot reach another iteration. The cap
  // exercises the same terminal decisions, including state before closing.
  const cap = BigInt(oracle.UNDECIDED_MAX_POLLS);
  const target = Number(polls > cap ? cap : polls);
  let waits = 0;
  const setTimeout = globalThis.setTimeout;
  globalThis.setTimeout = (resolve, delay) => {
    if (delay !== oracle.UNDECIDED_POLL_MS) throw new Error('unexpected poll delay');
    waits++;
    queueMicrotask(resolve);
  };
  try {
    const result = await oracle.settleScheduleSend(
      () => waits < target ? 'undecided' : waits === target ? state : 'clear',
      () => waits === target && closing,
    );
    return waits > target ? 'poll' : 'done ' + result;
  } finally {
    globalThis.setTimeout = setTimeout;
  }
}

async function one(line) {
  const [tag, ...words] = line.split(' ');
  switch (tag) {
    case 'T':
      return [
        oracle.UNDECIDED_POLL_MS, oracle.UNDECIDED_MAX_POLLS,
        oracle.RECOVERY_UNDECIDED_MS, oracle.RECOVERY_UNDECIDED_MAX,
      ].join(',');
    case 'A':
      return verdict(oracle.actionTask(schedule(words)));
    case 'I':
      return verdict(oracle.ingestTask(schedule(words)));
    case 'C':
      return verdict(oracle.connectorSpec(schedule(words)));
    case 'D': {
      // `absent` is a connector without a cwd; the ports receive it as "".
      const on = words[0] === 'absent' ? connector : { ...connector, cwd: text(words[0]) };
      return hex(oracle.connectorSpec({ projectPath, script: { on } }).cwd);
    }
    case 'S':
      return settle(words[0], flag(words[1]), BigInt(words[2]));
    case 'R': {
      const id = 'fixture';
      oracle.recoveryPolls.clear();
      if (words[1] !== '-') oracle.recoveryPolls.set(id, Number(words[1]));
      const wait = oracle.recoveryShouldWait(id, words[0]);
      const stored = oracle.recoveryPolls.get(id);
      if (wait !== (stored !== undefined)) throw new Error('answer and stored count disagree');
      return wait ? 'some ' + stored : 'none';
    }
    default:
      throw new Error('unknown case ' + line);
  }
}

for (const line of readFileSync(casesPath, 'utf8').trimEnd().split('\n')) {
  console.log(await one(line));
}
