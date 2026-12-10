// LMAP-ACV output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds gitremote.ts (reasonText, GhKind, classify, parseRemoteUrl, NAME_PART, repoParts, stripUserInfo,
// QUOTE_HEAD, branchSlug: the ranges of src/backend/github.ts, src/backend/github-events.ts, src/backend/git-changes.ts and
// src/backend/worktrees.ts at dc75b4738, cut by line number and checked by sha256, plus a `wire` stub) and
// spec_gitremote.ts, the same with the README KD spots edited (ASCII trim / \s / toLowerCase, no lone surrogate after the
// 300 cut, no NFKD). Node strips the types.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('gitremote.ts');
const spec = await load('spec_gitremote.ts');

const hex = h => Buffer.from(h.slice(1), 'hex').toString('utf8');
const tx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const opt = r => (r === undefined || r === null ? '-' : tx(r));
const opts = (r, keys) => keys.map(k => opt(r?.[k])).join(',');
const KIND = { missing: 0, old: 1, 'no-access': 2, 'logged-out': 3, 'rate-limit': 4, other: 5 };

function run(m, c) {
  const t = hex(c.v);
  switch (c.p) {
    case 'R': return tx(m.reasonText(t));
    case 'C': { const r = m.classify(t); return `${KIND[r.kind]},${tx(r.reason)}`; }
    case 'P': return opts(m.parseRemoteUrl(t), ['host', 'owner', 'repo']);
    case 'E': return opts(m.repoParts(t), ['host', 'owner', 'name']);
    case 'S': return tx(m.stripUserInfo(t));
    case 'B': return tx(m.branchSlug(t));
  }
  throw new Error(`bad case ${c.p}`);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}`).join('\n') + '\n');
