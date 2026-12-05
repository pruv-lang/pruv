// LMAP-FH output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case.
// run.py's lair copy `lair.ts` holds a stub (not Lair lines: a valibot `v` whose parse returns the case's manifest, fake
// openRegular / packagePath / fstatSync / readExact / closeSync, sessionBlobName from the case, no-op validators, a
// `Date` whose now() is the case clock, a fake readdirSync / lstatSync / rmSync tree), then the exact Lair lines (each
// range asserted by number, first line and hash against efbc399e, README "Pieces"): src/backend/transfer/schema.ts l12
// and package.ts l17-24 and l250-337, then an export line for the module constants (not Lair lines). Node strips the types and runs the
// lines as written. Texts are `-` for '' else the hex of their UTF-8 bytes; `U` is undefined.
// `K`                                   -> MAGIC,MAX_BYTES,MAX_HEADER,KEEP_MS
// `I id`                                -> safeId: `ok` or the error message
// `P id size prefix kind c0..c6 nb (name off bytes sess)* nn (id)* nc (id ver nf (file)*)*`
//                                       -> openPackage(root, id): `ok:<blobStart>` or the error message. prefix is the
//                                          12 bytes readExact(fd, 12, 0) returns (hex); kind 0..6 = notes, boards,
//                                          sessions, pane-sets, folder, skills, mcp; c0..c6 the field counts in the
//                                          `keys` order (-1 absent; folder present = {}); the blobs; the note ids; the
//                                          cards of boards[0] (only when c1 >= 1). sess = sessionBlobName(name) 0/1.
// `W now nin (entry)* nout (entry)*`    -> sweepTransferPackages over a fake tree: removal ops `r:<side>/<hex name>` and
//                                          `r:in/<hex stage>/<hex child>`, `,` between, `-` none. entry =
//                                          `name kind mtime` (kind 0 file, 1 folder, 2 link, 3 lstat throws) and for a
//                                          folder `k (child mtime|T)*` (T: the child's lstat throws). mtime is decimal
//                                          ms, fractional allowed.
// The spec column is the TS column: no KD row (README "Unit choice").
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const G = globalThis;

const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const KINDS = ['notes', 'boards', 'sessions', 'pane-sets', 'folder', 'skills', 'mcp'];
const KEYS = ['notes', 'boards', 'sessions', 'paneSets', 'folder', 'skills', 'mcp'];

function one(line) {
  const w = line.split(' ');
  let p = 1;
  const next = () => w[p++];
  if (w[0] === 'K') return [m.MAGIC, m.MAX_BYTES, m.MAX_HEADER, m.KEEP_MS].join(',');
  if (w[0] === 'I') {
    try { m.safeId(text(w[1])); return 'ok'; } catch (e) { return e.message; }
  }
  if (w[0] === 'P') {
    const id = text(next());
    G.__size = Number(next());
    G.__prefix = Buffer.from(next(), 'hex');
    const kind = KINDS[Number(next())];
    const counts = KEYS.map(() => Number(next()));
    const blobs = [];
    G.__sess = new Map();
    const nb = Number(next());
    for (let i = 0; i < nb; i++) {
      const name = text(next());
      const offset = Number(next()), bytes = Number(next());
      G.__sess.set(name, next() === '1');
      blobs.push({ name, offset, bytes, sha256: '0'.repeat(64) });
    }
    const nn = Number(next());
    const notes = [];
    for (let i = 0; i < nn; i++) notes.push({ sourceId: text(next()), title: '' });
    const nc = Number(next());
    const cards = [];
    for (let i = 0; i < nc; i++) {
      const sourceId = text(next()), version = Number(next()), nf = Number(next());
      const files = [];
      for (let j = 0; j < nf; j++) files.push(text(next()));
      cards.push({ sourceId, version, files });
    }
    if (p !== w.length) throw new Error('bad case ' + line);
    const man = { version: 1, kind, blobs };
    const list = n => Array.from({ length: n }, () => ({}));
    if (counts[0] >= 0) man.notes = notes;
    if (counts[1] >= 0) man.boards = Array.from({ length: counts[1] }, (_, i) => ({ cards: i === 0 ? cards : [] }));
    if (counts[2] >= 0) man.sessions = list(counts[2]);
    if (counts[3] >= 0) man.paneSets = list(counts[3]);
    if (counts[4] >= 0) man.folder = {};
    if (counts[5] >= 0) man.skills = list(counts[5]);
    if (counts[6] >= 0) man.mcp = list(counts[6]);
    G.__manifest = man;
    try {
      const o = m.openPackage('/root', id);
      o.close();
      return `ok:${o.blobStart}`;
    } catch (e) { return e.message; }
  }
  if (w[0] === 'W') {
    G.__now = Number(next());
    G.__tree = new Map();
    G.__ops = [];
    for (const side of ['in', 'out']) {
      const n = Number(next());
      const names = [];
      for (let i = 0; i < n; i++) {
        const name = text(next());
        const kind = Number(next()), mtime = Number(next());
        const e = { kind, mtime, children: [] };
        if (kind === 1) {
          const k = Number(next());
          for (let j = 0; j < k; j++) {
            const c = text(next()), t = next();
            e.children.push(c);
            G.__tree.set(`/root/transfer/${side}/${name}/${c}`, t === 'T' ? { kind: 3 } : { kind: 0, mtime: Number(t) });
          }
        }
        names.push(name);
        G.__tree.set(`/root/transfer/${side}/${name}`, e);
      }
      G.__tree.set(`/root/transfer/${side}`, { kind: 1, children: names });
    }
    if (p !== w.length) throw new Error('bad case ' + line);
    m.sweepTransferPackages('/root');
    return G.__ops.length ? G.__ops.join(',') : '-';
  }
  throw new Error('bad case ' + line);
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
const out = [];
for (const line of cases) {
  const t = one(line);
  out.push(`${t}|${t}`);
}
process.stdout.write(out.join('\n') + '\n');
