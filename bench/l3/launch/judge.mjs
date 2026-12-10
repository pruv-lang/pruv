// LMAP-P output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds launch.ts: the judged line ranges of the three flag constants of shared/cli-door.ts and of
// `LaunchPurpose`, `classifyLaunch`, `dataDirArgument`, `VALUE_FLAGS`, `withoutValueFlag`, `withoutStandaloneFlag` and
// `hasStandaloneFlag` of desktop/single-instance.ts at Lair dc75b4738 (asserted by number and sha256), plus one export
// line; and spec.ts: the same text with `trim()` stripping only the ASCII white space set 9..13 and 32 (KD-1 in
// README.md: the TS also strips Unicode spaces). Node strips the types and runs both as written.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { classifyLaunch, dataDirArgument, withoutValueFlag, withoutStandaloneFlag, hasStandaloneFlag } =
  await import(pathToFileURL(join(lair, 'launch.ts')).href);
const { classifyLaunch: classifySpec } = await import(pathToFileURL(join(lair, 'spec.ts')).href);

const unhex = w => Buffer.from(w.slice(1), 'hex').toString('utf8');
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const opt = v => v === undefined || v === null ? 'N' : 'S' + hex(v);
const words = list => `${list.length}:${list.map(hex).join(',')}`;
const PURPOSE = { 'link': 0, 'cli-start': 1, 'quit': 2, 'backup': 3, 'normal': 4 };
const launch = l => [PURPOSE[l.purpose], l.quit ? 1 : 0, opt(l.link), opt(l.backup), opt(l.dataArgument), opt(l.explicitRoot)].join(' ');

const lines = [];
for (const line of readFileSync(casesPath, 'utf8').split('\n')) {
  if (line === '') continue;
  const w = line.split(' ');
  const flagged = 'HVS'.includes(w[0]);
  const flag = flagged ? unhex(w[1]) : '';
  const argv = w.slice(flagged ? 2 : 1).map(unhex);
  let t, s;
  if (w[0] === 'D') t = opt(dataDirArgument(argv));
  else if (w[0] === 'H') t = hasStandaloneFlag(argv, flag) ? '1' : '0';
  else if (w[0] === 'V') t = words(withoutValueFlag(argv, flag));
  else if (w[0] === 'S') t = words(withoutStandaloneFlag(argv, flag));
  else if (w[0] === 'L') { t = launch(classifyLaunch(argv)); s = launch(classifySpec(argv)); }
  else throw new Error(`bad case ${line}`);
  lines.push(`${t}|${s ?? t}`);
}
process.stdout.write(lines.join('\n') + '\n');
