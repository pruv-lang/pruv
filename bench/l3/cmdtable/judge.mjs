// LMAP-DG output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// run.py's lair copy holds commands.ts: src/shared/commands.ts at 125f84be as written, except line 5 (the
// `CAPTURE_DEFAULT_KEYS` import from './keybindings', an extensionless path Node cannot load) is replaced by a stub
// object; it only feeds two bind key lists, which are not ported. Line 4 is a type-only import, stripped by Node.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), a bool 0 / 1, an
// index list is the table indices joined by ',' ('-' when empty).
// Codes: group = index in COMMAND_GROUP_ORDER, runs screen 0 / main 1, target window 0 / data 1, ai = index in the
// ScreenCommandAi union order (app-action-wire.ts), menu mode local 0 / remote 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const cmd = await import(pathToFileURL(join(lair, 'commands.ts')).href);
const { COMMAND_TABLE, COMMAND_GROUP_ORDER, COMMAND_INFO, APP_COMMANDS, MAIN_COMMANDS, menuCommandIds } = cmd;

const AI = ['view', 'setting', 'read', 'change', 'closed'];
const RUNS = ['screen', 'main'];
const TARGET = ['window', 'data'];
const MODES = ['local', 'remote'];

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const code = (list, v) => { const k = list.indexOf(v); if (k < 0) throw new Error('unknown code ' + v); return k; };
const idx = id => { const k = COMMAND_TABLE.findIndex(item => item.id === id); if (k < 0) throw new Error('no id ' + id); return k; };
const ids = list => (list.length === 0 ? '-' : list.map(idx).join(','));

// the COMMAND_INFO lookup as its callers guard it (Object.hasOwn; the intent): the table index, -1 when not an own key.
// KD-1 counts the names where `id in COMMAND_INFO` (shortcuts.ts:381) disagrees (inherited keys); printed on stderr.
let kd1 = 0;
function index(name) {
  const own = Object.hasOwn(COMMAND_INFO, name);
  if ((name in COMMAND_INFO) !== own) kd1++;
  if (!own) return -1;
  const k = idx(name);
  if (COMMAND_INFO[name] !== COMMAND_TABLE[k]) throw new Error('COMMAND_INFO entry is not the table row for ' + name);
  return k;
}

function one(c) {
  switch (c.p) {
    case 'N': return String(COMMAND_TABLE.length);
    case 'G': return COMMAND_GROUP_ORDER.map(g => `${code(COMMAND_GROUP_ORDER, g)}:${hx(g)}`).join(',');
    case 'T': {
      const r = COMMAND_TABLE[c.i];
      return [hx(r.id), code(COMMAND_GROUP_ORDER, r.group), code(RUNS, r.runs), code(TARGET, r.target), r.web ? 1 : 0,
        code(AI, r.ai), r.keyOwner === 'renderer' ? 1 : 0, r.menuLabel !== undefined ? 1 : 0, r.guestHidden === true ? 1 : 0]
        .join('|');
    }
    case 'I': return String(index(unhex(c.name)));
    case 'A': return ids(c.runs === 0 ? APP_COMMANDS : MAIN_COMMANDS);
    case 'M': return ids([...menuCommandIds(MODES[c.mode])]);
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(one).join('\n') + '\n');
process.stderr.write(`KD-1 inherited-key names where \`in\` and Object.hasOwn disagree: ${kd1}\n`);
