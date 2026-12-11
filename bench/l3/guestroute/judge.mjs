// LMAP-CL / XY / ADT output judge (LMAP-O form). Usage: node judge.mjs <lair copy dir> <cases.json> <ports.txt>
// run.py's lair copy (from Lair fc7754176) holds src/desktop/guest-events.ts, the whole file asserted by sha256, with
// the two shared import specifiers given their `.ts` extension and one appended line that exports the three constant
// sets; src/shared/ipc-channels.ts, line 410 only; src/shared/browser-chrome.ts, lines 23-29 only. The other import of
// guest-events.ts is `import type`, which type stripping drops, so no Electron / node module is loaded.
// For every case (a channel and one of the ARGS lists) the judge drives the Lair closure from
// createGuestEventHandler and the rebuilt host below (which calls the deps from the port's route and permission
// flag, as src/desktop/remote-connect.ts would) with fake deps that log their calls, and prints per case
//   <lair log>\t<hand host log>\t<pruv host log>\t<lair permission-first 0/1>
// ports.txt has one line per case: `<hand route> <hand perm> <pruv route> <pruv perm>`.
// The last output line is `T <FORWARD_TO_WINDOW> <REMOTE_LIBRARY_EVENTS> <CHROME_EVENTS>` (hex lists, comma separated,
// in insertion order), compared by run.py with the port's three table fns.
// There are no known differences: the TS compares whole strings, the port compares UTF-8 bytes; the case texts are
// valid Unicode, so the two agree.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath, portsPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'src/desktop/guest-events.ts')).href);

// the argument lists a host sends (run.py picks one per case by index)
const ARGS = [[], [5], ['7'], ['x'], [null], [{ kind: 'done', id: 'a' }], [3, 'two'], [0], [-2.5], [true], [''],
  [[1, 2]], ['  12 '], [{ hostId: 'h', permission: 'run' }]];

function recorder() {
  const log = [];
  const deps = {
    attention: e => log.push(['attention', e]),
    attentionCount: n => log.push(['attentionCount', n]),
    speechChanged: () => log.push(['speechChanged']),
    permissionChanged: () => log.push(['permissionChanged']),
    toTarget: (channel, args) => log.push(['toTarget', channel, args]),
    appCommand: call => log.push(['appCommand', call]),
    themeChanged: () => log.push(['themeChanged']),
  };
  return { log, deps };
}

// The rebuilt host: the deps calls of guest-events.ts:28-42 driven by the port's route; the `args[0]` cast and
// `Number(args[0]) || 0` stay here on the host.
function hostHandler(deps, route, permissionFirst) {
  return (channel, args) => {
    switch (route) {
      case 'none': return;
      case 'attention': deps.attention(args[0]); return;
      case 'attention-count': deps.attentionCount(Number(args[0]) || 0); return;
      case 'speech-status': deps.speechChanged(); return;
      case 'app-command': deps.appCommand(args[0]); return;
      case 'theme-changed': deps.themeChanged(); return;
      case 'remote-event':
        if (permissionFirst) deps.permissionChanged();
        deps.toTarget('lair:remote-event', [channel, args[0]]);
        return;
      case 'remote-library-event': deps.toTarget('lair:remote-event', [channel, args[0]]); return;
      case 'forward-to-window': deps.toTarget(channel, args); return;
      default: throw new Error('bad route ' + route);
    }
  };
}

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const show = log => JSON.stringify(log);

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
const ports = readFileSync(portsPath, 'utf8').split('\n').filter(Boolean).map(l => l.split(' '));
if (ports.length !== cases.length) throw new Error(`ports ${ports.length} != cases ${cases.length}`);
const out = [];
cases.forEach(([h, ai], k) => {
  const channel = unhex(h);
  const args = ARGS[ai];
  const lairRec = recorder();
  m.createGuestEventHandler(lairRec.deps)(channel, args);
  const [hr, hp, pr, pp] = ports[k];
  const handRec = recorder();
  hostHandler(handRec.deps, hr, hp === '1')(channel, args);
  const pruvRec = recorder();
  hostHandler(pruvRec.deps, pr, pp === '1')(channel, args);
  const perm = lairRec.log.some(c => c[0] === 'permissionChanged') ? 1 : 0;
  out.push(`${show(lairRec.log)}\t${show(handRec.log)}\t${show(pruvRec.log)}\t${perm}`);
});
const list = set => [...set].map(hex).join(',');
out.push(`T ${list(m.FORWARD_TO_WINDOW)} ${list(m.REMOTE_LIBRARY_EVENTS)} ${list(m.CHROME_EVENTS)}`);
process.stdout.write(out.join('\n') + '\n');
