// LMAP-BW output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds (all asserted against the Lair checkout at e148099a, README "Pieces"):
//   blocks.ts   src/web/share.ts lines 17-22 (`el`) and 90-151 (`renderMarkdown`) as written, after a fake `document`
//               and an `appendInline` stand-in that records its text on the node
//   inline.ts   lines 17-22 and 77-88 (`appendInline`) as written, after a fake `document`
//   b64.ts      lines 30-43 (`base64urlToBytes`, `base64ToBytes`) as written
//   spec.*      KD-1: `\s` and `trim()` are ASCII 9..13 and 32
// The kd column: KD1 when lair and spec differ, '-' otherwise. The port is judged against spec.
// Encodings (harness.rs prints the same): a token list is `k` + the hex of each token's UTF-8 bytes joined by ',' ('-'
// when empty); a decode is `1|<hex bytes>` ('-' when empty) or `0|-` when it throws.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [];
for (const p of ['', 'spec.']) mods.push({ blocks: await load(p + 'blocks.ts'), inline: await load(p + 'inline.ts'), b64: await load(p + 'b64.ts') });

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const lst = v => (v.length ? v.map(s => 'k' + (s === '' ? '' : Buffer.from(s, 'utf8').toString('hex'))).join(',') : '-');

// renderMarkdown's tree as the port's tokens
function blockTokens(root) {
  return root.children.map(n => {
    if (n.tag === 'p') return 'P' + n.inline;
    if (n.tag === 'h2' || n.tag === 'h3' || n.tag === 'h4') return 'H' + n.tag[1] + n.inline;
    if (n.tag === 'ul' || n.tag === 'ol') return (n.tag === 'ol' ? 'O' : 'U') + n.children.map(li => '\n' + li.inline).join('');
    if (n.tag === 'pre' && n.children.length === 0) return 'T' + n.textContent;
    if (n.tag === 'pre') {
      const lang = n.children.length === 2 ? n.children[0].textContent : '';
      return 'C' + lang + '\n' + n.children[n.children.length - 1].textContent;
    }
    throw new Error('node ' + n.tag);
  });
}

// appendInline's children as the port's tokens
function inlineTokens(parent) {
  return parent.children.map(n => (n.tag === '#text' ? 't' : n.tag === 'code' ? 'c' : 's') + n.textContent);
}

function one(m, c) {
  const t = unhex(c.text);
  switch (c.p) {
    case 'B': return lst(blockTokens(m.blocks.judgeBlocks(t)));
    case 'I': return lst(inlineTokens(m.inline.judgeInline(t)));
    case 'U': case 'S': {
      try {
        const b = c.p === 'U' ? m.b64.judgeUrl(t) : m.b64.judgePlain(t);
        return '1|' + (b.length ? Buffer.from(b).toString('hex') : '-');
      } catch (e) {
        if (e?.name !== 'InvalidCharacterError') throw e;
        return '0|-';
      }
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => {
  const raw = mods.map(m => one(m, c));
  return `${raw[0]}\t${raw[1]}\t${raw[0] !== raw[1] ? 'KD1' : '-'}`;
});
process.stdout.write(lines.join('\n') + '\n');
