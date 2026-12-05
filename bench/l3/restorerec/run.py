"""LMAP-EU runner: generated cases judged by Node on the Lair source lines at 5ee126a9 (judged kinds) or by the hand Rust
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
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5ee126a9'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/restore.ts and backup.ts at LAIR_COMMIT')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'

# (file, first line, last line, sha256[:16] of the lines joined by '\n'), in the order they are concatenated
PIECES = [
    ('src/backend/restore.ts', 17, 28, '77f1a4b136b9ea17'),    # PLAN .. LEFTOVER
    ('src/backend/restore.ts', 74, 84, '661a23c573364323'),    # safeEntry
    ('src/backend/restore.ts', 179, 204, '2d891cd16232e867'),  # findJobUpgradeBackup
    ('src/backend/restore.ts', 541, 548, 'cade7f1b34076007'),  # readLastRestore
    ('src/backend/backup.ts', 102, 110, 'ac233a7da92f2178'),   # tagOutcome, backupOutcomeOf
    ('src/backend/backup.ts', 519, 530, 'f3a61f2a5c1a3d35'),   # UPDATE_JOB_ID, upgradeBackupFolder, upgradeBackupName
]
# the imports the copied lines call; each reads the case's world from globalThis.G (judge.mjs)
HEADER = """import { basename, dirname, isAbsolute, join } from 'node:path';
const STORE_VERSION = 66;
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
EXPORTS = 'export { safeEntry, LEFTOVER, tagOutcome };\n'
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
    for f, a, b, want in PIECES:
        if f not in texts:
            texts[f] = ((Path(args.lair_copy) / f).read_text() if args.lair_copy else
                        subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True,
                                       text=True, check=True).stdout).split('\n')
        piece = '\n'.join(texts[f][a - 1:b])
        got = hashlib.sha256(piece.encode()).hexdigest()[:16]
        assert got == want, (f, a, b, got)
        parts.append(piece)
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
    return cs


def harness_line(cs):
    p = cs['p']
    if p == 'S':
        return f"S {hx(cs['path'])} {int(cs['archive'])}"
    if p in 'UX':
        return f"{p} {hx(cs['name'])}"
    if p == 'V':
        return f"V {hx(cs['id'])}"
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
    return L


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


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
                       .replace('@HAND@', str(HERE / 'hand/restorerec.rs')).replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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
    ('safe_len', 'if n == 0 || utf16_len(path) > 4096 || path[0] == 47 {', 'if n == 0 || len(path) > 4096 || path[0] == 47 {'),
    ('archive_db', 'if n == 22 && eq_range(path, 0, "archive/archive.sqlite", 0, 22) {', 'if n == 21 && eq_range(path, 0, "archive/archive.sqlite", 0, 21) {'),
    ('sha_prefix', '&& path[17] == path[14]\n      && path[18] == path[15];', '&& path[17] == path[14];'),
    ('dot_part', 'if s == n || path[s] == 47 || path[s] == 46 {', 'if s == n || path[s] == 47 {'),
    ('bytes_cap', 'if s > 4611686018427387904 {', 'if s > 4611686018427387905 {'),
    ('uv_ceil', 'if uv_ceil > store_version() {', 'if uv_ceil >= store_version() {'),
    ('ar_newer', 'if ar_uv > archive_version() {', 'if ar_uv > archive_version() + 1 {'),
    ('ar_integrity', 'if !string_eq(ar_integrity, "ok") {\n      return 3;', 'if false {\n      return 3;'),
    ('rows_undef', 'if a_rows[i] != 0 - 9223372036854775807 - 1 || a_sha_kind[i] != 0 {', 'if a_sha_kind[i] != 0 {'),
    ('upg_time', 'if run_end(name, 21) != 27 {', 'if run_end(name, 21) < 26 {'),
    ('upg_sat', 'if v > 2147483647 {', 'if v > 2147483648 {'),
    ('other_min', 'if !has_other || at > newest_other {', 'if !has_other || at < newest_other {'),
    ('from_ceil', '} else if nm / TWO31 <= store_version() && (best < 0 || at > best_at) {', '} else if (best < 0 || at > best_at) {'),
    ('best_tie', '} else if nm / TWO31 <= store_version() && (best < 0 || at > best_at) {', '} else if nm / TWO31 <= store_version() && (best < 0 || at >= best_at) {'),
    ('other_tie', 'if best >= 0 && (!has_other || newest_other <= best_at) {', 'if best >= 0 && (!has_other || newest_other < best_at) {'),
    ('to_format', 'nm % TWO31 == format', 'nm % TWO31 >= format'),
    ('order_stable', 'ms[vec_get::<i64>(src, a)] >= ms[vec_get::<i64>(src, b)]', 'ms[vec_get::<i64>(src, a)] > ms[vec_get::<i64>(src, b)]'),
]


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
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, nhand, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names and order, loops per fn)
def run_structure():
    """the same fns in the same order (hand's iso helpers are the lib's ms_from_iso; hand's digit_run is root's run_end /
    run_value pair) and the same loop count per pub fn."""
    hand = (HERE / 'hand/restorerec.rs').read_text()
    root = ROOT.read_text()
    hf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', hand, re.M) if m not in ('days_from_civil', 'digits', 'iso_parse', 'digit_run')]
    rf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', root, re.M) if m not in ('run_end', 'run_value')]
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        ends = [x for x in (src.find('\nfn ', i + 1), src.find('\npub fn ', i + 1)) if x > 0]
        return src[i:min(ends) if ends else len(src)]
    for f in [x for x in hf if x not in ('upgrade_name',)]:
        h, r = body(hand, f).count('while '), body(root, f).count('while ')
        if h != r:
            print(f'  {f}: hand loops {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in ('1000', '100000'):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for lane, n in (('safe_entry', 100000), ('upgrade_name', 100000), ('job_backup_pick', 1000)):
            j, h = rows[(lane + '_pruv', n)], rows[(lane + '_hand', n)]
            print(f"  {lane:<16} n={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                  f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
    run_perf()
sys.exit(1 if failed else 0)
