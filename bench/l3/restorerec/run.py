"""LMAP-EU / LMAP-ZI runner: generated cases judged by Node on the Lair source lines at dc75b4738 (judged kinds) or by the hand Rust
(hand-compared kinds, README.md "Gaps"), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the
structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/restore.ts, backup.ts and store.ts at LAIR_COMMIT')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'

# (file, first line, last line, sha256[:16] of the lines joined by '\n', text before, text after), in the order they are
# concatenated
PIECES = [
    ('src/backend/store.ts', 6107, 6107, '1d0e24211cd566be', '', ''),        # STORE_VERSION
    ('src/backend/restore.ts', 18, 29, '77f1a4b136b9ea17', '', ''),        # PLAN .. LEFTOVER
    ('src/backend/restore.ts', 75, 85, '661a23c573364323', '', ''),        # safeEntry
    ('src/backend/restore.ts', 94, 98, '53c9de19715a046a',           # inspectRecordsBackup's inside-data block
     'async function insideData(root, dataDirectory) {', '}'),
    ('src/backend/restore.ts', 184, 188, '3fe144a66663cc33', '', ''),      # requireSameRecordsBackup
    ('src/backend/restore.ts', 196, 221, '2d891cd16232e867', '', ''),      # findJobUpgradeBackup
    ('src/backend/restore.ts', 563, 570, 'cade7f1b34076007', '', ''),      # readLastRestore
    ('src/backend/backup.ts', 102, 110, 'ac233a7da92f2178', '', ''),       # tagOutcome, backupOutcomeOf
    ('src/backend/backup.ts', 521, 532, 'f3a61f2a5c1a3d35', '', ''),       # UPDATE_JOB_ID, upgradeBackupFolder, upgradeBackupName
]
# the imports the copied lines call; each reads the case's world from globalThis.G (judge.mjs)
HEADER = """import { basename, dirname, isAbsolute, join, sep } from 'node:path';
class WireError extends Error { constructor(text) { super(text.key); this.text = text; } }
class RestorePrepareError extends Error { constructor(_kind, text) { super(text.key); this.text = text; } }
function wire(key) { return { key }; }
function recordsBackupFingerprint(backup) { return backup.fingerprint; }
async function realpath(p) { return p; }
async function readdir(folder, _o) {
  const d = globalThis.G.dirs?.[folder];
  if (!d) throw new Error('ENOENT');
  return d.map(e => ({ name: e.name, isDirectory: () => e.dir }));
}
async function readManifestObject(path) {
  const m = globalThis.G.manifests?.[path];
  if (m === 'THROW') throw new Error('unreadable');
  return m ?? undefined;
}
function readFileSync(_p, _e) { const t = globalThis.G.last; if (t === undefined) throw new Error('ENOENT'); return t; }
function lastRestoreFile(d) { return join(d, 'last-restore.json'); }
function isWireText(_v) { return false; }
"""
EXPORTS = 'export { safeEntry, LEFTOVER, tagOutcome, insideData };\n'
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
# KD-1 (createdAt is ISO only) and KD-4 (format numbers saturate at 2^31-1); KD-2 / KD-3 live in pieces not judged here
KD = [('const at = Date.parse(createdAt);', 'const at = isoParse(createdAt);'),
      ('{ from: Number(match[1]), to: Number(match[2]) }',
       '{ from: Math.min(Number(match[1]), 2147483647), to: Math.min(Number(match[2]), 2147483647) }')]


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    parts = []
    for f, a, b, want, before, after in PIECES:
        if f not in texts:
            texts[f] = ((Path(args.lair_copy) / f).read_text() if args.lair_copy else
                        subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True,
                                       text=True, check=True).stdout).split('\n')
        piece = '\n'.join(texts[f][a - 1:b])
        got = hashlib.sha256(piece.encode()).hexdigest()[:16]
        assert got == want, (f, a, b, got)
        parts.append('\n'.join(x for x in (before, piece, after) if x))
    s = HEADER + '\n'.join(parts) + '\n' + EXPORTS
    (dst / 'restore.ts').write_text(s)
    for old, new in KD:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + ISO_PARSE + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


SHA = 'ab' + 'c' * 62
PATHS = ['', 'a', 'attachments', 'attachments/', 'attachments/x', 'attachments/x/y.png', 'outcomes/a', 'project-sources/a/b',
         'boards/c', 'boards/.c', 'boards/c/.', 'boards/c/..', 'boards//c', 'boards/c/', '/attachments/x', 'attachments/x\\y',
         'attachments/x\0y', 'attachment/x', 'archive/archive.sqlite', 'archive/archive.sqlite-wal', 'archive/files/ab/' + SHA,
         'archive/files/ac/' + SHA, 'archive/files/AB/' + SHA.upper(), 'archive/files/ab/' + SHA[:63], 'archive/files/ab/' + SHA + '0',
         'archive/files/ab/' + SHA + '/x', 'archive/x', 'archive', 'attachments/' + 'a' * 4084, 'attachments/' + 'a' * 4085,
         'attachments/' + '한' * 4084, 'attachments/' + '한' * 4085, 'attachments/' + '😀' * 2042, 'attachments/' + '😀' * 2043,
         'attachments/a..b', 'attachments/한글']
UPG = ['lair-backup-20261204-093000-format65-to-66', 'lair-backup-20261204-093000-format65-to-66-2',
       'lair-backup-20261204-093000-format65-to-66-', 'lair-backup-20261204-093000-format-to-66',
       'lair-backup-2026120-093000-format65-to-66', 'lair-backup-20261204-09300-format65-to-66', 'lair-backup-20261204-09300a-format65-to-66',
       'lair-backup-20261204-093000-format065-to-0066', 'lair-backup-20261204-093000-format2147483647-to-2147483648',
       'lair-backup-20261204-093000-format99999999999999999999-to-1', 'lair-backup-20261204-093000-format1-to-2-3-4',
       'Lair-backup-20261204-093000-format1-to-2', 'lair-backup-20261204-093000-format١-to-2', 'x', '']
IDS = ['0123abcd-0123-4567-89ab-0123456789ab', '0123ABCD-0123-4567-89AB-0123456789AB', '0123abcd-0123-4567-89ab-0123456789a',
       '0123abcd-0123-4567-89ab-0123456789abc', '0123abcd_0123-4567-89ab-0123456789ab', '0123abcg-0123-4567-89ab-0123456789ab',
       '', 'x']
DIRS = ['/d', '/Users/a/Lair Data', '/a/b/c', '/한글/데이터', '/x']
LEFT = ['.restore-old-20261204-093000', '.restore-staging-20261204-093000', '.restore-old-20261204-09300',
        '.restore-new-20261204-093000', '.restore-old-20261204-0930001', '.restore-old-2026120a-093000', 'restore-old-20261204-093000',
        '.restore-old-99999999-999999', '.restore-old-00000000-000000', '.restore-staging-20261204-093000 ']
OUT = ['restored', 'rolled-back', 'stuck', 'Restored', '', 5, None]
TIMES = ['2026-12-01T00:00:00.000Z', '2026-12-01T00:00:01Z', '2026-12-01T09:00:01+09:00', '2026-12-02', '2026-12-01T00:00Z',
         'Dec 1 2026', '2026-13-01', '', 'x', '2026-12-01T24:00:00Z']


def gen_job(r):
    job = r.choice(IDS[:2] + IDS)
    n = r.choice([0, 1, 2, 3, 4, 6])
    entries, manifests, names = [], {}, set()
    for k in range(n):
        frm, to = r.choice([60, 65, 66, 67]), r.choice([65, 66, 67])
        name = f'lair-backup-20261204-0930{k:02d}-format{frm}-to-{to}' if r.random() < 0.9 else r.choice(['x', 'lair-backup-1'])
        if name in names:
            continue
        names.add(name)
        entries.append({'name': name, 'dir': r.random() < 0.9})
        k2 = r.random()
        if k2 < 0.08:
            continue
        if k2 < 0.14:
            manifests[f'/d 갱신 전 백업/{name}/manifest.json'] = 'THROW'
            continue
        m = {'format': r.choice(['lair-next-records-backup'] * 5 + ['x', 5])}
        if r.random() < 0.95:
            m['createdAt'] = r.choice(TIMES[:4] * 3 + TIMES) if r.random() < 0.9 else 7
        if r.random() < 0.95:
            m['updateJob'] = job if r.random() < 0.6 else r.choice([IDS[0], IDS[1], 'other', 3])
        manifests[f'/d 갱신 전 백업/{name}/manifest.json'] = m
    g = {'manifests': manifests}
    if r.random() < 0.95:
        g['dirs'] = {'/d 갱신 전 백업': entries}
    else:
        g['dirs'] = {}
        entries = []
    return {'p': 'J', 'job': job, 'format': r.choice([65, 66, 67]), 'g': g}


def gen_cases():
    r = random.Random(args.seed)
    cs = [{'p': 'S', 'path': p, 'archive': a} for p in PATHS for a in (False, True)]
    cs += [{'p': 'U', 'name': n} for n in UPG] + [{'p': 'V', 'id': i} for i in IDS] + [{'p': 'F', 'dir': d} for d in DIRS]
    cs += [{'p': 'X', 'name': n} for n in LEFT]
    lasts = [None, 'not json', 'null', '5', '{}', '{"at":1}'] + [json.dumps({'at': 'a', 'ok': ok, 'outcome': o})
                                                              for ok in (True, False, 1, 'true') for o in OUT]
    cs += [{'p': 'R', 'g': {} if t is None else {'last': t}} for t in lasts]
    vals = ['UNDEF', None, 0, 'abc', {}, [], {'backupOutcome': 1}, {'backupOutcome': None}, {'x': 1}]
    ofs = ['UNDEF', None, {}, 'abc', {'backupOutcome': {'kind': 'x'}}, {'backupOutcome': {'kind': 1}}, {'backupOutcome': None},
           {'backupOutcome': 'str'}, {'backupOutcome': {}}]
    cs += [{'p': 'T', 'value': v, 'of': o} for v in vals for o in ofs]
    cs += [gen_job(r) for _ in range(args.random)]
    n_generated = len(cs)
    cs += fixed_judged()
    print(f'judged generated {n_generated}, fixed {len(cs) - n_generated}')
    return cs


# every text input with each U+0000..U+001F, `"`, `\\`, U+2028, U+2029, U+FEFF before and after it, and the empty text.
# A lone surrogate cannot be a Rust str: the host decides that before the entries (README "Gaps").
ODD = [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def odd(base):
    return [''] + [base + x for x in ODD] + [x + base for x in ODD]


def job_case(job=None, format=67, name='lair-backup-20261204-093000-format66-to-67', kind='lair-next-records-backup',
             created=TIMES[0], update='JOB', entries=1):
    job = IDS[0] if job is None else job
    es = [{'name': name, 'dir': True}] if entries else []
    m = {'format': kind, 'createdAt': created, 'updateJob': job if update == 'JOB' else update}
    return {'p': 'J', 'job': job, 'format': format,
            'g': {'dirs': {'/d 갱신 전 백업': es}, 'manifests': {f'/d 갱신 전 백업/{name}/manifest.json': m}}}


def fixed_judged():
    cs = []
    for p in odd('attachments/a'):
        cs += [{'p': 'S', 'path': p, 'archive': a} for a in (False, True)]
    cs += [{'p': 'S', 'path': p, 'archive': True} for p in odd('archive/archive.sqlite') + odd('archive/files/ab/' + SHA)]
    cs += [{'p': 'U', 'name': n} for n in odd(UPG[0])]
    cs += [{'p': 'V', 'id': i} for i in odd(IDS[0])]
    cs += [{'p': 'F', 'dir': '/a/d' + x} for x in ODD] + [{'p': 'F', 'dir': '/a/' + x + 'd'} for x in ODD]
    cs += [{'p': 'X', 'name': n} for n in odd(LEFT[0]) + odd(LEFT[1])]
    for o in odd('restored') + odd('rolled-back') + odd('stuck'):
        cs.append({'p': 'R', 'g': {'last': json.dumps({'at': 'a', 'ok': True, 'outcome': o})}})
    cs += [{'p': 'R', 'g': {'last': json.dumps({'at': a, 'ok': True, 'outcome': 'stuck'})}} for a in odd('a')]
    # inside the data folder: `/` and a child, data equal to the path, a sibling sharing the prefix
    pairs = [('/x', '/'), ('/', '/'), ('/', '/x'), ('/d', '/d'), ('/d/e', '/d'), ('/d/e', '/d/'), ('/d', '/d/'), ('/d/', '/d/'),
             ('/dx', '/d'), ('/dx/e', '/d'), ('/dx', '/d/'), ('/d', '/dx'), ('/d/e', '/d/e/f'), ('', ''), ('/d', ''), ('', '/d')]
    pairs += [(p, '/d') for p in odd('/d/e')] + [('/d/e', d) for d in odd('/d')]
    cs += [{'p': 'N', 'root': a, 'data': b} for a, b in pairs]
    gs = [('/b', '/b', 'f', 'f'), ('/b', '/b', 'f', 'g'), ('/b', '/c', 'f', 'f'), ('/b', '/c', 'f', 'g'), ('', '', '', ''),
          ('/b', '/b', '', 'f'), ('/b', '/b', 'f', '')]
    for x in odd('/b'):
        gs += [(x, '/b', 'f', 'f'), ('/b', x, 'f', 'f'), (x, x, 'f', 'f')]
    for x in odd('f'):
        gs += [('/b', '/b', x, 'f'), ('/b', '/b', 'f', x), ('/b', '/b', x, x)]
    cs += [{'p': 'G', 'path': a, 'planPath': b, 'fp': d, 'planFp': e} for a, b, d, e in gs]
    # STORE_VERSION 67: a backup upgraded from 66 / 67 is picked, from 68 is not
    cs += [job_case(name=f'lair-backup-20261204-093000-format{k}-to-67') for k in (65, 66, 67, 68)]
    cs += [job_case(job=j) for j in odd(IDS[0])]
    cs += [job_case(name=n) for n in odd('lair-backup-20261204-093000-format66-to-67') if n and '/' not in n]
    cs += [job_case(kind=k) for k in odd('lair-next-records-backup')]
    cs += [job_case(created=k) for k in odd(TIMES[0])]
    cs += [job_case(update=k) for k in odd(IDS[0])]
    cs.append(job_case(entries=0))
    return cs


def harness_line(cs):
    p = cs['p']
    if p == 'S':
        return f"S {hx(cs['path'])} {int(cs['archive'])}"
    if p in 'UX':
        return f"{p} {hx(cs['name'])}"
    if p == 'V':
        return f"V {hx(cs['id'])}"
    if p == 'N':
        return f"N {hx(cs['root'])} {hx(cs['data'])}"
    if p == 'G':
        return f"G {hx(cs['path'])} {hx(cs['planPath'])} {hx(cs['fp'])} {hx(cs['planFp'])}"
    if p == 'F':
        return f"F {hx(cs['dir'])}"
    if p == 'R':
        try:
            v = json.loads(cs['g']['last'])
        except (KeyError, ValueError):
            v = None
        if not isinstance(v, dict) or not isinstance(v.get('at'), str):
            return 'R 0 0 x'
        o = v.get('outcome')
        return f"R 1 {int(v.get('ok') is True)} {hx(o if isinstance(o, str) else '')}"
    if p == 'T':
        v, o = cs['value'], cs['of']
        bo = o.get('backupOutcome') if isinstance(o, dict) else None
        return (f"T {int(isinstance(v, (dict, list)))} {int(isinstance(v, dict) and 'backupOutcome' in v)} "
                f"{int(isinstance(bo, dict) and isinstance(bo.get('kind'), str))}")
    entries = cs['g']['dirs'].get('/d 갱신 전 백업', [])
    names, is_dir, hm, kinds, created, cstr, ups, ustr = [], [], [], [], [], [], [], []
    for e in entries:
        m = cs['g']['manifests'].get(f"/d 갱신 전 백업/{e['name']}/manifest.json")
        ok = isinstance(m, dict)
        m = m if ok else {}
        names.append(hx(e['name'])); is_dir.append(str(int(e['dir']))); hm.append(str(int(ok)))
        kinds.append(hx(m['format'] if isinstance(m.get('format'), str) else ''))
        created.append(hx(m['createdAt'] if isinstance(m.get('createdAt'), str) else ''))
        cstr.append(str(int(isinstance(m.get('createdAt'), str))))
        ups.append(hx(m['updateJob'] if isinstance(m.get('updateJob'), str) else ''))
        ustr.append(str(int(isinstance(m.get('updateJob'), str))))
    return ' '.join(['J', hx(cs['job']), str(cs['format'])] + [lst(x) for x in (names, is_dir, hm, kinds, created, cstr, ups, ustr)])


# hand-compared kinds (no Lair judge): boundary values of each decision fn
def hand_lines():
    r = random.Random(args.seed + 1)
    L = []
    strs = ['', 'ok', 'lair-next-records-backup', 'lair.sqlite', 'x']
    for _ in range(4000):
        a = [str(r.choice([0, 1, 50 * 1024 * 1024, 50 * 1024 * 1024 + 1])), *(str(r.random() < 0.85) for _ in range(2))]
        bit = lambda q=0.85: str(int(r.random() < q))
        L.append(' '.join(['M', str(r.choice([0, 1, 52428800, 52428801])), bit(0.9), bit(0.1), hx(r.choice(strs[1:3] * 4 + strs)),
                           bit(0.9), bit(0.9), hx(r.choice(['lair.sqlite'] * 4 + strs)), bit(0.9), bit(0.9), bit(0.9), bit(0.9),
                           hx(r.choice(['ok'] * 4 + strs)), bit(0.9), bit(0.9), str(r.choice([0, 65, 66, 67])), bit(0.5),
                           bit(0.9), hx(r.choice(['archive/archive.sqlite'] * 4 + strs)), bit(0.9), str(r.choice([0, 1, 2])), bit(0.9),
                           hx(r.choice(['ok'] * 4 + strs)), bit(0.9), hx(r.choice([SHA] * 3 + strs)), bit(0.9)]))
    for _ in range(2000):
        n = r.choice([0, 1, 2, 3])
        an = [hx(r.choice(['a', 'b', 'c'])) for _ in range(n)]
        bn = list(an) if r.random() < 0.6 else [hx(r.choice(['a', 'b', 'c'])) for _ in range(r.choice([0, 1, 2, 3]))]
        rows = [str(r.choice([0, 1, 5, -9223372036854775808, -9223372036854775807])) for _ in an]
        kind = [str(r.choice([0, 1, 1, 2])) for _ in an]
        sha = [hx(r.choice(['s', 't', ''])) for _ in an]
        brows = [str(r.choice([0, 1, 5])) for _ in bn]
        bsha = [hx(r.choice(['s', 't', ''])) for _ in bn]
        L.append(' '.join(['Q'] + [lst(x) for x in (an, rows, kind, sha, bn, brows, bsha)]))
    for p in PATHS:
        for a in (0, 1):
            for sz in (0, 1):
                for s in (SHA, SHA.upper(), SHA[:63], ''):
                    L.append(f'I {hx(p)} {sz} {hx(s)} {a}')
    big = [2 ** 53] * 6 + [0, 1, 2 ** 53 - 1]  # 512 * 2^53 == 2^62, the KD-3 cap (requires: each size <= 2^53)
    for _ in range(300):
        L.append('Y ' + lst([str(r.choice(big)) for _ in range(r.choice([0, 1, 2, 3, 511, 512, 513, 520, 600]))]))
    for k in (511, 512, 513):
        L.append('Y ' + lst([str(2 ** 53)] * k))
        L.append('Y ' + lst([str(2 ** 53)] * k + ['1']))
    for p in ['', '/', '/d', '/d/', 'd', '/d//e', '/d/./e', '/d/../e', '/d/.', '/d/..', '/d/e/', '/d\0e', '/..', '/.x', '//']:
        L.append(f'P {hx(p)}')
        for d in ['/d', '/d/', '/', '/de', '']:
            L.append(f'D {hx(p)} {hx(d)}')
    for rd in (0, 1, 2):
        for sw in (0, 1):
            for fa in (0, 1, 2):
                for rb in (0, 1):
                    L.append(f'A {rd} {sw} {fa} {rb}')
    parts = ['lair.sqlite', 'lair.sqlite-wal', 'lair.sqlite.new-1', 'lair.sqlitex', 'attachments', 'attachments-1', 'outcomes',
             'project-sources', 'boards', 'archive', 'archive.new-2', 'archivex', 'x', '']
    for p in parts:
        L.append(f'B {hx(p)}')
    for _ in range(300):
        L.append('C ' + lst([hx(r.choice(parts)) for _ in range(r.choice([0, 1, 3, 6]))]))
        L.append('O ' + lst([str(r.choice([0, 1, 2, 5, -1])) for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]))
    for n in LEFT + ['x', '.restore-old-20261204-093000/x']:
        for pe in (0, 1):
            for ls in (0, 1, 2):
                for d in (0, 1):
                    for lk in (0, 1):
                        for rs in (0, 1):
                            L.append(f'K {hx(n)} {pe} {ls} {d} {lk} {rs}')
    for o in ['restored', 'rolled-back', 'stuck', 'Restored', '', 'stuck ']:
        L.append(f'E {hx(o)}')
    n_generated = len(L)
    L += fixed_hand()
    print(f'hand-compared generated {n_generated}, fixed {len(L) - n_generated}')
    return L


def manifest_line(**kw):
    m = dict(raw=0, parsed=1, null=0, format='lair-next-records-backup', one=1, dbt=1, db='lair.sqlite', uvn=1, tt=1, fa=1,
             cs=1, integ='ok', match=1, miss=1, uv=67, arp=1, aro=1, arf='archive/archive.sqlite', aruvs=1, aruv=1, aris=1,
             ari='ok', arsz=1, arsha=SHA, arfs=1)
    m.update(kw)
    return ' '.join(['M'] + [hx(v) if isinstance(v, str) else str(v) for v in m.values()])


def table_line(a, b, head=None):
    """a: (name, rows, sha kind, sha); b: (name, rows, sha). head = (schema_same, version_same) makes a W line."""
    cols = [lst([hx(x[0]) for x in a]), lst([str(x[1]) for x in a]), lst([str(x[2]) for x in a]), lst([hx(x[3]) for x in a]),
            lst([hx(x[0]) for x in b]), lst([str(x[1]) for x in b]), lst([hx(x[2]) for x in b])]
    return ' '.join((['Q'] if head is None else ['W', str(head[0]), str(head[1])]) + cols)


def fixed_hand():
    L = [manifest_line()]
    for uv in (66, 67, 68):
        L.append(manifest_line(uv=uv))
        L.append(manifest_line(uv=uv, arp=0))
    L += [manifest_line(raw=52428800), manifest_line(raw=52428801), manifest_line(aruv=2), manifest_line(aruv=-1)]
    for key, base in (('format', 'lair-next-records-backup'), ('db', 'lair.sqlite'), ('integ', 'ok'),
                      ('arf', 'archive/archive.sqlite'), ('ari', 'ok'), ('arsha', SHA)):
        L += [manifest_line(**{key: t}) for t in odd(base)]
    one = [('t', 1, 1, 's')]
    dig = [('t', 1, 's')]
    L += [table_line([], []), table_line(one, []), table_line([], dig), table_line(one, dig)]
    for sc in (0, 1):
        for vs in (0, 1):
            L += [table_line(one, dig, (sc, vs)), table_line([], [], (sc, vs)), table_line(one, [], (sc, vs))]
    for t in odd('t'):
        L += [table_line([(t, 1, 1, 's')], dig), table_line(one, [(t, 1, 's')]), table_line([(t, 1, 1, 's')], [(t, 1, 's')])]
    for s in odd('s'):
        L += [table_line([('t', 1, 1, s)], dig), table_line([('t', 1, 1, s)], [('t', 1, s)])]
    for p in odd('attachments/a'):
        L.append(f'I {hx(p)} 1 {hx(SHA)} 0')
    L += [f'I {hx("attachments/a")} 1 {hx(s)} 0' for s in odd(SHA)]
    L += [f'P {hx(p)}' for p in odd('/d/e')]
    for p in odd('/d/e'):
        L.append(f'D {hx(p)} {hx("/d")}')
    for d in odd('/d'):
        L.append(f'D {hx("/d/e")} {hx(d)}')
    L += [f'D {hx(a)} {hx(b)}' for a, b in (('/x', '/'), ('/', '/'), ('/d', '/d'), ('/dx', '/d'), ('/d/e', '/d/'))]
    for part in ('lair.sqlite', 'attachments', 'outcomes', 'project-sources', 'boards', 'archive'):
        L += [f'B {hx(p)}' for p in odd(part)]
        L += ['C ' + lst([hx(p)]) for p in odd(part)]
    L += ['C _', 'O _', 'Y _', 'O 3,3,3', 'O 1,2,1,2,1,2']
    L += [f'K {hx(n)} 0 0 1 0 1' for n in odd(LEFT[0])]
    L += [f'E {hx(o)}' for o in odd('restored') + odd('rolled-back') + odd('stuck')]
    return L


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'restorerec', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/restorerec.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True,
                       env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    assert not any(x.startswith('ERR') or x.endswith('X') for e in expect for x in e), [e for e in expect if 'ERR' in str(e)][:3]
    hl = hand_lines()
    (WORK / 'cases.txt').write_text('\n'.join([harness_line(cs) for cs in cases] + hl) + '\n')
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    picked = sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'J' and e[1] != '-1')
    print(f'judged: {len(cases)} cases {kinds} ({picked} J cases pick a backup); hand-compared: {len(hl)} lines')
    return cases, expect, len(hl)


def compare(exe, cases, expect, nhand, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases) + nhand, (len(got), len(cases), nhand)
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
    for line in got[len(cases):]:
        h, s = line.split('\t')
        if h != s:
            diffs.append(('pruv', 'hand-compared', h, s))
    return (diffs, kd), None


def run_cases(cases, expect, nhand):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect, nhand)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        print(f'rs/{backend}: {len(cases) + nhand} lines, {len(diffs)} unexplained differences; ts != spec by kind: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1])[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('safe_len', 'if n == 0 || n > 16384 || utf16_len(path) > 4096 || path[0] == 47 {', 'if n == 0 || n > 4096 || path[0] == 47 {'),
    ('archive_db', 'if n == 22 && eq_range(path, 0, "archive/archive.sqlite", 0, 22) {', 'if n == 21 && eq_range(path, 0, "archive/archive.sqlite", 0, 21) {'),
    ('sha_prefix', '&& h2 == h0 && h3 == h1;', '&& h2 == h0;'),
    ('dot_part', 'if s == n || path[s] == 47 || path[s] == 46 {', 'if s == n || path[s] == 47 {'),
    ('bytes_cap', 'if s > 4611686018427387904 {', 'if s > 4611686018427387905 {'),
    ('uv_ceil', 'if m.uv_ceil > store_version() {', 'if m.uv_ceil >= store_version() {'),
    ('ar_newer', 'return 1;', 'return 2;'),
    ('ar_integrity', 'if !string_eq(m.ar_integrity, "ok") {', 'if false {'),
    ('rows_undef', 'if x.rows_kind != RowsKind::Undefined || x.sha_kind != ShaKind::Undefined {', 'if x.sha_kind != ShaKind::Undefined {'),
    ('upg_time', 'if digit_run(name, 21).end != 27 {', 'if digit_run(name, 21).end < 26 {'),
    ('upg_sat', 'if v > 2147483647 {', 'if v > 2147483648 {'),
    ('other_min', 'if at > n {', 'if at < n {'),
    ('from_ceil', '} else if nm.from <= store_version() {', '} else if true {'),
    ('best_tie', 'later = at > best_at;', 'later = at >= best_at;'),
    ('other_tie', 'if n > best_at {', 'if n >= best_at {'),
    ('to_format', 'if nm.to == format &&', 'if nm.to >= format &&'),
    ('order_stable', 'if b >= hi || (a < mid && ms[vec_get::<usize>(src, a)] >= ms[vec_get::<usize>(src, b)]) {', 'if b >= hi || (a < mid && ms[vec_get::<usize>(src, a)] > ms[vec_get::<usize>(src, b)]) {'),
    # LMAP-ZI: the changes of Lair dc75b4738 and the new record shapes
    ('store_version_66', 'return 67;', 'return 66;'),
    ('inside_no_sep_rule', 'if d > 0 && data[d - 1] == 47 {\n    return true;\n  }\n', ''),
    ('copy_ignores_schema', 'return schema_same && version_same && tables_match(a, b);', 'return version_same && tables_match(a, b);'),
    ('same_fingerprint_only', 'return string_eq(path, plan_path) && string_eq(fingerprint, plan_fingerprint);', 'return string_eq(fingerprint, plan_fingerprint);'),
    ('failed_gives_restored', 'return Some(ApplyResult { key: ResultKey::FailedRolledBack, outcome: Outcome::RolledBack, ok: false });',
     'return Some(ApplyResult { key: ResultKey::Restored, outcome: Outcome::Restored, ok: true });'),
]
# only a verifier diagnostic kills at compile time; a compiler that did not run or crashed is BROKEN
VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires'}


def run_mutants(cases, expect, nhand):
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
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            res, rerr = compare(exe, cases, expect, nhand, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names and order, loops per fn)
def run_structure():
    """the same fns in the same order (hand's iso helpers are the lib's ms_from_iso) and the same loop count per fn."""
    hand = (HERE / 'hand/restorerec.rs').read_text()
    root = ROOT.read_text()
    hf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', hand, re.M) if m not in ('days_from_civil', 'digits', 'iso_parse')]
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        ends = [x for x in (src.find('\nfn ', i + 1), src.find('\npub fn ', i + 1)) if x > 0]
        return src[i:min(ends) if ends else len(src)]
    # hand utf16_len is a `for`
    for f in [x for x in hf if x != 'utf16_len']:
        h, r = body(hand, f).count('while '), body(root, f).count('while ')
        if h != r:
            print(f'  {f}: hand loops {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def one_cell(exe, cell):
    """one cell in its own process: the harness line plus the process max RSS in bytes"""
    out = WORK / 'perf.line'
    with open(out, 'w') as f:
        p = subprocess.Popen([str(exe), 'perf', str(args.rounds), cell], stdout=f)
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'perf {cell} failed: {p.returncode}')
    j = json.loads(out.read_text())
    j['max_rss'] = usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)
    return j


def run_perf():
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        p = subprocess.run([str(exe), 'perf', '1'], capture_output=True, text=True, check=True)
        print(f'\nrs/{backend} perf, smoke (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; '
              f'allocs per round, peak heap bytes above the input, process max RSS bytes: pruv/hand)')
        for line in p.stdout.splitlines():
            name, n = line.split()
            h, j = one_cell(exe, name + '_hand'), one_cell(exe, name + '_pruv')
            print(f"  {name:<18} n={n:<7} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
                  f"time {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                  f"peak {j['peak_heap']}/{h['peak_heap']} rss {j['max_rss']}/{h['max_rss']} "
                  f"({j['max_rss'] / h['max_rss']:.3f}){'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)
            failed |= j['check'] != h['check']
    return failed


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect, nhand = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, nhand)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect, nhand)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
