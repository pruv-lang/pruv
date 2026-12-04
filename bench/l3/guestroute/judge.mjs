// LMAP-CL output judge (LMAP-O form). Usage: node judge.mjs <lair copy dir> <cases.json> <ports.txt>
// run.py's lair copy `lair.ts` is src/desktop/guest-events.ts at cabeafa5, the whole file (37 lines) as written,
// asserted line by line, plus one appended line that exports the two constant sets; its only import is `import type`,
// which type stripping drops, so no Electron / node module is loaded.
// For every case (a channel and one of the ARGS lists) the judge drives the Lair closure from
// createGuestEventHandler and the rebuilt host below (which calls the deps from the port's route code and permission
// flag, as src/desktop/remote-connect.ts:401 would) with fake deps that log their calls, and prints per case
//   <lair log>\t<hand host log>\t<pruv host log>\t<lair permission-first 0/1>
// ports.txt has one line per case: `<hand route> <hand perm> <pruv route> <pruv perm>`.
// The last output line is `T <FORWARD_TO_WINDOW hex list> <REMOTE_LIBRARY_EVENTS hex list>` (comma separated, in
// insertion order), compared by run.py with the port's count / at fns.
// There are no known differences: the TS compares whole strings, the port compares UTF-8 bytes; the case texts are
// valid Unicode, so the two agree.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath, portsPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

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
  };
  return { log, deps };
}

// The rebuilt host: the deps calls of guest-events.ts:22-35 driven by the port's route code; the `args[0]` cast and
// `Number(args[0]) || 0` stay here on the host.
function hostHandler(deps, route, permissionFirst) {
  return (channel, args) => {
    switch (route) {
      case 0: return;
      case 1: deps.attention(args[0]); return;
      case 2: deps.attentionCount(Number(args[0]) || 0); return;
      case 3: deps.speechChanged(); return;
      case 4: deps.appCommand(args[0]); return;
      case 5:
        if (permissionFirst) deps.permissionChanged();
        deps.toTarget('lair:remote-event', [channel, args[0]]);
        return;
      case 6: deps.toTarget('lair:remote-event', [channel, args[0]]); return;
      case 7: deps.toTarget(channel, args); return;
      default: throw new Error('bad route ' + route);
    }
  };
}

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const show = log => JSON.stringify(log);

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
const ports = readFileSync(portsPath, 'utf8').split('\n').filter(Boolean).map(l => l.split(' ').map(Number));
if (ports.length !== cases.length) throw new Error(`ports ${ports.length} != cases ${cases.length}`);
const out = [];
cases.forEach(([h, ai], k) => {
  const channel = unhex(h);
  const args = ARGS[ai];
  const lairRec = recorder();
  m.createGuestEventHandler(lairRec.deps)(channel, args);
  const [hr, hp, pr, pp] = ports[k];
  const handRec = recorder();
  hostHandler(handRec.deps, hr, hp === 1)(channel, args);
  const pruvRec = recorder();
  hostHandler(pruvRec.deps, pr, pp === 1)(channel, args);
  const perm = lairRec.log.some(c => c[0] === 'permissionChanged') ? 1 : 0;
  out.push(`${show(lairRec.log)}\t${show(handRec.log)}\t${show(pruvRec.log)}\t${perm}`);
});
out.push(`T ${[...m.FORWARD_TO_WINDOW].map(hex).join(',')} ${[...m.REMOTE_LIBRARY_EVENTS].map(hex).join(',')}`);
process.stdout.write(out.join('\n') + '\n');
