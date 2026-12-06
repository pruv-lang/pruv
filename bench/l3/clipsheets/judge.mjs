// LMAP-NU output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts (identical: no known difference rows change this module): a host prelude
// (posix join / dirname, fake stat / fs / worker, armIdle), then the exact source lines of src/backend/clip-sheets.ts
// (exists, sheetsOf, sheetAttachments), each range asserted by hash at the pinned Lair commit. Node strips the types and
// runs the lines as written. Case form (harness.rs `case!`):
//   P <items> <fails>  items `-` or `,`-joined: `p` a plain attachment, `s<clip hex or ->.<ms>.<card>.<ai>` a scene frame
//                      (attachment i is named a<i>); fails `-` or `,`-joined clip hexes whose sheets fail to render
// Output: the result list as `,`-joined `P<name>` or `S<n>[<number>:<name>+..]c=<dig clip>;d=<duration>;v=<video>;i=<card>;a=<ai>`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig).
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}

async function one(m, c) {
  const fails = new Set(c.fails === '-' ? [] : c.fails.split(',').map(unhex));
  const clipOf = new Map();
  const atts = c.items === '-' ? [] : c.items.split(',').map((tok, i) => {
    const base = { id: 'id' + i, name: 'a' + i, path: `/x/${i}/f${i}.jpg`, mode: 'copy', size: 1, createdAt: 'c' };
    if (tok === 'p') return base;
    const [clip, ms, card, ai] = tok.slice(1).split('.');
    clipOf.set(base.path, unhex(clip));
    return { ...base, ...(ai === '1' ? { origin: 'ai' } : {}),
      scene: { clipId: unhex(clip), ms: Number(ms), kind: 'k' + (i % 3), durationMs: i + 1000, video: 'v' + i, ...(card === '1' ? { cardId: 'card' + i } : {}) } };
  });
  m.hooks.fail = path => fails.has(clipOf.get(path));
  const r = await m.sheetAttachments(atts);
  return r.map(a => {
    if (!a.sheet) return 'P' + a.name;
    const n = /^clip-sheet-(\d+)\.jpg$/.exec(a.name)[1];
    const cells = a.sheet.cells.map(x => `${x.number}:${x.name}`).join('+');
    return `S${n}[${cells}]c=${dig(a.sheet.clipId)};d=${a.sheet.durationMs};v=${a.sheet.video ?? '-'};i=${a.sheet.cardId ?? '-'};a=${a.origin === 'ai' ? 1 : 0}`;
  }).join(',') || '-';
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${await one(ts, c)}\t${await one(spec, c)}\n`);
process.stdout.write(out.join(''));
