// LMAP-BU output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts: the exact source lines of src/backend/no-folder.ts at e148099a (FOLDER_NAME ..
// chatKey, noFolderRoot, rootCandidate .. rebaseNoFolder, removeNoFolder, withoutFolderPlace) and of
// src/shared/no-folder-names.ts (both names), asserted line by line, plus a glue tail in place of the imports
// (node:crypto / node:fs / node:path / broad-scope are stubs with fixed, visible formulas; see run.py GLUE). spec.ts is
// the same text: the port has no rule of its own (README KD-2 "none"). Node strips the types and runs the lines.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes (empty = ''); a text list is `L` +
// `,`-joined hex items; a bool is 0 / 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const list = l => (l === '-' ? [] : l.split(',').map(k => unhex(k.slice(1))));
const L = v => 'L' + v.map(hx).join(',');
const b = x => (x ? '1' : '0');
// the marker the createHash stub returns for N cases: not FOLDER_NAME-shaped, so it is never an id kept as is
const MARK = '\0hash';
// the hash for X cases: a sha256-like hex text (64 digits; noFolderName keeps [0, 32))
export const HEX = '0123456789abcdef'.repeat(4);

const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

async function one(m, c) {
  const w = c.split(' ');
  m.reset();
  switch (w[0]) {
    case 'C': return hx(m.NO_FOLDER_CHATS_DIR) + '|' + hx(m.NO_FOLDER_LEGACY_DIR);
    case 'F': return b(m.FOLDER_NAME.test(unhex(w[1])));
    case 'N': m.setHash(MARK); return b(m.noFolderName(unhex(w[1])) !== MARK);
    case 'K': return hx(m.chatKey(unhex(w[1]), unhex(w[2])));
    case 'R': {
      const r = m.rootCandidate(unhex(w[1]));
      if (r === undefined) return '0||0|';
      return (r.kind === 'chats' ? '1' : '2') + '|' + hx(r.dir) + '|' + b(r.name !== undefined) + '|' + hx(r.name ?? '');
    }
    case 'O': { // isNoFolderPath('D', path): the stub `inside` records `own` first and answers false
      const r = m.isNoFolderPath('D', unhex(w[1]));
      const own = m.insideArgs()[0];
      if (own === undefined) return b(r) + '|-';
      if (!own.startsWith('J(D,') || !own.endsWith(')')) throw new Error('own ' + own);
      return b(r) + '|' + hx(own.slice(4, -1));
    }
    case 'Z': { // noFolderCanonical('D', path) with the root prepared and the chat path cached (or not)
      const root = unhex(w[2]);
      m.prepared.set('D', root);
      const name = m.rootCandidate(unhex(w[1]))?.name;
      if (w[3] === '1' && name !== undefined) m.chats.set(root + '\0' + name, unhex(w[4]));
      if (name !== undefined) m.chats.set(root + '\0' + name + 'x', 'decoy');
      return hx(m.noFolderCanonical('D', unhex(w[1])));
    }
    case 'B': { // rebaseNoFolder(session, current, legacy)
      const session = { projectPath: unhex(w[2]) };
      if (w[1] === '1') session.noFolder = true;
      const rel = list(w[6]);
      if (w[6] !== '-') session.relocations = [];
      for (let i = 0; i + 1 < rel.length; i += 2) session.relocations.push({ from: rel[i], to: rel[i + 1] });
      if (w[7] !== '-') session.delegations = list(w[7]).map(directory => ({ directory }));
      m.rebaseNoFolder(session, unhex(w[3]), w[4] === '1' ? unhex(w[5]) : undefined);
      const flat = [];
      for (const r of session.relocations ?? []) flat.push(r.from, r.to);
      return hx(session.projectPath) + '|' + L(flat) + '|' + L((session.delegations ?? []).map(d => d.directory));
    }
    case 'X': { // removeNoFolder('D', id) with join = a + '/' + b, root prepared or not, the cached keys
      m.setHash(HEX);
      m.setJoin(true);
      if (w[2] === '1') m.prepared.set('D', unhex(w[3]));
      for (const k of list(w[4])) m.chats.set(k, 'p');
      await m.removeNoFolder('D', unhex(w[1]));
      return L([...m.chats.keys()]) + '|' + L(m.removed());
    }
    case 'W': {
      const req = { isolation: { kind: 'worktree' }, place: 'p', text: 't' };
      const r = m.withoutFolderPlace(req, w[1] === '1');
      return b(r === req) + '|' + Object.keys(r).join(',');
    }
    default: throw new Error('bad case ' + w[0]);
  }
}

const lines = [];
for (const c of cases) {
  const a = await one(ts, c);
  const s = await one(spec, c);
  lines.push(`${a}\t${s}\t${a !== s ? 'KD2' : '-'}`);
}
process.stdout.write(lines.join('\n') + '\n');
