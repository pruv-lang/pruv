// LMAP-DK output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case.
// run.py's lair copy `lair.ts` holds a stub for ../shared/engine-text (marker texts, not Lair lines) and then the exact
// Lair lines (asserted line by line against 125f84be, README "Pieces"): src/backend/clip-notice.ts l4-9 (stamp) and
// l11-58 (types, clipNotice). Node strips the types and runs the lines as written. Cases (harness.rs reads the same):
// `T <ms>` stamp; `A <n>` then per attachment `t clip key dur name video card kind ncells [number ms kind path]*`
// clipNotice (t: f scene frame, s sheet, n neither; texts are `-` for '' else the hex of their UTF-8 bytes; a frame's
// scene.ms is `key`, a sheet's cells carry their own numbers). Results: the hex of the UTF-8 bytes of the text (`-`
// for ''). The spec column is the TS column: KD-1 (fractional ms) and KD-2 ('' clip ids) are host domain, no case
// feeds them (a '' clip field is encoded as an attachment without clipId).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const opt = s => (s === '' ? undefined : s);

function attachments(w) {
  const n = Number(w[1]);
  const out = [];
  let p = 2;
  for (let i = 0; i < n; i++) {
    const [t, clip, key, dur, name, video, card, kind, nc] = w.slice(p, p + 9);
    const cells = [];
    for (let c = 0; c < Number(nc); c++) {
      const b = p + 9 + 4 * c;
      cells.push({ number: Number(w[b]), ms: Number(w[b + 1]), kind: text(w[b + 2]), path: text(w[b + 3]) });
    }
    p += 9 + 4 * Number(nc);
    const clipId = opt(text(clip));
    const common = { clipId, durationMs: Number(dur), video: opt(text(video)), cardId: opt(text(card)) };
    const file = { id: `a${i}`, name: text(name) };
    if (t === 'f') file.scene = { ...common, ms: Number(key), kind: text(kind) };
    else if (t === 's') file.sheet = { ...common, cells };
    out.push(file);
  }
  if (p !== w.length) throw new Error('bad case');
  return out;
}

function one(line) {
  const w = line.split(' ');
  if (w[0] === 'T') {
    const t = hex(m.stamp(Number(w[1])));
    return `${t}|${t}`;
  }
  if (w[0] === 'A') {
    const t = hex(m.clipNotice(attachments(w), 'en'));
    return `${t}|${t}`;
  }
  throw new Error('bad case ' + line);
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
process.stdout.write(cases.map(one).join('\n') + '\n');
