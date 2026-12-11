// LMAP-Z output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds blocks.ts: src/logic/reply-blocks.ts at dc75b4738 with its three import lines swapped for the
// source lines they import (shared/reply-blocks.ts NEXT_DELIM / REPORT_DELIM / MEMORY_DELIM / REPORT_HEADINGS and
// shared/common-memory.ts CANDIDATE_LINE / hasCandidatePrefix; every range checked by number and sha256), so no other module is loaded; and spec.ts,
// which is blocks.ts with the port rules (KD-1 ASCII `\s` / trim / trimEnd, KD-2 a 200-unit cut before a split pair).
// Node strips the types and runs the lines as written. Texts are hex UTF-8.
// Lines: V = visibleReply(t, s), D = visibleReply(t), S = `B<body> S<items> R<- | verified/unverified/remaining> M<items>`
// with items as comma-joined hex.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('blocks.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const list = v => (v ?? []).map(hx).join(',');

function one(m, c) {
  const t = unhex(c.t);
  switch (c.p) {
    case 'V': return hx(m.visibleReply(t, c.s === 1));
    case 'D': return hx(m.visibleReply(t));
    case 'S': {
      const r = m.splitReply(t);
      const rep = r.report ? `R${list(r.report.verified)}/${list(r.report.unverified)}/${list(r.report.remaining)}` : 'R-';
      return `B${hx(r.body)} S${list(r.suggestions)} ${rep} M${list(r.memory)}`;
    }
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
