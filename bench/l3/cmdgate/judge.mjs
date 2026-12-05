import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const load = name => import(pathToFileURL(join(lair, name)).href);
const { COMMAND_TABLE } = await load('commands.ts');
const gates = await load('judge-gates.ts');
const names = await load('judge-labels.ts');
const { ENGINE_IDS, ENGINE_LABELS, RETIRED_ENGINE_IDS, LAIR_ORIGIN } = await load('engines.ts');
const modes = globalThis.cmdgateMode;
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const labels = new Map(ENGINE_IDS.map((id, i) => [ENGINE_LABELS[id], i]));
for (const [i, id] of RETIRED_ENGINE_IDS.entries()) {
  labels.set(JSON.stringify(['engines.retiredName', ENGINE_LABELS[id]]), 10 + i);
}
labels.set('', -2);
labels.set(JSON.stringify(['engines.origin.lair']), -3);
if (!Object.hasOwn(ENGINE_LABELS, 'none') || ENGINE_LABELS.none !== '' || COMMAND_TABLE.length !== 182) {
  throw new Error('unexpected table boundary');
}

const kd = new Set();
function labelCode(value) {
  if (!labels.has(value)) throw new Error('unexpected label ' + String(value));
  return labels.get(value);
}

function one(line) {
  const [op, a, b, c] = line.split(' ');
  switch (op) {
    case 'T': return Buffer.from(COMMAND_TABLE[Number(a)].id).toString('hex') + '|' + a;
    case 'U':
    case 'W': {
      modes.web = b === '1';
      modes.remote = c === '1';
      const id = COMMAND_TABLE[Number(a)].id;
      return Number(op === 'U' ? gates.commandUsableHere(id) : gates.needsWorkspace(id));
    }
    case 'A': {
      modes.web = a === '1';
      modes.remote = b === '1';
      const indices = [];
      COMMAND_TABLE.forEach(({ id }, i) => { if (gates.commandUsableHere(id)) indices.push(i); });
      return indices.join(',') || '-';
    }
    case 'E': {
      const id = unhex(a);
      const value = names.engineDisplayName(id);
      if (value === undefined) return -1;
      if (typeof value !== 'string' && id in Object.prototype && !Object.hasOwn(ENGINE_LABELS, id)) {
        kd.add(id);
        return -1;
      }
      return labelCode(value);
    }
    case 'O': {
      const id = unhex(a);
      const value = names.originName(id);
      if (ENGINE_IDS.includes(id) || RETIRED_ENGINE_IDS.includes(id) || id === LAIR_ORIGIN) {
        return labelCode(value);
      }
      if (value !== id) throw new Error('origin was changed for ' + id);
      return -4;
    }
    case 'B': return Number(names.engineInstallBusy(a === '1' ? {
      install: { action: unhex(b) || undefined, phase: unhex(c) },
    } : undefined));
    default: throw new Error('unknown case ' + op);
  }
}

const cases = readFileSync(casesPath, 'utf8').trimEnd().split('\n');
process.stdout.write(cases.map(one).join('\n') + '\n');
process.stderr.write('KD-1 inherited keys: ' + [...kd].sort().join(', ') + '\n');
