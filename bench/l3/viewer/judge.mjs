// LMAP-O / LMAP-ADN output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case.
// run.py's lair copy holds viewer.ts (the judged ranges of terminal/runtime.ts and capture/record-bar.ts at dc75b4738,
// asserted by number and hash, plus one export line) and spec.ts (the same text with the KD-1 edit: exact BigInt
// division in `format`, README.md). Node strips the types and runs both as written. A `bad` case is outside the domain:
// the harness decides it without calling either port.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = name => import(pathToFileURL(join(lair, name)).href);
const { capOf, owed, holds, behind, better, format } = await load('viewer.ts');
const { format: specFormat } = await load('spec.ts');

const KINDS = ['window', 'desktop', 'phone'];
// f: kind, visible, shown, syncing, heldSize, unacked, snapshot, lastInput, attachedAt
const viewer = f => ({ key: 'k', conn: { key: 'c', port: null, remote: f[0] !== 0, shown: f[2] === 1 }, kind: KINDS[f[0]],
  visible: f[1] === 1, unacked: f[5], snapshot: f[6], stale: false, syncing: f[3] === 1, resync: false, held: [], heldSize: f[4],
  overflow: false, want: null, lastInput: f[7], attachedAt: f[8] });

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = [];
for (const c of cases) {
  if (c.bad) {
    lines.push('bad|bad');
  } else if (c.p === 'V') {
    const v = viewer(c.f);
    const t = `${capOf(v)} ${owed(v)} ${holds(v) ? 1 : 0} ${behind(v) ? 1 : 0}`;
    lines.push(`${t}|${t}`);
  } else if (c.p === 'B') {
    const t = better(viewer(c.f.slice(0, 9)), viewer(c.f.slice(9))) ? '1' : '0';
    lines.push(`${t}|${t}`);
  } else {
    lines.push(`${format(c.ms)}|${specFormat(c.ms)}`);
  }
}
process.stdout.write(lines.join('\n') + '\n');
