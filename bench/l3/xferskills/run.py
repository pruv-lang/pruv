"""LMAP-FF runner: generated cases (boundaries + random) judged by Node on src/backend/transfer/skills.ts at efbc399e (with
the folder.ts entryPathValid lines it calls), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a
perf smoke (smoke, loaded) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
       run.py --hand-only   (dev: judge the hand alone, @SOL@ = hand)"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess, unicodedata
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'efbc399e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding src/backend/transfer/{skills,folder}.ts at LAIR_COMMIT')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The exact source lines judged (path, first line, last line, sha256 prefix of the lines joined by '\n'), each checked
# against the file at LAIR_COMMIT: skills.ts SECRET_FILE .. secretFile (39-47), skillContentHash (51-58), validateSkills
# with its doc line (224-256), occupied .. planSkills (269-331); folder.ts entryPathValid with its doc line (169-172).
# PRELUDE stands in for the imports and the types.
PIECES = [
    ('src/backend/transfer/skills.ts', 39, 47, '7586932ad9d14af4'),
    ('src/backend/transfer/skills.ts', 51, 58, '09ed7e2a0ef52dbc'),
    ('src/backend/transfer/skills.ts', 224, 256, 'ac6a69b5eb97207e'),
    ('src/backend/transfer/skills.ts', 269, 331, '599e042b2df8c780'),
    ('src/backend/transfer/folder.ts', 169, 172, '8f952acad4b78983'),
]
# Host stand-ins for the imports. createHash's "digest" is the joined text itself (sha256 is host). The per-case world
# (setWorld) answers lstatSync / lstat / folderHash: a path is occupied when it is a key, with its dir flag, mtime and
# folder hash. destForEnginePath and the homes are fixed joins (harness.rs loc_path). plainFileName is schema.ts 20-26
# unchanged (host in the port; harness.rs `plain` mirrors it).
PRELUDE = r'''import { posix } from 'node:path';
const join = posix.join;
type TransferSkillEntry = any; type TransferSkill = any; type TransferBlob = any; type TransferPreviewItem = any;
type TransferManifest = any; type TransferSkillDeps = any; type TransferSkillEngine = string; type SkillPlanItem = any;
const SKILLS_MAX = 64;
const SKILL_ENTRIES_MAX = 100_000;
const SKILL_FOLDER_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;
function createHash(_alg: string) {
  let text = '';
  return { update(s: string) { text += s; return this; }, digest(_enc: string) { return text; } };
}
const homedir = () => '/home-unused';
const claudeConfigDir = () => '/claude-unused';
function destForEnginePath(engine: string, projectPath: string, folderName: string): string {
  return engine === 'claude' ? `${projectPath}/.claude/skills/${folderName}` : `${projectPath}/.agents/skills/${folderName}`;
}
let WORLD = new Map<string, { dir: boolean; mtime: number; hash: string }>();
export function setWorld(world: Map<string, { dir: boolean; mtime: number; hash: string }>) { WORLD = world; }
function lstatSync(path: string) {
  const v = WORLD.get(path);
  if (!v) throw new Error('ENOENT ' + path);
  return { isDirectory: () => v.dir, mtimeMs: v.mtime };
}
async function lstat(path: string) { return lstatSync(path); }
async function folderHash(path: string, _limit: number): Promise<string> { return WORLD.get(path)!.hash; }
const basename = (p: string) => posix.basename(p);
const UNSAFE_CHARS = /[<>:"|?*\\/\u0000-\u001f]/;
const RESERVED = /^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i;
function plainFileName(name: string): boolean {
  return name.length > 0 && name.length <= 255 && name !== '.' && name !== '..' && !UNSAFE_CHARS.test(name) && !/[. ]$/.test(name) && !RESERVED.test(name) && basename(name) === name;
}'''
EPILOGUE = 'export { secretFile };'

# spec.ts = lair.ts with the port's rules (README KD rows): KD-1 the NFC path folds ASCII A-Z only; KD-2 the schema
# bounds (transfer-package schema) are checked by validateSkills itself; KD-3 the byte sum saturates at +-2^53.
SPEC_EDITS = [
    ('KD-1', "      const fold = entry.path.normalize('NFC').toLowerCase();",
     "      const fold = entry.path.normalize('NFC').replace(/[A-Z]/g, ch => ch.toLowerCase());"),
    ('KD-2', "  const fail = () => new Error('transfer-invalid-skill');",
     "  const fail = () => new Error('transfer-invalid-skill');\n"
     "  if (skills.length > SKILLS_MAX) throw fail();\n"
     "  for (const s of skills) {\n"
     "    if (!SKILL_FOLDER_NAME.test(s.folderName) || s.entries.length > SKILL_ENTRIES_MAX || s.excluded.length > SKILL_ENTRIES_MAX) throw fail();\n"
     "    for (const e of [...s.entries, ...s.excluded]) if (e.path.length < 1 || e.path.length > 4096) throw fail();\n"
     "  }"),
    ('KD-3', "    const bytes = skill.entries.reduce((sum, entry) => sum + entry.bytes, 0);",
     "    const cap = (v: number) => Math.max(-(2 ** 53), Math.min(2 ** 53, v));\n"
     "    const bytes = skill.entries.reduce((sum, entry) => cap(sum + cap(entry.bytes)), 0);"),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = []
    for path, first, last, sha in PIECES:
        w = '\n'.join(source_text(path).split('\n')[first - 1:last])
        assert hashlib.sha256(w.encode()).hexdigest()[:16] == sha, (path, first, last)
        print(f'source: {path} {first}-{last} ({last - first + 1} lines) match {LAIR_COMMIT} (sha256 {sha})')
        texts.append(w)
    s = PRELUDE + '\n\n' + '\n\n'.join(texts) + '\n\n' + EPILOGUE + '\n'
    (dst / 'lair.ts').write_text(s)
    for _, old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def hex_list(items):
    return ','.join('k' + s.encode('utf-8').hex() for s in items) if items else '-'


def num_list(items):
    return ','.join(str(v) for v in items) if items else '-'


E = '😀'
NFD = 'é'
SECRET_NAMES = ['.credentials.json', '.Credentials.JSON', '.credentials.jsonx', 'x.credentials.json', 'auth.json', 'AUTH.JSON',
                'auth.jsonl', 'auth_json', '.env', '.ENV', '.env.local', '.env.', '.envx', 'env', '.netrc', '_netrc', '.NETRC',
                '.npmrc', '.npmrcx', 'a.pem', 'A.PEM', '.pem', 'pem', 'a.key', 'a.Key', 'a.keys', 'key', 'id_rsa', 'id_rsa.pub',
                'ID_RSA', 'id_dsa', 'id_ecdsa', 'id_ed25519', 'id_ed25519x', 'id_ed2551', 'id_rs', 'xid_rsa', 'token', 'TOKEN',
                'myTokens', 'tok', 'to ken', 'a\ntoken', 'token\n', '.env\n', 'a.pem\r', 'tok en', 'token ', 'x token',
                'ſecret', 'id_rſa', '.ﬁle', 'İd_rsa', 'toKen', 'tOKen', 'a.Key', '', 'auth', 'credential',
                'Credentials', 'my-auth-file', 'authz', 'xcredentialx', 'credentia', 'aut', E + 'token', NFD + '.pem']
DIRS = ['.codex', '.claude', '.CODEX', '.Claude', '.codexx', 'codex', '.claud', '', 'x', '.codex ', ' .codex', '.cKodex',
        'a\n', '.clauKde']


def contents_hash(entries, blobs):
    """skillContentHash's joined text (the judge's fake digest), Python side: UTF-16 order, last blob of a name wins"""
    sha = {}
    for name, _, h in blobs:
        sha[name] = h
    out = []
    for path, kind, size, blob in sorted(entries, key=lambda e: e[0].encode('utf-16-be')):
        out.append(f"{'file' if kind == 1 else 'dir'}\0{path}\0{size}\0{sha.get(blob, '') if blob else ''}\n")
    return ''.join(out)


def s_case(skills, blobs, extra=None, hash_fix=None):
    """skills: list of (folder, entries [(path, kind, bytes, blob)], excluded [path]); blobs [(name, bytes, sha)].
    The contentHash is right unless hash_fix maps a skill index to another text."""
    es, ep, nf, ek, eb, eo, xs, xp, hs = [], [], [], [], [], [], [], [], []
    for s, (_, entries, excluded) in enumerate(skills):
        for path, kind, size, blob in entries:
            es.append(s); ep.append(path); nf.append(unicodedata.normalize('NFC', path)); ek.append(kind)
            eb.append(size); eo.append(blob)
        for path in excluded:
            xs.append(s); xp.append(path)
        h = contents_hash(entries, blobs)
        hs.append((hash_fix or {}).get(s, h))
    d = dict(p='S', folders=hex_list([f for f, _, _ in skills]), es=num_list(es), ep=hex_list(ep), nf=hex_list(nf),
             ek=num_list(ek), eb=num_list(eb), eo=hex_list(eo), xs=num_list(xs), xp=hex_list(xp),
             bn=hex_list([b[0] for b in blobs]), bb=num_list([b[1] for b in blobs]), bh=hex_list([b[2] for b in blobs]),
             hash=hex_list(hs))
    d.update(extra or {})
    return d


def good_skill(r, s, folder, blobs, n_files=None):
    """a valid skill s: SKILL.md, some dirs and files under them, a blob each"""
    entries = []
    k = len([b for b in blobs if b[0].startswith(f's{s}f')])
    n_files = r.randint(0, 3) if n_files is None else n_files

    def add_file(path):
        nonlocal k
        name = f's{s}f{k}'
        k += 1
        size = r.choice([0, 1, 7, 4096, 2 ** 40])
        blobs.append((name, size, hashlib.sha256(name.encode()).hexdigest()[:r.choice([8, 64])]))
        entries.append((path, 1, size, name))
    add_file('SKILL.md')
    dirs = r.sample(['a', 'b', 'scripts', 'a/b', 'É', E, 'ﬀ', 'Docs'], r.randint(0, 3))
    for d in dirs:
        if '/' in d and d.split('/')[0] not in dirs:
            continue
        entries.append((d, 0, 0, ''))
    for _ in range(n_files):
        base = r.choice(dirs + [''])
        nm = r.choice(['x.txt', 'README', 'run.sh', E + '.md', 'ﬀ', 'é', NFD, 'Ab', 'ab', 'Z'])
        p = f'{base}/{nm}' if base else nm
        if any(e[0] == p or unicodedata.normalize('NFC', e[0]).lower() == unicodedata.normalize('NFC', p).lower()
               for e in entries):
            continue
        add_file(p)
    r.shuffle(entries)
    return entries


FOLDERS = ['skill', 'Skill2', 'a', 'my-skill', 'x.y_z', '0', 'A' * 128, 'b' * 127]
BAD_FOLDERS = ['', '-a', '.a', '_a', 'a b', 'é', 'a/b', 'A' * 129, 'a\n', E]


def mutate(r, skills, blobs):
    """one random break (or none) of a valid batch; returns the name"""
    s = r.randrange(len(skills))
    folder, entries, excluded = skills[s]
    kind = r.choice(['none', 'none', 'fold_dup', 'case_dup', 'nfc_dup', 'kd1_dup', 'exact_dup', 'blob_bytes', 'blob_missing',
                     'blob_reuse', 'blob_prefix', 'dir_bytes', 'dir_blob', 'file_parent', 'excl_bad', 'no_skill_md',
                     'skill_md_dir', 'unused_blob', 'folder_dup', 'folder_bad', 'path_bad', 'long_path', 'blob_last_wins',
                     'excl_ok', 'parent_ok'])
    if kind == 'fold_dup':
        entries.append(('skill.md', 0, 0, ''))
    elif kind == 'case_dup':
        entries.append(('Docs', 0, 0, '')); entries.append(('docs', 0, 0, ''))
    elif kind == 'nfc_dup':
        entries.append(('é', 0, 0, '')); entries.append((NFD, 0, 0, ''))
    elif kind == 'kd1_dup':
        entries.append((r.choice(['É', 'Σ', 'Ä']), 0, 0, '')); entries.append((r.choice(['é', 'σ', 'ä']), 0, 0, ''))
    elif kind == 'exact_dup':
        entries.append(entries[0])
    elif kind == 'blob_bytes':
        f = [i for i, e in enumerate(entries) if e[1] == 1][0]
        p, k_, b, o = entries[f]; entries[f] = (p, k_, b + 1, o)
    elif kind == 'blob_missing':
        f = [i for i, e in enumerate(entries) if e[1] == 1][0]
        p, k_, b, o = entries[f]; entries[f] = (p, k_, b, r.choice(['', 'nope']))
    elif kind == 'blob_reuse':
        f = [e for e in entries if e[1] == 1][0]
        entries.append(('again', 1, f[2], f[3]))
    elif kind == 'blob_prefix':
        name = f's{s + 1}f99' if r.random() < .5 else f'S{s}f99'
        blobs.append((name, 3, 'h')); entries.append(('other', 1, 3, name))
    elif kind == 'dir_bytes':
        entries.append(('d', 0, r.choice([1, -1]), ''))
    elif kind == 'dir_blob':
        blobs.append((f's{s}f98', 0, 'h')); entries.append(('d', 0, 0, f's{s}f98'))
    elif kind == 'file_parent':
        blobs.append((f's{s}f97', 0, 'h')); entries.append(('f', 1, 0, f's{s}f97'))
        entries.append((r.choice(['f/g', 'f/g/h']), 0, 0, ''))
    elif kind == 'parent_ok':
        entries.append(('p', 0, 0, '')); entries.append(('p/q', 0, 0, '')); entries.append(('p/q/r', 0, 0, ''))
    elif kind == 'excl_bad':
        excluded.append(r.choice(['', '/a', 'a/', 'a//b', '.', '..', 'a/../b', 'a\0b', './a']))
    elif kind == 'excl_ok':
        excluded.append(r.choice(['.env', 'a/.env', 'SKILL.md', '...', 'a/..b']))
    elif kind == 'no_skill_md':
        entries[:] = [e for e in entries if e[0] != 'SKILL.md']
    elif kind == 'skill_md_dir':
        entries[:] = [e for e in entries if e[0] != 'SKILL.md'] + [('SKILL.md', 0, 0, '')]
    elif kind == 'unused_blob':
        blobs.append((f's{s}f96', 1, 'h'))
    elif kind == 'folder_dup' and len(skills) > 1:
        o = (s + 1) % len(skills)
        skills[s] = (skills[o][0].swapcase() if r.random() < .5 else skills[o][0], entries, excluded)
        return kind
    elif kind == 'folder_bad':
        skills[s] = (r.choice(BAD_FOLDERS), entries, excluded)
        return kind
    elif kind == 'path_bad':
        entries.append((r.choice(['', '/a', 'a/', 'a//b', '.', '..', 'a/./b', 'a\0b']), 0, 0, ''))
    elif kind == 'long_path':
        entries.append((r.choice(['d' * 4096, 'd' * 4097, E * 2048, E * 2048 + 'd', 'é' * 4096]), 0, 0, ''))
    elif kind == 'blob_last_wins':
        f = [i for i, e in enumerate(entries) if e[1] == 1][0]
        p, k_, b, o = entries[f]
        blobs.insert(0, (o, b + 5, 'first'))
    skills[s] = (folder, entries, excluded)
    return kind


def r_batch(r, n):
    names = r.sample(FOLDERS, min(n, len(FOLDERS))) + [f'k{i}' for i in range(max(0, n - len(FOLDERS)))]
    blobs, skills = [], []
    for s in range(n):
        skills.append((names[s], good_skill(r, s, names[s], blobs), []))
    r.shuffle(blobs)
    return skills, blobs


def safe_py(computer):
    t = re.sub(r'[^A-Za-z0-9._-]+', '-', unicodedata.normalize('NFKD', computer))
    t = re.sub(r'^[-._]+|[-._]+$', '', t)[:32]
    return re.sub(r'[-._]+$', '', t) or 'computer'


COMPUTERS = ['host', 'Mac mini', 'ｈｏｓｔ', 'é-PC', '...', '', E, 'a' * 40, '-._a', 'A B..C__', 'x' * 31 + '.-y', 'x' * 32 + 'yz',
             'ﬁ', '①②', 'a/b\\c']
PLAN_FOLDERS = ['skill', 'Skill', 'a', 'my-skill', 'CON', 'con.txt', 'x.', 'a b', 'A' * 128, 'b' * 125, 'c' * 100 + '.' * 28,
                'aux', 'lpt1', 'com0', 'q?']
ENTRY_PATHS = ['SKILL.md', 'a', 'a/b.txt', 'a:b', 'CON', 'x/aux.txt', 'b.', 'c ', 'ok/com1', 'ok/com10', 'x' * 256, 'y' * 255,
               E * 128, 'd/' + 'z' * 300]


def p_case(r):
    n = r.choice([0, 1, 1, 2, 3, 4])
    computer = r.choice(COMPUTERS)
    safe = safe_py(computer)
    folders = [r.choice(PLAN_FOLDERS) for _ in range(n)]
    names = [f if r.random() < .6 else r.choice(['Nice', E, 'x' * 70, '']) for f in folders]
    pn = r.choice([[], ['p0'], ['p0', 'p1'], ['p0', 'p1', 'p0']])
    pname = [r.choice(['', '', 'p0', 'p1', 'p9']) for _ in folders]
    hashes = [r.choice(['h1', 'h2']) for _ in folders]
    en = r.choice([[], [1], [2], [1, 2], [2, 1], [1, 1]])
    acc = r.choice([['/a0'], ['/a0', '/a1/'], ['/hc'], []])
    es, ep, ek, eb = [], [], [], []
    for s in range(n):
        for _ in range(r.randint(0, 3)):
            es.append(s); ep.append(r.choice(ENTRY_PATHS)); ek.append(r.choice([0, 1]))
            eb.append(r.choice([0, 3, 1000, 2 ** 52, 2 ** 52 + 1, 2 ** 53 - 1]) if r.random() < .3 else r.randint(0, 10 ** 6))
    # names that may be taken: each folder, its copy names, and a few others
    cands = []
    for f in folders:
        base = re.sub(r'[. ]+$', '', f[:128 - len('-from-' + safe) - 4])
        cands += [f, f.lower(), f'{base}-from-{safe}'] + [f'{base}-from-{safe}-{k}' for k in range(2, r.choice([3, 5, 101]))]
    cands += ['other']
    places = lambda name: ([f'/proj{k}/.claude/skills/{name}' for k in range(len(pn))] + [f'/proj{k}/.agents/skills/{name}' for k in range(len(pn))]
                           + [f'/hc/skills/{name}', f'/hx/.agents/skills/{name}', f'/a0/skills/{name}', f'/a1/skills/{name}'])
    world = {}
    rate = r.choice([0, .05, .2, .6])
    for name in dict.fromkeys(cands):
        for p in places(name):
            if r.random() < rate:
                world[p] = (int(r.random() < .85), r.choice([0, 1700000000123, 5]), r.choice(hashes or ['h1']))
    rs, rn = [], []
    for name in dict.fromkeys(cands):
        if r.random() < rate / 2:
            rs.append(r.choice([-1, 0, 1, 5])); rn.append(name)
    rt = r.sample([-1, 0, 1], r.choice([0, 0, 1, 2]))
    ops = list(world)
    return dict(p='P', folders=hex_list(folders), names=hex_list(names), pname=hex_list(pname), hash=hex_list(hashes),
                es=num_list(es), ep=hex_list(ep), ek=num_list(ek), eb=num_list(eb), eo='-', xs='-', xp='-', pn=hex_list(pn),
                en=num_list(en), acc=hex_list(acc), acct=int(r.random() < .5), op=hex_list(ops),
                od=num_list([world[p][0] for p in ops]), om=num_list([world[p][1] for p in ops]),
                oh=hex_list([world[p][2] for p in ops]), rs=num_list(rs), rn=hex_list(rn), rt=num_list(rt),
                list=int(r.random() < .8), computer=hx(computer), ck=hx(unicodedata.normalize('NFKD', computer)),
                win=int(r.random() < .3))


def h_case(r):
    n = r.randint(0, 6)
    pool = ['a', 'A', 'b', 'a/b', 'a b', '', E, 'ﬀ', '￿', '', 'é', NFD, 'Z', 'a\0b', 'x' * 70]
    blobs = [(r.choice(['b0', 'b1', 'b2', '']), r.randint(0, 9), r.choice(['h0', 'h1', '', 'x' * 64])) for _ in range(r.randint(0, 4))]
    entries = [(r.choice(pool), r.choice([0, 1]), r.choice([0, 1, 99, 2 ** 52, 2 ** 53 - 1]),
                r.choice(['', 'b0', 'b1', 'b2', 'zz'])) for _ in range(n)]
    return dict(p='H', es=num_list([0] * n), ep=hex_list([e[0] for e in entries]), ek=num_list([e[1] for e in entries]),
                eb=num_list([e[2] for e in entries]), eo=hex_list([e[3] for e in entries]),
                bn=hex_list([b[0] for b in blobs]), bb=num_list([b[1] for b in blobs]), bh=hex_list([b[2] for b in blobs]))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # secretFile: names alone, in engine-home dirs, in other dirs
    for name in SECRET_NAMES:
        cases.append(dict(p='F', rel=hx(name)))
        for d in DIRS:
            cases.append(dict(p='F', rel=hx(f'{d}/{name}')))
        cases.append(dict(p='F', rel=hx(f'a/.codex/b/{name}')))
        cases.append(dict(p='F', rel=hx(f'{name}/x')))
    for rel in ['/', 'a/', '//token', '.codex/', '.codex//auth', '/.claude/auth', 'x' * 300 + 'token']:
        cases.append(dict(p='F', rel=hx(rel)))
    for _ in range(args.random // 3):
        parts = [r.choice(DIRS + SECRET_NAMES[:20]) for _ in range(r.randint(0, 3))] + [r.choice(SECRET_NAMES)]
        cases.append(dict(p='F', rel=hx('/'.join(parts))))
    # skillContentHash order and blob lookup
    hb = [[('a', 0, 0, ''), ('A', 0, 0, ''), ('b', 0, 0, '')], [(E, 0, 0, ''), ('ﬀ', 0, 0, ''), ('￿', 0, 0, '')],
          [('a/b', 0, 0, ''), ('a b', 0, 0, ''), ('a', 0, 0, '')], [('x', 1, 3, 'b0'), ('y', 1, 4, 'b0'), ('z', 1, 1, 'nope')],
          [('dup', 1, 1, ''), ('dup', 0, 2, '')]]
    for entries in hb:
        for blobs in [[], [('b0', 3, 'h0')], [('b0', 3, 'h0'), ('b0', 4, 'h1')], [('', 0, 'h'), ('b0', 1, 'x' * 64)]]:
            cases.append(dict(p='H', es=num_list([0] * len(entries)), ep=hex_list([e[0] for e in entries]),
                              ek=num_list([e[1] for e in entries]), eb=num_list([e[2] for e in entries]),
                              eo=hex_list([e[3] for e in entries]), bn=hex_list([b[0] for b in blobs]),
                              bb=num_list([b[1] for b in blobs]), bh=hex_list([b[2] for b in blobs])))
    for _ in range(args.random // 3):
        cases.append(h_case(r))
    # validateSkills: boundaries
    cases.append(s_case([], []))
    cases.append(s_case([], [('s0f0', 1, 'h')]))
    for n in (64, 65):
        sk, bl = [], []
        for s in range(n):
            sk.append((f'k{s}', [('SKILL.md', 1, 1, f's{s}f0')], [])); bl.append((f's{s}f0', 1, 'h'))
        cases.append(s_case(sk, bl))
    for n in (100000, 100001):
        cases.append(s_case([('big', [('SKILL.md', 1, 1, 's0f0')], ['x'] * n)], [('s0f0', 1, 'h')]))
    for p in ['d' * 4096, 'd' * 4097, E * 2048, E * 2048 + 'd', 'é' * 4096, 'é' * 4097, 'd']:
        cases.append(s_case([('a', [('SKILL.md', 1, 1, 's0f0'), (p, 0, 0, '')], [])], [('s0f0', 1, 'h')]))
        cases.append(s_case([('a', [('SKILL.md', 1, 1, 's0f0')], [p])], [('s0f0', 1, 'h')]))
    for f in FOLDERS + BAD_FOLDERS:
        cases.append(s_case([(f, [('SKILL.md', 1, 1, 's0f0')], [])], [('s0f0', 1, 'h')]))
    cases.append(s_case([('a', [('SKILL.md', 1, 1, 's0f0')], [])], [('s0f0', 1, 'h')], hash_fix={0: 'wrong'}))
    cases.append(s_case([('a', [('SKILL.md', 1, 1, 's0f0')], []), ('A', [('SKILL.md', 1, 1, 's1f0')], [])],
                        [('s0f0', 1, 'h'), ('s1f0', 1, 'h')]))
    cases.append(s_case([('a', [('SKILL.md', 1, 1, 's1f0')], []), ('b', [('SKILL.md', 1, 1, 's0f0')], [])],
                        [('s0f0', 1, 'h'), ('s1f0', 1, 'h')]))
    cases.append(s_case([('a', [('SKILL.md', 1, 1, 's0f0'), ('x', 1, 1, 's0f10')], [])], [('s0f0', 1, 'h'), ('s0f10', 1, 'h')]))
    for _ in range(args.random // 3):
        sk, bl = r_batch(r, r.choice([1, 1, 2, 3, 5]))
        for _ in range(r.choice([1, 1, 2])):
            mutate(r, sk, bl)
        cases.append(s_case(sk, bl, hash_fix={0: 'wrong'} if r.random() < .05 else None))
    # planSkills: the copy loop's end (-2 .. -k taken; past -99 the name stays -99 even when taken)
    for top, computer in [(50, 'host'), (98, 'host'), (99, 'host'), (101, 'a' * 40), (3, 'c' * 32 + 'd')]:
        safe = safe_py(computer)
        ops = ['/hc/skills/skill', f'/hc/skills/skill-from-{safe}'] + [f'/hc/skills/skill-from-{safe}-{k}' for k in range(2, top + 1)]
        cases.append(dict(p='P', folders=hex_list(['skill']), names=hex_list(['skill']), pname=hex_list(['']), hash=hex_list(['h1']),
                          es='-', ep='-', ek='-', eb='-', eo='-', xs='-', xp='-', pn='-', en='1', acc='-', acct=0, op=hex_list(ops),
                          od=num_list([1] * len(ops)), om=num_list([5] * len(ops)), oh=hex_list(['h2'] * len(ops)), rs='-', rn='-',
                          rt='-', list=0, computer=hx(computer), ck=hx(computer), win=0))
    for _ in range(args.random // 3):
        cases.append(p_case(r))
    return cases


ORDER = {'F': 'rel', 'H': 'es ep ek eb eo bn bb bh', 'S': 'folders es ep nf ek eb eo xs xp bn bb bh hash',
         'P': 'folders names pname hash es ep ek eb pn en acc acct op od om oh rs rn rt list ck win'}


def harness_line(cs):
    return ' '.join([cs['p']] + [str(cs[k]) for k in ORDER[cs['p']].split()])


OUTIMPL = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }\n'
           'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }\n'
           'impl FromInts for sol::pruv_owned::PruvOwned<i64> { fn from_ints(v: &[i64]) -> Self { Self::from_slice(v) } }')


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if args.hand_only:
        sol = {'rs': str(HAND / 'xferskills.rs'), 'll': None}
    else:
        root = root or ROOT
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'xferskills', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def unhex(h):
    return '' if h == '-' else bytes.fromhex(h).decode('utf-8')


def show(cs):
    out = {}
    for k, v in cs.items():
        if isinstance(v, str) and k != 'p' and (v.startswith('k') or k in ('rel', 'computer', 'ck')):
            v = [unhex(x[1:] or '-') for x in v.split(',')] if v.startswith('k') else unhex(v)
        out[k] = v
    return out


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs['p']] = per.get(cs['p'], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'lair.ts != spec.ts (KD) on {sum(kd.values())} cases {kd}', flush=True)
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, str(show(cs))[:600], '\n    want', want[:300], '\n    got ', got[:300])
        failed |= bool(diffs)
        if args.hand_only:
            break
    return failed


# ---------------------------------------------------------------- mutants
# (name, old, new): each old text is in root.pruv once.
MUTANTS = [
    ('fold_word_off', 'if lower(s[a + k]) != word[k] {', 'if s[a + k] != word[k] {'),
    ('fold_z_left_out', 'if v >= 65 && v <= 90 {', 'if v >= 65 && v <= 89 {'),
    ('path_dup_off', 'return PATH_DUP;', 'return 0;'),
    ('blob_reuse_off', 'used[k] = true;', 'used[k] = false;'),
    ('utf16_order_off', 'if p >= 240 && q >= 238 && q < 240 {', 'if false {'),
    ('copy_loop_short', 'while is_taken(string_to_str(name), taken, reserved) && n < 100', 'while is_taken(string_to_str(name), taken, reserved) && n < 99'),
    ('computer_clip', 'b = a + 32;', 'b = a + 31;'),
    ('token_dropped', 'return has_fold(s, a, b, "token");', 'return false;'),
    ('hash_check_off', 'if vec_get::<i64>(hash_ok, s) == 0 {', 'if false {'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in ['skills_problem', 'hash_order', 'secret_file']:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<22} {n:<12} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HAND / 'xferskills.rs').read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = False if args.hand_only else check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants') and not args.hand_only:
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
