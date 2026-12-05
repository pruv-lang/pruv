// LMAP-FF judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts: a host prelude (a createHash whose digest is the joined text, a per-case
// world for lstat / lstatSync / folderHash / the registry, plainFileName, destForEnginePath, the schema bounds) and then
// the exact source lines of src/backend/transfer/skills.ts and folder.ts entryPathValid at efbc399e (asserted line by
// line). spec.ts is lair.ts with the port's rules (README KD rows). Output forms: harness.rs `case!`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const mods = {
  ts: await import(pathToFileURL(join(lair, 'lair.ts')).href),
  spec: await import(pathToFileURL(join(lair, 'spec.ts')).href),
};

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hexList = h => h === '-' ? [] : h.split(',').map(k => unhex(k.length === 1 ? '-' : k.slice(1)));
const numList = h => h === '-' ? [] : h.split(',').map(Number);
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig).
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex') || '-';
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}

// Entries of one case: columns es (skill index), ep (path), ek (1 file / 0 dir), eb (bytes), eo (blob name, '' none).
function entries(c) {
  const sk = numList(c.es), p = hexList(c.ep), k = numList(c.ek), b = numList(c.eb), o = hexList(c.eo);
  return sk.map((s, i) => ({ s, entry: { path: p[i], type: k[i] === 1 ? 'file' : 'dir', bytes: b[i], executable: false,
    ...(o[i] ? { blob: o[i] } : {}) } }));
}
function blobs(c) {
  const n = hexList(c.bn), b = numList(c.bb), h = hexList(c.bh);
  return n.map((name, i) => ({ name, bytes: b[i], sha256: h[i] }));
}
function skills(c) {
  const folders = hexList(c.folders), es = entries(c), xs = numList(c.xs), xp = hexList(c.xp);
  const hashes = c.hash ? hexList(c.hash) : folders.map(() => '');
  const names = c.names ? hexList(c.names) : folders;
  const projects = c.pname ? hexList(c.pname) : folders.map(() => '');
  return folders.map((folderName, s) => ({
    name: names[s], folderName, ...(projects[s] ? { projectName: projects[s] } : {}), contentHash: hashes[s],
    entries: es.filter(e => e.s === s).map(e => e.entry),
    excluded: xs.map((x, i) => [x, xp[i]]).filter(([x]) => x === s).map(([, path]) => ({ path, reason: 'secret' })),
  }));
}

// planSkills world: projects (names; id `id<k>`, path `/proj<k>`), engines (1 claude, 2 codex), Claude account homes,
// occupied paths with dir flag, mtime and folder hash, the registry (scope -1 global or a project index, folder name)
// with scopes whose list throws, or no list function.
async function plan(m, c) {
  const pnames = hexList(c.pn);
  const projects = pnames.map((name, k) => ({ id: 'id' + k, name, path: '/proj' + k }));
  const engines = numList(c.en).map(e => e === 1 ? 'claude' : 'codex');
  const accounts = hexList(c.acc).map(home => ({ home }));
  const occ = hexList(c.op), dir = numList(c.od), mt = numList(c.om), fh = hexList(c.oh);
  const world = new Map(occ.map((p, i) => [p, { dir: dir[i] === 1, mtime: mt[i], hash: fh[i] }]));
  const rs = numList(c.rs), rn = hexList(c.rn), thr = new Set(numList(c.rt));
  m.setWorld(world);
  const registry = { lairCustomSkillRegister: () => { throw new Error('no'); } };
  if (c.list) {
    registry.lairCustomSkillsList = (id, _q, includeGlobal) => {
      const scope = id === undefined ? -1 : Number(id.slice(2));
      if (thr.has(scope)) throw new Error('list ' + scope);
      return { skills: rn.map((folderName, i) => ({ folderName, s: rs[i] }))
        .filter(x => x.s === scope || (includeGlobal && x.s === -1)) };
    };
  }
  if (c.acct) registry.claudeAccounts = () => accounts;
  const deps = { projects: () => projects, engines: () => engines, skills: registry, homes: { claude: '/hc', codex: '/hx' } };
  const manifest = { source: { computerName: unhex(c.computer), sentAt: 0 }, skills: skills(c) };
  const items = await m.planSkills(deps, manifest, 1 << 30, c.win ? 'win32' : 'linux');
  return items.map(it => [it.preview.state, it.preview.blocked ?? '-', dig(it.folderName), it.project?.id ?? '-',
    dig(it.preview.title), it.preview.bytes, dig(it.preview.copyTitle), it.preview.existing?.updatedAt ?? '-'].join(':'))
    .join(',') || '-';
}

async function one(m, c) {
  switch (c.p) {
    case 'F': return m.secretFile(unhex(c.rel)) ? '1' : '0';
    case 'H': {
      const bl = blobs(c);
      const sha = new Map(bl.map(b => [b.name, b.sha256]));
      return dig(m.skillContentHash(entries(c).map(e => e.entry), name => sha.get(name) ?? ''));
    }
    case 'S': {
      try { m.validateSkills(skills(c), blobs(c)); return 'ok'; } catch (e) {
        if (e?.message !== 'transfer-invalid-skill') throw e;
        return 'bad';
      }
    }
    case 'P': return plan(m, c);
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${await one(mods.ts, c)}\t${await one(mods.spec, c)}\n`);
process.stdout.write(out.join(''));
