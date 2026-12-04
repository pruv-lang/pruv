// LMAP-CH output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// run.py's lair copy holds (asserted against the Lair checkout at cabeafa5, README "Pieces"):
//   remote-channels.ts  src/shared/remote-channels.ts whole, as written (Node strips the types)
//   host-admin.ts       src/shared/host-admin.ts whole, as written
//   gate.ts             src/host/request-gate.ts line 98 (`kindOfAction`) and line 203 (the remote:host-admin gate
//                       entry) as written, inside a one-entry table, with an import of host-admin.ts
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), a bool 0 / 1, a text
// list is its items' hex joined by ','.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const rc = await load('remote-channels.ts');
const { HOST_ADMIN_ACTIONS } = await load('host-admin.ts');
const { hostAdminGate } = await load('gate.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));

// the lookups the callers do
const isChannel = name => rc.REMOTE_REQUEST_CHANNELS.includes(name);
const isDoor = name => rc.DOOR_ACTIONS.includes(name);
// request-gate.ts:203 / remote-channels/host-admin.ts:64 (hasOwnProperty) and guest-mode.ts:1212 (Object.hasOwn):
// 0 not an own key, else 1 'view' / 2 'change'
function level(action) {
  const own = Object.prototype.hasOwnProperty.call(HOST_ADMIN_ACTIONS, action);
  if (own !== Object.hasOwn(HOST_ADMIN_ACTIONS, action)) throw new Error('hasOwn disagrees for ' + action);
  const l = own ? (HOST_ADMIN_ACTIONS[action] === 'view' ? 1 : 2) : 0;
  // the gate line itself: 'view' exactly for level 1
  const g = hostAdminGate([{ kind: action }]);
  if ((g === 'view') !== (l === 1)) throw new Error(`gate ${g} vs level ${l} for ${action}`);
  return l;
}

function one(c) {
  switch (c.p) {
    case 'C':
      return [hx(rc.REMOTE_APP_COMMAND_REPLY), rc.REMOTE_REQUEST_CHANNELS.map(hx).join(','),
        rc.REMOTE_REQUEST_CHANNELS.length, rc.DOOR_ACTIONS.map(hx).join(','), rc.DOOR_ACTIONS.length].join('|');
    case 'R': return isChannel(unhex(c.name)) ? '1' : '0';
    case 'D': return isDoor(unhex(c.name)) ? '1' : '0';
    case 'H': return String(level(unhex(c.name)));
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(one).join('\n') + '\n');
