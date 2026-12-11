// LMAP-CH / LMAP-XX output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// run.py's lair copy holds (asserted against the Lair checkout at dc75b4738, README "Pieces"):
//   remote-channels.ts  src/shared/remote-channels.ts whole, as written (Node strips the types)
//   host-admin.ts       src/shared/host-admin.ts whole, as written
//   gate.ts             src/host/request-gate.ts line 18 (the import of host-admin.ts, its path edited to the copy),
//                       line 98 (`kindOfAction`) and line 203 (the remote:host-admin gate entry), read from the
//                       pinned file by line number + sha256 (run.py); line 203 sits inside a one-entry table
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), a bool 0 / 1, a text
// list is its items' hex joined by ',', a level 'none' / 'view' / 'change'.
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
// src/host/request-gate.ts:203 / src/host/remote-channels/host-admin.ts:64 (hasOwnProperty) and
// src/desktop/guest-mode.ts:1214 (Object.hasOwn): 'none' not an own key, else the value
function level(action) {
  const own = Object.prototype.hasOwnProperty.call(HOST_ADMIN_ACTIONS, action);
  if (own !== Object.hasOwn(HOST_ADMIN_ACTIONS, action)) throw new Error('hasOwn disagrees for ' + action);
  const l = own ? HOST_ADMIN_ACTIONS[action] : 'none';
  if (!['none', 'view', 'change'].includes(l)) throw new Error('unknown level ' + l);
  // the gate line itself: 'view' exactly for a view action
  const g = hostAdminGate([{ kind: action }]);
  if ((g === 'view') !== (l === 'view')) throw new Error(`gate ${g} vs level ${l} for ${action}`);
  return l;
}

// the port keeps one key table per level: together they are exactly the own keys with their levels
function checkTables(views, changes) {
  const want = v => Object.keys(HOST_ADMIN_ACTIONS).filter(k => HOST_ADMIN_ACTIONS[k] === v);
  for (const [got, v] of [[views, 'view'], [changes, 'change']]) {
    if (JSON.stringify(got) !== JSON.stringify(want(v))) throw new Error(`${v} table ${got} vs Lair ${want(v)}`);
  }
  if (views.length + changes.length !== Object.keys(HOST_ADMIN_ACTIONS).length) throw new Error('key count');
}

function one(c) {
  switch (c.p) {
    case 'C':
      checkTables(c.views, c.changes);
      return [hx(rc.REMOTE_APP_COMMAND_REPLY), rc.REMOTE_REQUEST_CHANNELS.map(hx).join(','),
        rc.REMOTE_REQUEST_CHANNELS.length, rc.DOOR_ACTIONS.map(hx).join(','), rc.DOOR_ACTIONS.length].join('|');
    case 'R': return isChannel(unhex(c.name)) ? '1' : '0';
    case 'D': return isDoor(unhex(c.name)) ? '1' : '0';
    case 'H': return level(unhex(c.name));
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(one).join('\n') + '\n');
