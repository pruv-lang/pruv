"""LMAP-EL runner: generated cases (boundaries, fixed and random) judged by Node on the pinned Lair lines, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a perf smoke (time and memory) against hand.
Judged Lair files: src/backend/output-folder.ts (saveRootScope, outputFolderPath, OutputFolderInput, OutputFolderResult,
prepareOutputFolder, prepareSessionOutputFolder, runFoldersOf, delegationBase, previousOutputFolder),
src/backend/path-compare.ts (PathComparison, PathPlatform, comparePaths, samePath, windowsForm, insideKey, withinKey,
withinPath), src/backend/chat-folder.ts (CHAT_FOLDER_PARENT, LEGACY_CHAT_FOLDER_PARENT),
src/backend/project-folders.ts (FOLDER_ENGINES), src/backend/worktrees.ts (WORKTREE_FOLDER),
src/shared/contracts.ts (REQUEST_MODES).
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
       run.py --hand-only   (dev: judge the hand alone, @SOL@ = hand)
The Lair repo is $LAIR_REPO (default ~/Projects/lair)."""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding the judged Lair files at LAIR_COMMIT')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The Lair lines judged: (path, first, last, sha256 of those lines at LAIR_COMMIT). In order: the five constants
# output-folder.ts imports; path-compare.ts comparePaths / samePath and comparableForm .. withinPath; output-folder.ts
# OUTPUT_FOLDER_PARENT .. outputFolderPath, overlaps, inChatFolders / applies, prepareOutputFolder, runFoldersOf ..
# previousOutputFolder. Not loaded: imports, the input / result types, PROBLEM / missingProblem (wire texts),
# real / sound (fs), prepareSessionOutputFolder; PRELUDE stands in.
RANGES = [
    ('src/backend/chat-folder.ts', 13, 13, '6c9f479be15bef69c46c74143154885e0ffb31b1fe1c8808285a21b7273f214b'),
    ('src/backend/chat-folder.ts', 15, 15, '5c4a61c683218c475ddaed8cb637eb905e38e823a994a08601a9de5d89899b89'),
    ('src/backend/project-folders.ts', 115, 115, 'd5687ba531190a27189df17492518fbab5fb4d077ff76fbdcdb35eb6cd922d52'),
    ('src/backend/worktrees.ts', 24, 24, 'c191e9fb3eec4641e086358d5f5946825ff6af11a250f9e63c218e8a2020e70c'),
    ('src/shared/contracts.ts', 135, 135, 'b09cfc061a043a3d0ae619eb4361f94ea74dcf3d0c861ff105a74f3eb9a54592'),
    ('src/backend/path-compare.ts', 33, 48, '311296ae0ba2fdddbe8d17ba59a32435236860bcc4c0e6ba7ac9c249a0936a4e'),
    ('src/backend/path-compare.ts', 76, 108, 'd0c0c2afc62f0b7f38fed5316f41bc4b45af6aed07689f2ae78247bc23237a19'),
    ('src/backend/output-folder.ts', 12, 25, 'db65f04e00583ad9369c1402e4c1b5839f826daf54e9ce6adb73585009c96a00'),
    ('src/backend/output-folder.ts', 65, 66, 'e14b955f6064df58e0d571a3bf65d905d33f50aab2160385382906224f1c7fc3'),
    ('src/backend/output-folder.ts', 70, 79, '69b8b43a95804213ff1206f35922c2bcd93b447081bfe0fd0d317cfbd41f92a2'),
    ('src/backend/output-folder.ts', 86, 124, 'a5383566e076d0ff6f59869775e2d1ceb10f98227dad946d4cf45e05df73dad0'),
    ('src/backend/output-folder.ts', 134, 159, 'aeac4ae5218243f4b95581ba17b8f1abf1e30395c6e4553c9d4f17ab13552785'),
]
# Single lines the port's rules edit: (path, line, sha256 of the line).
CUT_LINE = ('src/backend/output-folder.ts', 24, '11f6bd74d3a36093d0792183e9f1ce0d4eab77b1cfa579ed85a215847cd57f13')
KEY_LINE = ('src/backend/path-compare.ts', 106, '8cca32fdb95e33f12074c1f21d262420db08da5c3bce93637ab144a327a7cfb7')

# Host stand-ins for the lines not loaded. windowsForm is not reached (the judge runs darwin and linux only).
# real / sound / mkdir read a per-case fs world (setWorld): real(p) is the mapped path or p, sound(p) is set
# membership, mkdir(p) rejects with EACCES for a failing path and EEXIST otherwise (the TS catch passes EEXIST).
PRELUDE = r'''import { posix, win32 } from 'node:path';
let PLATFORM = 'darwin';
const process = { get platform() { return PLATFORM; } };
const basename = (p: string) => posix.basename(p);
const join = (...parts: string[]) => posix.join(...parts);
const resolve = (...parts: string[]) => posix.resolve(...parts);
const windowsForm = (path: string): string | null => path;
const PROBLEM = { text: 'P' };
const missingProblem = (path: string) => ({ text: 'M' + path });
let REAL = new Map<string, string>();
let SOUND = new Set<string>();
let MKFAIL = new Set<string>();
export function setWorld(real: [string, string][], sound: string[], mkfail: string[]) { REAL = new Map(real); SOUND = new Set(sound); MKFAIL = new Set(mkfail); }
const real = async (path: string): Promise<string> => REAL.has(path) ? REAL.get(path)! : path;
async function sound(path: string, below: string): Promise<boolean> { return SOUND.has(path); }
const mkdir = async (path: string) => { const e: any = new Error(path); e.code = MKFAIL.has(path) ? 'EACCES' : 'EEXIST'; throw e; };
const cut16 = (s: string, n: number) => { const t = s.slice(0, n); const c = t.charCodeAt(t.length - 1); return c >= 0xd800 && c <= 0xdbff ? t.slice(0, -1) : t; };'''

def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lines_of(path, first, last, digest):
    text = '\n'.join(source_text(path).split('\n')[first - 1:last])
    if hashlib.sha256(text.encode()).hexdigest() != digest:
        raise RuntimeError(f'{path} {first}-{last} is not the text of {LAIR_COMMIT}')
    return text


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT), spec.ts = lair.ts with the port's rules (README KD rows):
    KD-1 a cut never splits a surrogate pair; KD-2 a relative path is outside (no cwd); KD-3 no NFC (darwin -> linux
    compare, LG-19)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    s = PRELUDE + '\n\n' + '\n\n'.join(lines_of(*row) for row in RANGES) + '\nexport { applies };\n'
    print(f'source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    (dst / 'lair.ts').write_text(s)
    cut = lines_of(CUT_LINE[0], CUT_LINE[1], CUT_LINE[1], CUT_LINE[2])
    cut_new, count = re.subn(r'(\w+)\.slice\(0, (\d+)\)', r'cut16(\1, \2)', cut)
    assert count == 2, count
    key = lines_of(KEY_LINE[0], KEY_LINE[1], KEY_LINE[1], KEY_LINE[2])
    edits = [(cut, cut_new),
             (key, "  if (!root.startsWith('/') || !path.startsWith('/')) return false;\n" + key),
             ("let PLATFORM = 'darwin';", "let PLATFORM = 'linux';")]
    for old, new in edits:
        assert s.count(old) == 1, old[:40]
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def hex_list(items):
    return ','.join('k' + s.encode('utf-8').hex() for s in items) if items else '-'


E = '😀'
NFD = 'é'
SEGS = ['w', 'Lair Chats', 'Lair 대화', 'Lair Outputs', '.lair-worktrees', '..', '.', '', 'a', 'x y', NFD, 'é', E,
        '2026-12-05 abcdefgh', 'W', 'lair chats']
ROOTS = ['/w', '/w/', '/Users/me/Lair', '/', '/w/../w', '/w/./', '/w/Lair Chats', '/w/Lair Outputs', 'rel/w', '',
         '/' + NFD, '/é', '/W', '//w', '/w/Lair Chats/s']
STAMPS = ['2026-12-05T01:02:03.000Z', '', 'short', '2026-12-0' + E, E * 6, '가나다라마바사아자차카', 'a/b/../c', '..',
          'x' * 20, '2026-12-05', '123456789' + E, '/abs/x', '. ']
IDS = ['4587db90-1234-5678', '', 'ab', '1234567' + E, '/../..', '가' * 10, 'abcdefgh', 'abc/defgh', E * 5, '..']


def r_path(r, abs_=True):
    n = r.randint(0, 4)
    p = '/'.join(r.choice(SEGS) for _ in range(n))
    if abs_ or r.random() < 0.8:
        p = r.choice(['/w/', '/', '/Users/me/Lair/', '/data/', '//', '/w/Lair Outputs/']) + p
    if r.random() < 0.15:
        p += '/'
    return p


def out_name(created, sid):
    # outputFolderPath for clean inputs (no '/' or dots and no cut surrogate): only used to aim the fs world
    return f'Lair Outputs/{created[:10]} {sid[:8]}'


def fixed_cases():
    """Inputs the random generators rarely make; counted apart."""
    cases = []
    at = '2026-12-05T01:02:03.000Z'

    def out(root, sid, stamp):
        cases.append(dict(p='O', root=hx(root), sid=hx(sid), at=hx(stamp)))

    def inside(a, b):
        cases.append(dict(p='I', a=hx(a), b=hx(b)))

    def scope(o, t, path):
        cases.append(dict(p='S', o=hx(o), t=hx(t), path=hx(path)))

    def folders(has, items, output):
        cases.append(dict(p='R', has=has, folders=hex_list(items), out=hx(output)))

    def last(turns):
        cases.append(dict(p='V', turns=hex_list(turns)))

    def deleg(turns, sid, stamp, target):
        cases.append(dict(p='D', turns=hex_list(turns), sid=hx(sid), at=hx(stamp), proj=hx('/w/proj'), target=hx(target)))

    for n in range(32):
        ch = chr(n)
        out('/w' + ch, 'ab' + ch + 'cdefghij', ch + at)
        out(ch, ch, ch)
        inside('/w' + ch, '/w' + ch + '/x')
        inside('/w', '/w' + ch)
        scope('/o' + ch, '', '/o' + ch + '/Lair Outputs/x')
        scope(ch, ch, '/' + ch)
        folders(1, [ch], ch)
        last([ch, ''])
        own = '/o/' + out_name(at, 'ab' + ch + 'cdefgh')
        deleg([own], 'ab' + ch + 'cdefgh', at, own + '/' + ch)
    for root in ['', '/', '//', '///']:
        out(root, 'abcdefgh', at)
        scope(root, root, '/Lair Outputs/x')
        scope(root, root, '/.lair-worktrees')
        for other in ['', '/', '//', '/a']:
            inside(root, other)
            inside(other, root)
    for items in [[], ['/a'], [''], ['', '', '']]:
        for output in ['', '/o']:
            folders(1, items, output)
            folders(0, items, output)
        last(items)
        deleg(items, 'abcdefgh', at, '/a')
    for engine in range(-1, 13):
        for mode in range(4):
            cases.append(dict(p='A', off=0, ws=hx('/w'), mode=mode, engine=engine, temp=0, term=0, assist=0, part=0))
    # a 4-byte character before, at and after each cut
    for k in (6, 7, 8):
        out('/w', 'x' * k + E + 'tail', at)
    for k in (8, 9, 10):
        out('/w', 'abcdefgh', 'x' * k + E + 'tail')
    # prepareOutputFolder: every verdict of every staged fn and every stage
    exp = '/w/Lair Outputs/2026-12-05 abcdefgh'
    parent = '/w/Lair Outputs'

    def prepare(project='/proj', data='/data', origin='', extras=(), turns=(), chat=0, sound=('/w', parent, exp),
                mkfail=(), has_or=0, oroot='', engine=1, mode=2, ws='/w'):
        cases.append(dict(p='P', off=0, mode=mode, engine=engine, ws=hx(ws), hor=has_or, oroot=hx(oroot), data=hx(data),
                          proj=hx(project), origin=hx(origin), extras=hex_list(list(extras)), sid=hx('abcdefgh'),
                          at=hx(at), turns=hex_list(list(turns)), chat=chat, rk='-', rv='-',
                          sound=hex_list(list(sound)), mkfail=hex_list(list(mkfail))))

    prepare()
    prepare(ws='')
    for engine in range(13):
        prepare(engine=engine)
    for mode in range(4):
        prepare(mode=mode)
    prepare(project='/w/Lair Chats/c')
    prepare(project='/w', chat=1)
    prepare(project='/w', chat=0)
    prepare(sound=())
    prepare(has_or=1, oroot='/ext', sound=())
    prepare(has_or=1, oroot='', sound=())
    prepare(turns=[exp], sound=(exp,))
    prepare(turns=[exp], sound=(), has_or=1, oroot='/ext')
    prepare(data=exp + '/d')
    prepare(project=exp)
    prepare(origin=exp)
    prepare(extras=['/e1', exp + '/e'])
    prepare(extras=[''])
    prepare(sound=('/w',))
    prepare(sound=('/w', parent))
    prepare(mkfail=(parent,))
    prepare(mkfail=(exp,))
    return cases


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # applies: every flag alone and random mixes
    base = dict(p='A', off=0, ws=hx('/w'), mode=2, engine=1, temp=0, term=0, assist=0, part=0)
    cases.append(dict(base))
    for k, v in [('off', 1), ('ws', '-'), ('mode', 0), ('mode', 1), ('mode', 3), ('engine', 0), ('engine', 8),
                 ('engine', 7), ('engine', -1), ('temp', 1), ('term', 1), ('assist', 1), ('part', 1)]:
        cases.append({**base, k: v})
    for _ in range(args.random // 10):
        cases.append(dict(p='A', off=int(r.random() < .2), ws=r.choice([hx('/w'), '-', hx('rel')]), mode=r.randint(0, 3),
                          engine=r.randint(-1, 8), temp=int(r.random() < .2), term=int(r.random() < .2),
                          assist=int(r.random() < .2), part=int(r.random() < .2)))
    # outputFolderPath
    for root in ROOTS:
        for st in STAMPS:
            cases.append(dict(p='O', root=hx(root), sid=hx(r.choice(IDS)), at=hx(st)))
    for sid in IDS:
        cases.append(dict(p='O', root=hx('/w'), sid=hx(sid), at=hx(STAMPS[0])))
    # withinPath
    for a in ROOTS:
        for b in ROOTS:
            cases.append(dict(p='I', a=hx(a), b=hx(b)))
    for _ in range(args.random // 3):
        a = r_path(r, False)
        b = a + '/' + r_path(r, False).lstrip('/') if r.random() < .4 else r_path(r, False)
        cases.append(dict(p='I', a=hx(a), b=hx(b)))
    # saveRootScope
    for o in ['', '/o', 'rel', '/o/', '/w']:
        for t in ['', '/t', 'rel', '/w']:
            for path in ['/o/Lair Outputs', '/o/Lair Outputs/x', '/t/.lair-worktrees/a', '/w/Lair Outputs/z',
                         '/w/.lair-worktrees', '/o/Lair Outputsx', 'rel/Lair Outputs/x', '/o/./Lair Outputs/../Lair Outputs/q', '']:
                cases.append(dict(p='S', o=hx(o), t=hx(t), path=hx(path)))
    for _ in range(args.random // 10):
        cases.append(dict(p='S', o=hx(r.choice(['', '/o', '/w', r_path(r)])), t=hx(r.choice(['', '/t', '/w', r_path(r)])),
                          path=hx(r_path(r, False))))
    # runFoldersOf, previousOutputFolder
    for folders in [None, [], [''], ['/a'], ['/a', '/b', ''], ['', '']]:
        for out in ['', '/o']:
            cases.append(dict(p='R', has=int(folders is not None), folders=hex_list(folders or []), out=hx(out)))
    for turns in [[], [''], ['/a'], ['/a', ''], ['', '/a', ''], ['/a', '/b'], ['', '', '']]:
        cases.append(dict(p='V', turns=hex_list(turns)))
    for _ in range(args.random // 20):
        cases.append(dict(p='V', turns=hex_list([r.choice(['', '', '/a', '/b/c']) for _ in range(r.randint(0, 6))])))
    # delegationBase
    for _ in range(args.random // 4):
        sid, at = r.choice(IDS), r.choice(STAMPS)
        own = r.choice(['/w', '/o', '/w/x/']) + '/' + out_name(at, sid) + r.choice(['', '/', '//'])
        prev = r.choice([own, own, '', '/w/Lair Outputs/other', r_path(r), 'rel/' + out_name(at, sid)])
        turns = r.choice([[prev], [prev, ''], ['', prev], [prev, '/x'], []])
        target = r.choice([prev, prev + '/sub', prev + '/../x', '/w', r_path(r), 'rel', ''])
        cases.append(dict(p='D', turns=hex_list(turns), sid=hx(sid), at=hx(at), proj=hx('/w/proj'), target=hx(target)))
    # prepareOutputFolder with an fs world
    for _ in range(args.random):
        cases.append(p_case(r))
    fixed = fixed_cases()
    print(f'cases: {len(cases)} boundary and random (seed {args.seed}), {len(fixed)} fixed')
    return cases + fixed


def p_case(r):
    root = r.choice(['/w', '/w', '/Users/me/Lair', '/w/'])
    has_or = r.random() < .4
    out_root = r.choice(['/ext', '', '/w', '/w/sub', '/data']) if has_or else ''
    sid, at = r.choice(['4587db90abc', 'abcdefgh', 'x']), r.choice(['2026-12-05T01:02:03Z', '2026-01-01'])
    base = out_root if has_or else root
    exp = base.rstrip('/') + '/' + out_name(at, sid)
    project = r.choice(['/proj', root, root + '/Lair Chats/c', root + '/Lair 대화/c', '/w/' + NFD, exp, exp + '/in',
                        '/ext', root.rstrip('/') + '/Lair Outputs'])
    data = r.choice(['/data', '/data', exp + '/d', '/w', base])
    origin = r.choice(['', '', '/orig', exp, base])
    extras = r.sample(['/e1', '/e2', exp + '/e', '/w', '/w/Lair Outputs'], r.randint(0, 3))
    prev = r.choice(['', exp, '/old/Lair Outputs/' + out_name(at, sid)[13:], '/old/other', exp + '/'])
    turns = r.choice([[], [prev], [prev, ''], ['/zz', prev]])
    cands = [root, base, out_root, prev, exp, base.rstrip('/') + '/Lair Outputs', project, data, origin] + extras
    real = [(p, r.choice(['/real' + p, root, exp, '/data', '/proj', p.upper()])) for p in cands if p and r.random() < .1]
    sound = [p for p in cands if p and r.random() < .8]
    mkfail = [p for p in cands if p and r.random() < .05]
    return dict(p='P', off=int(r.random() < .05), mode=2 if r.random() < .95 else 1, engine=r.choice([1, 2, 7, 7, 0]),
                ws=hx(root if r.random() < .97 else ''), hor=int(has_or), oroot=hx(out_root), data=hx(data),
                proj=hx(project), origin=hx(origin), extras=hex_list(extras), sid=hx(sid), at=hx(at),
                turns=hex_list(turns), chat=int(r.random() < .5),
                rk=hex_list([k for k, _ in real]), rv=hex_list([v for _, v in real]), sound=hex_list(sound),
                mkfail=hex_list(mkfail))


ORDER = {'A': 'off ws mode engine temp term assist part', 'O': 'root sid at', 'I': 'a b', 'S': 'o t path',
         'R': 'has folders out', 'V': 'turns', 'D': 'turns sid at proj target',
         'P': 'off mode engine ws hor oroot data proj origin extras sid at turns chat rk rv sound mkfail'}


def harness_line(cs):
    return ' '.join([cs['p']] + [str(cs[k]) for k in ORDER[cs['p']].split()])


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv (its folder gets form.pruv). Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if args.hand_only:
        sol = {'rs': str(out / 'hand_sol.rs'), 'll': None}
        Path(sol['rs']).write_text(f'#[path = "{HAND}/form.rs"] mod form;\n' + (HAND / 'outfolder.rs').read_text()
                                   .replace('use super::form;', ''))
    else:
        root = root or ROOT
        if root != ROOT:
            shutil.copy(HERE / 'form.pruv', Path(root).parent / 'form.pruv')
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'outfolder', str(out))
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
        if isinstance(v, str) and k != 'p':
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
            print('  DIFF', lane, str(show(cs))[:400], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
        if args.hand_only:
            break
    return failed


# ---------------------------------------------------------------- mutants
# (name, old, new): each old text is in root.pruv once.
MUTANTS = [
    ('engine_gemini_in', 'return e != Engine::Gemini && ', 'return '),
    ('engine_kiro_out', 'e != Engine::Cursor; }', 'e != Engine::Cursor && e != Engine::Kiro; }'),
    ('utf16_pair_one_unit', '    let mut n: usize = 2;', '    let mut n: usize = 1;'),
    ('base_end_no_trim', '  while e > 1 && p[e - 1] == 47', '  while false && p[e - 1] == 47'),
    ('chat_parent_text', 'join(real_root, "Lair Chats")', 'join(real_root, "Lair Chat")'),
    ('base_missing_as_problem', 'return Verdict::Missing;\n', 'return Verdict::Problem;\n'),
    ('origin_check_off', 'if len(origin) > 0 && overlaps(expected_real, origin)', 'if false && overlaps(expected_real, origin)'),
    ('prev_index_first', 'if len(vec_get::<String>(folders, k - 1)) > 0 {', 'if len(vec_get::<String>(folders, k - 1)) > 0 && k == 1 {'),
    ('caught_goes', 'Stage::Caught => { return Verdict::Problem; }', 'Stage::Caught => { return Verdict::Go; }'),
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
def measure(exe, cell, lane):
    """one process per lane, so its max RSS is its own"""
    output = WORK / 'perf-result.json'
    with output.open('w') as stream:
        pid = os.fork()
        if pid == 0:
            try:
                os.dup2(stream.fileno(), 1)
                os.execv(exe, [str(exe), 'perf', str(args.rounds), cell, lane])
            finally:
                os._exit(127)
        _, status, usage = os.wait4(pid, 0)
    if os.waitstatus_to_exitcode(status):
        raise RuntimeError(f'smoke child failed: {cell}/{lane}, status {status}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return dict(json.loads(output.read_text()), max_rss_kib=rss)


def run_perf():
    machine = 'PC Linux' if sys.platform.startswith('linux') else 'local macOS (off-gate)'
    print(f'smoke, {machine}, {args.rounds} rounds, ratio = Pruv / hand')
    failed = False
    rows, over = {}, []
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        for cell in ['ofp', 'verdict', 'prev_m', 'prev_l', 'deleg']:
            hand, pruv = measure(exe, cell, 'hand'), measure(exe, cell, 'pruv')
            keys = ('median_ns', 'allocs_per_round', 'peak_heap', 'max_rss_kib')
            ratios = {k: round(pruv[k] / hand[k], 3) if hand[k] else (None if pruv[k] else 1.0) for k in keys}
            exceeded = [k for k, x in ratios.items() if x is None or x > 1.0]
            if exceeded:
                over.append((cell, f'rs/{backend}', exceeded))
            failed |= hand['check'] != pruv['check']
            rows[f'rs/{backend} {cell}'] = dict(hand=hand, pruv=pruv, ratios=ratios)
            print(f'rs/{backend} {cell} hand {json.dumps(hand)}\n    pruv {json.dumps(pruv)}\n    ratios {json.dumps(ratios)}'
                  f"{'' if hand['check'] == pruv['check'] else '  CHECK MISMATCH'}", flush=True)
    print('over 1.0x:', over)
    (WORK / 'perf.json').write_text(json.dumps(dict(cells=rows, over=over), indent=2))
    return failed


# Language-forced differences in the two copied files (as in bench/l3/partview and bench/l3/paths).
STD_EQUIV = ('fold_eq', 'eq_ignore_ascii_case')  # form.pruv only: std's str::eq_ignore_ascii_case
FORCED = {('form.pruv', 'windows_form'): 'to_ascii_uppercase is two pushes in two branches',
          ('root.pruv', 'normalize'): 'a text chosen by value is two returns'}


def check_structure():
    """root.pruv against the hand: the same types (member names and types) and fns in file order, and per fn the same
    count of loops, pushes and fresh strings."""
    diffs, nf, nt = 0, 0, 0
    for pruv, hand in (('root.pruv', 'outfolder.rs'), ('form.pruv', 'form.rs')):
        h = re.sub(r'//[^\n]*', '', (HAND / hand).read_text())
        p = re.sub(r'//[^\n]*', '', (HERE / pruv).read_text())

        def types(src):
            out = []
            for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
                out.append((kind, name, tuple(' '.join(m.replace('pub ', '').split()) for m in body.split(',') if m.strip())))
            return out

        def fns(src):
            return [n for n in re.findall(r'^(?:pub )?fn (\w+)', src, re.M) if n not in STD_EQUIV]

        def shape(src, name, patterns):
            body = re.search(rf'^(?:pub )?fn {name}\b.*?^}}', src, re.M | re.S).group(0)
            return tuple(len(re.findall(x, body, re.M)) for x in patterns)

        ht, pt, hf, pf = types(h), types(p), fns(h), fns(p)
        nf, nt = nf + len(hf), nt + len(ht)
        if ht != pt:
            diffs += 1
            print(f'{pruv}: types differ:\n hand {ht}\n pruv {pt}')
        if hf != pf:
            diffs += 1
            print(f'{pruv}: fns differ:\n hand {hf}\n pruv {pf}')
        for name in (n for n in hf if n in pf):
            a = shape(h, name, (r'^\s*(?:while|for) ', r'\.push(?:_str)?\(', r'String::from\(|String::new\(\)|\.to_owned\(\)|\.to_string\(\)'))
            b = shape(p, name, (r'^\s*while ', r'vec_push::|string_push\w*\(', r'string_from\(|string_new\(\)'))
            if a != b and (pruv, name) not in FORCED:
                diffs += 1
                print(f'  {pruv} {name}: hand loops/pushes/strings {a}, pruv {b}')
    forced = '; '.join(f'{f} {n}: {why}' for (f, n), why in FORCED.items())
    print(f'structure diff vs hand: {diffs} ({nf} fns, {nt} types); language-forced: {forced}; std equivalents in '
          f'form.pruv only: {", ".join(STD_EQUIV)}')
    return bool(diffs)


failed = False if args.hand_only or args.only not in (None, 'structure', 'cases') else check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants') and not args.hand_only:
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
