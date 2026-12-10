// Runs the pinned Lair sources and prints one expected line per case.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [lair, casesPath] = process.argv.slice(2);
const COMMANDS = 'src/shared/commands.ts';
const COMMANDS_PIN = [349, '833f9eb2861d98553410fe4d822def2b2c46c46f1e7f555cd01d6b288d89c4a5'];
// [file, first line, last line, sha256 prefix of those lines]
const RANGES = [
  ['src/shared/contracts.ts', 466, 466, 'e0b930cae17f9237'],
  ['src/shared/contracts.ts', 469, 469, '5ddf00b557497243'],
  ['src/shared/contracts.ts', 472, 472, '145a234e1e39ef8d'],
  ['src/shared/contracts.ts', 474, 474, 'cc99118926ee9b57'],
  ['src/shared/contracts.ts', 476, 476, '7076b7ef26566281'],
  ['src/logic/engines.ts', 4, 6, 'dfe7d878a877c94f'],
  ['src/renderer/command-handlers.ts', 74, 74, '8caeadd5bc5f2bf9'],
  ['src/renderer/command-handlers.ts', 92, 104, '2a1b3ef9c5a94b0f'],
  ['src/renderer/command-handlers.ts', 111, 118, '3643e6db467be0fc'],
  ['src/renderer/engine-label.ts', 8, 10, '063d92503ebd4be9'],
  ['src/renderer/engine-label.ts', 13, 15, '1b9f1f72e69b1e34'],
  ['src/renderer/engine-label.ts', 18, 20, '0e01c43940b685cd'],
  ['src/renderer/engine-label.ts', 23, 26, '0ac3b668c63235df'],
];

const read = path => readFileSync(join(lair, path), 'utf8');
const digest = text => createHash('sha256').update(text).digest('hex');
function range([path, first, last, pin]) {
  const text = read(path).split('\n').slice(first - 1, last).join('\n') + '\n';
  const got = digest(text).slice(0, 16);
  if (got !== pin) throw new Error(`${path}:${first}-${last} is ${got}, pinned ${pin}`);
  return text;
}

const whole = read(COMMANDS);
if (whole.split('\n').length - 1 !== COMMANDS_PIN[0] || digest(whole) !== COMMANDS_PIN[1]) {
  throw new Error('commands.ts differs from the pin');
}
const commands = whole.split('\n');
// line 5 is the only value import; the key texts are not judged
if (!commands[4].startsWith('import { CAPTURE_DEFAULT_KEYS }')) throw new Error('unexpected import line');
commands[4] = "const CAPTURE_DEFAULT_KEYS = { capture: 'capture-key', record: 'record-key' };";
commands[3] = '';

const source = [commands.join('\n'), ...RANGES.map(range)].join('\n');
const stubs = `
const mode = { web: false, remote: false };
const isWebClient = () => mode.web;
const window = { lair: { remote: { get mode() { return mode.remote ? 'remote' : 'local'; } } } };
// every screen command has a handler; the port takes no handler input
const HANDLERS = new Proxy({}, { get: (_, id) => {
  if (!COMMAND_TABLE.some(item => item.id === id)) throw new Error('handler asked for ' + String(id));
  return true;
} });
const t = (key, params) => JSON.stringify([key, params]);
`;
const names = ['mode', 'COMMAND_TABLE', 'menuCommandIds', 'commandUsableHere', 'needsWorkspace', 'ENGINE_IDS',
  'ENGINE_LABELS', 'RETIRED_ENGINE_IDS', 'LAIR_ORIGIN', 'engineLoginLabel', 'engineDisplayName', 'originName',
  'engineInstallBusy'];
const js = stripTypeScriptTypes(stubs + source).replace(/^export /gm, '');
const m = runInNewContext(js + `\n;({ ${names.join(', ')} })`, {});

if (m.COMMAND_TABLE.length !== 180 || m.RETIRED_ENGINE_IDS.length !== 0 || m.ENGINE_LABELS.none !== '') {
  throw new Error('unexpected table boundary');
}
const index = new Map(m.COMMAND_TABLE.map((item, i) => [item.id, i]));
const byLabel = new Map(m.ENGINE_IDS.map(id => [m.ENGINE_LABELS[id], id]));
const lairName = JSON.stringify(['engines.origin.lair', undefined]);
const inherited = new Set();
const text = word => Buffer.from(word.slice(1), 'hex').toString('utf8');
const list = items => items.join(',') || '-';
function engine(label) {
  if (!byLabel.has(label)) throw new Error('unexpected label ' + String(label));
  return byLabel.get(label);
}

function one(line) {
  const [op, a, b, c] = line.split(' ');
  switch (op) {
    case 'T': {
      const item = m.COMMAND_TABLE[Number(a)];
      return [Buffer.from(item.id).toString('hex'), item.group, item.runs, Number(item.web === true),
        Number(item.guestHidden === true), m.COMMAND_TABLE.length].join(',');
    }
    case 'I': return String(index.get(text(a)));
    case 'U':
      m.mode.web = b === '1';
      m.mode.remote = c === '1';
      return String(Number(m.commandUsableHere(m.COMMAND_TABLE[Number(a)].id)));
    case 'W': return String(Number(m.needsWorkspace(m.COMMAND_TABLE[Number(a)].id)));
    case 'M': return list([...m.menuCommandIds(a === '1' ? 'remote' : 'local')].map(id => index.get(id)));
    case 'A':
      m.mode.web = a === '1';
      m.mode.remote = b === '1';
      return list(m.COMMAND_TABLE.flatMap(({ id }, i) => m.commandUsableHere(id) ? [i] : []));
    case 'E': {
      const id = text(a);
      const value = m.engineDisplayName(id);
      if (value === undefined) return 'undefined';
      // KD-1: an inherited object key is looked up in the label table; the port answers undefined
      if (typeof value !== 'string' && !Object.hasOwn(m.ENGINE_LABELS, id)) {
        inherited.add(id);
        return 'undefined';
      }
      return value === '' ? 'none' : engine(value);
    }
    case 'O': {
      const id = text(a);
      const value = m.originName(id);
      if (value === lairName && id === m.LAIR_ORIGIN) return 'lair';
      if (m.ENGINE_IDS.includes(id)) return engine(value);
      if (value !== id) throw new Error('origin was changed for ' + id);
      return 'verbatim';
    }
    case 'B': return String(Number(m.engineInstallBusy(a === '-' ? undefined
      : { install: { action: a === '1' ? 'update' : 'install', phase: b } })));
    case 'L': {
      const alias = text(a);
      const answers = new Set();
      for (const id of m.ENGINE_IDS) {
        for (const given of alias ? [alias] : ['', undefined]) {
          const value = m.engineLoginLabel(id, given, b === '1');
          const translated = key => value === JSON.stringify([key, { label: m.ENGINE_LABELS[id] }]);
          if (alias && value === alias) answers.add('alias');
          else if (translated('engines.acct2.loginName')) answers.add('local');
          else if (translated('engines.acct2.loginNameRemote')) answers.add('remote');
          else throw new Error('unexpected login label ' + value);
        }
      }
      if (answers.size !== 1) throw new Error('login label differs by engine');
      return [...answers][0];
    }
    default: throw new Error('unknown case ' + op);
  }
}

const cases = readFileSync(casesPath, 'utf8').trimEnd().split('\n');
process.stdout.write(cases.map(one).join('\n') + '\n');
process.stderr.write('KD-1 inherited keys: ' + [...inherited].sort().join(', ') + '\n');
