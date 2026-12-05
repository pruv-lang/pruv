import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const oracle = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const states = ['spends', 'clear', 'undecided'];
const repeats = ['once', 'github', 'other'];
const verdict = record => record === undefined ? 0 : record.enabled ? 2 : 1;
const flag = word => word === '1';
const projectPath = '/project';
const connector = { source: 'connector', command: 'fixture' };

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
    return waits > target ? 2 : states.indexOf(result);
  } finally {
    globalThis.setTimeout = setTimeout;
  }
}

async function one(line) {
  const [tag, ...words] = line.split(' ');
  const [hasItem, hasScript, third, fourth, fifth, sixth] = words.map(flag);
  switch (tag) {
    case 'T':
      return [
        oracle.UNDECIDED_POLL_MS, oracle.UNDECIDED_MAX_POLLS,
        oracle.RECOVERY_UNDECIDED_MS, oracle.RECOVERY_UNDECIDED_MAX,
      ].join(',');
    case 'A':
      return verdict(oracle.actionTask(hasItem ? {
        projectPath, repeat: { kind: repeats[Number(words[2])] },
        script: hasScript ? { url: 'fixture' } : undefined,
        paused: fourth, done: fifth, doneReason: sixth ? 'once' : 'other',
      } : undefined));
    case 'I':
      return verdict(oracle.ingestTask(hasItem ? {
        script: { on: hasScript ? connector : undefined }, paused: third, done: fourth,
      } : undefined));
    case 'C':
      return verdict(oracle.connectorSpec(hasItem ? {
        projectPath, paused: fourth, done: fifth,
        script: { on: hasScript ? { ...connector, source: third ? 'connector' : 'webhook' } : undefined },
      } : undefined));
    case 'D': {
      const cwd = Buffer.from(words[1] === '-' ? '' : words[1], 'hex').toString('utf8');
      if (cwd === projectPath) throw new Error('cwd must differ from the project path');
      const on = hasItem ? { ...connector, cwd } : connector;
      const record = oracle.connectorSpec({ projectPath, script: { on } });
      if (record.cwd === projectPath) return 0;
      if (hasItem && record.cwd === cwd) return 1;
      throw new Error('unexpected connector cwd');
    }
    case 'S':
      return settle(states[Number(words[0])], hasScript, BigInt(words[2]));
    case 'R': {
      const id = 'fixture';
      const old = Number(words[1]);
      oracle.recoveryPolls.clear();
      if (old !== 0) oracle.recoveryPolls.set(id, old);
      const wait = oracle.recoveryShouldWait(id, states[Number(words[0])]);
      return [Number(wait), oracle.recoveryPolls.get(id) ?? 0].join(',');
    }
    default:
      throw new Error('unknown case ' + line);
  }
}

for (const line of readFileSync(casesPath, 'utf8').trimEnd().split('\n')) {
  console.log(await one(line));
}
