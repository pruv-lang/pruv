// LMAP-AH output judge. Usage: node judge.mjs <lair copy dir> <cases.json> <scratch dir>
// -> one JSON line [ts answer, spec answer] per case on stdout.
// font-file.ts runs as written (its only import is `import type`, so Node strips it with the types).
// The spec judge for KD-1 is a copy of the same file with the one `.trim()` of readName replaced by an ASCII-only trim
// (9..13 and 32), written to <scratch dir>; the line must be found exactly once.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath, scratch] = process.argv.slice(2);
const srcPath = join(lair, 'src/logic/font-file.ts');
const ts = await import(pathToFileURL(srcPath).href);

const TRIM_LINE = "return (best[16] ?? best[1] ?? '').trim();";
const src = readFileSync(srcPath, 'utf8');
if (src.split(TRIM_LINE).length !== 2) throw new Error('readName trim line not found exactly once');
mkdirSync(scratch, { recursive: true });
const specPath = join(scratch, 'font-file.spec.ts');
writeFileSync(specPath, src.replace(TRIM_LINE, "return (best[16] ?? best[1] ?? '').replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');"));
const spec = await import(pathToFileURL(specPath).href);

const KINDS = ['ttf', 'otf', 'woff2'];
const bytes = h => new Uint8Array(Buffer.from(h, 'hex'));
// A JS string with a lone surrogate encodes as EF BF BD (U+FFFD) in UTF-8, the port's answer by design.
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';

function answer(m, c) {
  if (c.p === 'K') {
    const k = m.sniffFont(bytes(c.b));
    return String(k === null ? -1 : KINDS.indexOf(k));
  }
  if (c.p === 'I') {
    const tables = {};
    if (c.hn) tables.name = bytes(c.name);
    if (c.ho) tables['OS/2'] = bytes(c.os2);
    const info = m.readFontInfo(tables);
    return `${hex(info.family)} ${info.weight} ${info.italic ? 1 : 0}`;
  }
  if (c.p === 'S') {
    const b = bytes(c.b);
    const t = m.sfntTables(b);
    const one = v => (v ? `${v.byteOffset - b.byteOffset}:${v.byteLength}` : '-');
    return `${one(t.name)} ${one(t['OS/2'])}`;
  }
  if (c.p === 'W') {
    const l = m.woff2Layout(bytes(c.b));
    if (l === null) return 'null';
    return [`${l.dataAt} ${l.dataLength} ${l.tables.length}`,
      ...l.tables.map(t => `${t.tag === 'name' ? 0 : 1}:${t.offset}:${t.length}`)].join(' ');
  }
  throw new Error(`bad case ${c.p}`);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) out.push(JSON.stringify([answer(ts, c), answer(spec, c)]));
process.stdout.write(out.join('\n') + '\n');
