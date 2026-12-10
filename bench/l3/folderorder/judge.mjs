// LMAP-ACH output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds order.ts: the judged ranges of src/backend/session-folder-order.ts at Lair dc75b4738
// (`SessionFolderOrderDeps`, `sortedFolders`, `reorderSessionFolders`; cut by line number, checked by sha256) after a
// preamble standing in for the import (`wire` / `WireError`). Node strips the types and runs the lines as written.
// `spec` is the same module run with KD-1 in force: for that run only, `String.prototype.localeCompare` is a UTF-8 byte
// compare (README.md "Intent / bug / accident").
//
// A case prints `<sorted>|<code>|<at>|<plan>|<changed>`, each list comma-joined folder indices:
//   sorted  = sortedFolders(folders) as indices into the case's folder list (Map insertion order);
//   code    = 0 when reorderSessionFolders returns, 1 / 2 for the not-found / duplicate WireError (told apart by the
//             message, learned from two probe calls at start);
//   at      = the first p for which reorderSessionFolders(fresh deps, folderIds.slice(0, p + 1)) throws, -1 if none;
//   plan    = the folders by the `order` they hold afterwards (every folder ends with order 0..n-1), empty on a throw;
//   changed = the saveFolder calls in order, empty on a throw. `changed()` must run exactly once on success and never
//             on a throw (else `CHANGED`), and folders.set must leave the same Map keys (else `KEYS`).
// kd = `KD-1` when some pair of createdAt or id values orders differently under localeCompare and by bytes, else `-`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const ts = await import(pathToFileURL(join(lair, 'order.ts')).href);

function deps(c) {
  const folders = new Map();
  c.folders.forEach((f, i) => {
    const folder = { id: f.id, name: `f${i}`, createdAt: f.createdAt };
    if (f.order !== undefined) folder.order = f.order;
    folders.set(f.id, folder);
  });
  const d = { folders, saved: [], changes: 0 };
  d.saveFolder = folder => d.saved.push(folder.id);
  d.changed = () => { d.changes += 1; };
  return d;
}

function thrown(ids) {
  try {
    ts.reorderSessionFolders(deps({ folders: [{ id: 'a', createdAt: 't' }] }), ids);
  } catch (e) {
    return e.message;
  }
  throw new Error('probe did not throw: ' + ids);
}
const NOT_FOUND = thrown(['missing']);
const DUPLICATE = thrown(['a', 'a']);
if (NOT_FOUND === DUPLICATE) throw new Error('the two probe errors read the same');

function code(d, ids) {
  try {
    ts.reorderSessionFolders(d, ids);
    return 0;
  } catch (e) {
    if (e?.message === NOT_FOUND) return 1;
    if (e?.message === DUPLICATE) return 2;
    throw e;
  }
}

function run(c) {
  const idx = new Map(c.folders.map((f, i) => [f.id, i]));
  const sorted = ts.sortedFolders(deps(c).folders.values()).map(f => idx.get(f.id));
  const d = deps(c);
  const k = code(d, c.folderIds);
  let at = -1;
  for (let p = 0; p < c.folderIds.length && k !== 0; p++) {
    if (code(deps(c), c.folderIds.slice(0, p + 1)) !== 0) { at = p; break; }
  }
  if (d.changes !== (k === 0 ? 1 : 0)) return 'CHANGED';
  const keys = [...d.folders.keys()];
  if (keys.length !== c.folders.length || keys.some((id, i) => id !== c.folders[i].id)) return 'KEYS';
  let plan = [];
  if (k === 0) {
    plan = new Array(c.folders.length).fill(-1);
    for (const f of d.folders.values()) plan[f.order] = idx.get(f.id);
  }
  return [sorted.join(','), k, at, plan.join(','), d.saved.map(id => idx.get(id)).join(',')].join('|');
}

const sign = x => (x > 0) - (x < 0);
const bytes = (a, b) => Buffer.compare(Buffer.from(a, 'utf8'), Buffer.from(b, 'utf8'));
function kd(c) {
  for (const field of ['createdAt', 'id']) {
    const v = c.folders.map(f => f[field]);
    for (const a of v) for (const b of v) if (sign(a.localeCompare(b)) !== sign(bytes(a, b))) return 'KD-1';
  }
  return '-';
}

const icu = String.prototype.localeCompare;
function runSpec(c) {
  String.prototype.localeCompare = function (other) { return bytes(String(this), String(other)); };
  try {
    return run(c);
  } finally {
    String.prototype.localeCompare = icu;
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(c)}\t${runSpec(c)}\t${kd(c)}`).join('\n') + '\n');
