// LMAP-P output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds launch.ts: the exact source lines of the three flag constants of shared/cli-door.ts and of
// `LaunchPurpose`, `classifyLaunch`, `dataDirArgument`, `VALUE_FLAGS`, `withoutValueFlag`, `withoutStandaloneFlag` and
// `hasStandaloneFlag` of desktop/single-instance.ts at 657ef63e (asserted line by line), plus one export line. Node
// strips the types and runs them as written. The spec column is the TS column except for `classifyLaunch`, where a link
// is blank by the ASCII white space rule (KD-1 in README.md: `trim()` also strips Unicode spaces).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { classifyLaunch, dataDirArgument, withoutValueFlag, withoutStandaloneFlag, hasStandaloneFlag } =
  await import(pathToFileURL(join(lair, 'launch.ts')).href);

const unhex = w => Buffer.from(w.slice(1), 'hex').toString('utf8');
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const opt = v => v === undefined || v === null ? 'N' : 'S' + hex(v);
const words = list => `${list.length}:${list.map(hex).join(',')}`;
const PURPOSE = { 'link': 0, 'cli-start': 1, 'quit': 2, 'backup': 3, 'normal': 4 };
const launch = l => [PURPOSE[l.purpose], l.quit ? 1 : 0, opt(l.link), opt(l.backup), opt(l.dataArgument), opt(l.explicitRoot)].join(' ');

// KD-1 spec: a link is blank when every byte is ASCII white space (9..13, 32).
const asciiBlank = s => [...Buffer.from(s, 'utf8')].every(b => b === 32 || (b >= 9 && b <= 13));
function specLaunch(argv) {
  const l = classifyLaunch(argv);
  const marker = argv.indexOf('--lair-link');
  if (marker < 0) return l;
  const separator = argv.indexOf('--', marker + 1);
  const link = separator >= 0 ? argv[separator + 1] : undefined;
  const usable = link !== undefined && !asciiBlank(link) ? link : null;
  return { ...l, purpose: usable === null ? 'normal' : 'link', link: usable };
}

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
  else if (w[0] === 'L') { t = launch(classifyLaunch(argv)); s = launch(specLaunch(argv)); }
  else throw new Error(`bad case ${line}`);
  lines.push(`${t}|${s ?? t}`);
}
process.stdout.write(lines.join('\n') + '\n');
