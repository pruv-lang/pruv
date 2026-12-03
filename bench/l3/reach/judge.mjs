// LMAP-N output judge.
//   node judge.mjs <lair copy dir> <cases.json>  -> one expected answer per case on stdout
//   node judge.mjs <lair copy dir> tables        -> {"view": [...], "readMark": [...]} (VIEW_KINDS, READ_MARK_KINDS)
// run.py's lair copy holds shared/request-policy.ts as written and slices.ts: the four functions and the two Set lines
// cut verbatim from their Lair files (the rest of those files pulls Electron, i18n, DOM storage). Node strips the types.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, what] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'slices.ts')).href);

if (what === 'tables') {
  process.stdout.write(JSON.stringify({ view: [...m.VIEW_KINDS], readMark: [...m.READ_MARK_KINDS] }) + '\n');
  process.exit(0);
}

const PREPARED = { sent: 0, waiting: 1, unclear: 2 };
const GROUP = { view: 0, change: 1, 'read-mark': 2, 'pc-look': 3 };
const TUNNEL = ['tailscale', 'cloudflare'];

const lines = [];
for (const c of JSON.parse(readFileSync(what, 'utf8'))) {
  if (c.p === 'T') lines.push(m.transientHttpStatus(c.status) ? '1' : '0');
  else if (c.p === 'U') {
    const settings = { tailscale: { enabled: c.ts }, cloudflare: { enabled: c.cf } };
    lines.push(m.usable(settings, { tailscale: c.tsFailed, cloudflare: c.cfFailed }, TUNNEL[c.tunnel]) ? '1' : '0');
  } else if (c.p === 'P') lines.push(String(PREPARED[m.preparedKind({ state: c.state })]));
  else if (c.p === 'K') lines.push(String(GROUP[m.classifyAppRequestKind(c.kind)]));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(lines.join('\n') + '\n');
