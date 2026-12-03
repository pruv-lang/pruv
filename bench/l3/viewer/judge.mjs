// LMAP-O output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds viewer.ts: the exact source lines of the constants, `capOf`, `owed`, `holds`, `behind` and
// `better` of terminal/runtime.ts and `format` of capture/record-bar.ts at 657ef63e (asserted line by line), plus one
// export line. Node strips the types and runs them as written. The spec column is the TS column except for `format`,
// where it is exact integer math (KD-1 in README.md: float division above 2^43 ms).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { capOf, owed, holds, behind, better, format } = await import(pathToFileURL(join(lair, 'viewer.ts')).href);

const KINDS = ['window', 'desktop', 'phone'];
// f: kind, visible, shown, syncing, heldSize, unacked, snapshot, lastInput, attachedAt
const viewer = f => ({ key: 'k', conn: { key: 'c', port: null, remote: f[0] !== 0, shown: f[2] === 1 }, kind: KINDS[f[0]],
  visible: f[1] === 1, unacked: f[5], snapshot: f[6], stale: false, syncing: f[3] === 1, resync: false, held: [], heldSize: f[4],
  overflow: false, want: null, lastInput: f[7], attachedAt: f[8] });

function specFormat(ms) {
  const s = BigInt(Math.floor(ms)) / 1000n;
  return `${s / 60n}:${String(s % 60n).padStart(2, '0')}`;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = [];
for (const c of cases) {
  if (c.p === 'V') {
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
