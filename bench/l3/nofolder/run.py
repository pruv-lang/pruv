"""LMAP-BU runner: generated cases (boundaries + random) judged by Node on the Lair source at e148099a
(src/backend/no-folder.ts, and the two names of src/shared/no-folder-names.ts), hand Rust and Pruv compared on rs/rust
and rs/llvm; mutants of root.pruv; a structure check; the M / L perf cells against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'e148099a'
NF = 'src/backend/no-folder.ts'
NAMES = 'src/shared/no-folder-names.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells (README "Perf")')
ap.add_argument('--lair-copy', help=f'a folder holding {NF} and {NAMES} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/nofolder.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n', the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass. The
# imports (l5-11) are not copied: GLUE stands in for them.
RANGES = [
    (NF, 13, 40, '027648e81f7c56d5', '/** 대화 번호를 그대로 폴더 이름으로 쓸 수 있는 모양. 이 모양이 아니면 해시로 바꾼다. */'),  # FOLDER_NAME .. chatKey
    (NF, 42, 49, '6d991e15af7a26a5', '/** 뿌리 중립 폴더의 정본 경로(동기). 처음 한 번만 만들고 그 뒤는 기억한 값을 쓴다. 앱 시작 때 불러 넓은 범위 등록을 해 둔다. */'),  # noFolderRoot
    (NF, 84, 140, '8fbc07d942fb322b', '/**'),  # rootCandidate, isNoFolderPath, noFolderCanonical, rebaseNoFolder
    (NF, 171, 189, '25ff24e53ef07afe', '/** 삭제 뒷정리용: 이 대화의 중립 폴더를 지운다. 계산한 경로가 뿌리 바로 아래일 때만 지우고, 뿌리 자체·뿌리 밖은 지우지 않는다. 폴더가 없으면 조용히 넘어간다. */'),  # removeNoFolder, withoutFolderPlace
    (NAMES, 4, 5, '916a6c3827f42c94', '/** 앱 데이터 폴더 아래 대화별 중립 폴더들의 뿌리 이름. 대화 폴더는 <데이터 폴더>/no-folder-chats/<대화 폴더 이름> 이다. */'),
    (NAMES, 7, 8, '9dbe101cf27f6983', '/** B-1029 전 모든 폴더 없는 대화가 함께 쓰던 공용 중립 폴더 이름(<데이터 폴더>/no-folder-cwd). 옛 기록·예약을 알아보는 데만 쓴다. */'),
]
# Glue after the judged lines, in place of the imports (no node:crypto / node:fs / node:path / broad-scope is loaded).
# createHash returns the digest `setHash` set; join is `J(a,b)` (or `a/b` after setJoin(true)), resolved is `R(p)`,
# dirname / basename cut at the last '/'; inside records its first argument and answers false; mkdirSync throws (no
# case reaches it); rm records the path. The module-private names are exported.
GLUE = '''let HASH = '';
let SLASH = false;
let INSIDE: string[] = [];
let REMOVED: string[] = [];
const createHash = (_alg: string) => ({ update: (_v: string) => ({ digest: (_e: string) => HASH }) });
const join = (a: string, b: string) => (SLASH ? a + '/' + b : 'J(' + a + ',' + b + ')');
const resolved = (p: string) => 'R(' + p + ')';
const dirname = (p: string) => p.slice(0, p.lastIndexOf('/'));
const basename = (p: string) => p.slice(p.lastIndexOf('/') + 1);
function inside(left: string, _right: string): boolean { INSIDE.push(left); return false; }
function registerNeutralFolder(_p: string): void {}
function mkdirSync(p: string, _o: unknown): void { throw new Error('mkdirSync ' + p); }
async function rm(p: string, _o: unknown): Promise<void> { REMOVED.push(p); }
export function reset(): void { HASH = ''; SLASH = false; INSIDE = []; REMOVED = []; prepared.clear(); chats.clear(); }
export function setHash(h: string): void { HASH = h; }
export function setJoin(slash: boolean): void { SLASH = slash; }
export function insideArgs(): string[] { return INSIDE; }
export function removed(): string[] { return REMOVED; }
export { FOLDER_NAME, prepared, chats, chatKey, rootCandidate };'''


def source_text(src):
    if args.lair_copy:
        return (Path(args.lair_copy) / src).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{src}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    files = {src: source_text(src).split('\n') for src in (NF, NAMES)}
    parts, count = [], 0
    for src, a, b, h, first in RANGES:
        lines = files[src]
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (src, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (src, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {NF} and {NAMES} match {LAIR_COMMIT} (number, first line, hash)')
    s = '\n'.join(parts) + '\n' + GLUE + '\n'
    (dst / 'lair.ts').write_text(s)
    # spec.ts: the port has no rule of its own (README KD-2 "none"), so it is the same text
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def lst(v):
    return ','.join('k' + s.encode('utf-8').hex() for s in v) if v else '-'


CH, LG = 'no-folder-chats', 'no-folder-cwd'
# names that fold to the reserved ones or nearly: case, one char off, a Kelvin sign / dotted I / long s (their lower case
# is not ASCII-equal: KD-2 "none"), padding
NEAR = [CH, LG, CH.upper(), LG.upper(), 'No-Folder-Chats', 'NO-folder-CWD', CH[:-1], LG[:-1], CH + 's', LG + 'x', 'no_folder_chats',
        'no-folder-chat\u017f', 'no-folder-\u0130ats', 'no-folder-c\u212aat', 'no-folder-cw\u0111', ' ' + CH, CH + ' ', CH + '\0']
IDS = ['', 'a', '-', '_', 'A' * 128, 'A' * 129, 'z' * 127 + '.', '0' * 64, '01234567-89ab-cdef-0123-456789abcdef', 'Ab_-9',
       'a.b', 'a/b', 'a\\b', 'a b', 'é', '한글', '😀', 'x\0', 'name\n', '..', '.', '\u212a', 'k\u0130'] + NEAR
SEPS = ['/', '\\', '//', '\\/', '/\\', '///']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    for t in IDS:
        cases += [f'F {hx(t)}', f'N {hx(t)}']
    for root, name in [('', ''), ('/r', 'n'), ('C:\\D\\no-folder-chats', 'abc'), ('é', '한'), ('a\0b', '\0'), ('/r', '')]:
        cases.append(f'K {hx(root)} {hx(name)}')
    # rootCandidate: every reserved name and near miss as the last part and as the parent, each separator run,
    # trailing separators, no separator, a leading separator, names in and out of the shape
    paths = ['', '/', '\\', '//', 'x', 'D', '/x', 'x/', CH, LG, '/' + CH, CH + '/', CH + '/a', '/' + CH + '/a', LG + '/a']
    for last in NEAR + IDS[:12] + ['abc', 'A-b_9', 'a.b', '한', '..']:
        for sep in SEPS:
            for trail in ['', '/', '\\', '/\\/']:
                for pre in ['/data', 'C:\\Users\\x', '', 'rel/dir']:
                    paths.append(pre + sep + last + trail)
                    paths.append(pre + sep + CH + sep + last + trail)
                    paths.append(pre + sep + 'No-Folder-Chats' + sep + last + trail)
    paths += [CH + '/' + LG, LG + '/' + CH, '/d/' + CH + '/' + CH, '/d/' + CH + '/x/y', '/d/' + LG + '/x', '/d/' + CH + '/' + 'a' * 128,
              '/d/' + CH + '/' + 'a' * 129, '/d/' + CH + '\u0130/x', '/d/' + CH.replace('k', '\u212a') + '/x']
    paths = list(dict.fromkeys(paths))
    for p in paths:
        cases += [f'R {hx(p)}', f'O {hx(p)}']
    # noFolderCanonical: the root, a chat, the legacy folder, nothing; cached or not (a cached '' too)
    roots = ['R(J(D,no-folder-chats))', '/canon/root', 'C:\\x']
    for p in ['/d/' + CH, '/d/' + CH + '/abc', 'C:\\d\\' + CH + '\\Abc_1\\', '/d/' + LG, '/d/' + LG + '/abc', '/d/other',
              '', '/d/' + CH + '/a.b', '/d/' + CH.upper() + '/z']:
        for root in roots:
            for has, cached in [('0', ''), ('1', '/cached/p'), ('1', '')]:
                cases.append(f'Z {hx(p)} {hx(root)} {has} {hx(cached)}')
    # rebaseNoFolder: not folderless, equal, rebase; legacy undefined / '' / a path; values equal to old / legacy /
    # current / '' / other; no lists
    vals = ['/old', '/cur', '/leg', '', '/other']
    for nf in '01':
        for pp, cur in [('/old', '/cur'), ('/cur', '/cur'), ('', '/cur'), ('/old', ''), ('', '')]:
            for lh, leg in [('0', ''), ('1', ''), ('1', '/leg'), ('1', '/old'), ('1', '/cur')]:
                rels = [vals[(i + len(pp)) % 5] for i in range(6)]
                for rl, dl in [(rels, vals), ([], []), (None, None), (['/old', '/old'], ['/leg', '/leg', '', '/old'])]:
                    cases.append(f'B {nf} {hx(pp)} {hx(cur)} {lh} {hx(leg)} {"-" if rl is None else lst(rl) if rl else "-"} '
                                 f'{"-" if dl is None else lst(dl) if dl else "-"}')
    # removeNoFolder: ids kept or hashed, root prepared or joined, keys matching the name with \0, without, as a suffix
    for id_ in ['abc', 'Abc', CH, LG.upper(), 'a.b', '', 'x' * 129, '0123456789abcdef0123456789abcdef']:
        nm = id_ if (re.fullmatch(r'[A-Za-z0-9_-]{1,128}', id_) and id_.lower() not in (CH, LG)) else '0123456789abcdef' * 2
        keys = ['/r\0' + nm, 'other\0' + nm, '/r\0x' + nm, '/r' + nm, '\0' + nm, nm, '/r\0' + nm + 'x', '/r\0abc', '/r\0\0' + nm]
        for has, root in [('0', ''), ('1', '/root'), ('1', 'R(J(D,no-folder-chats))')]:
            cases.append(f'X {hx(id_)} {has} {hx(root)} {lst(list(dict.fromkeys(keys)))}')
    cases += ['W 0', 'W 1']
    # random
    alpha = ['a', 'B', '0', '_', '-', '.', ' ', 'é', '한', '😀', '\0', '/', '\\', '/', '\\', 'K', '\u212a', '\u0130']
    words = [CH, LG, CH.upper(), 'No-Folder-Cwd', 'Users', 'C:', '..']

    def rtext(n, a=alpha):
        t = ''
        while len(t) < n:
            t += r.choice(words) if r.random() < 0.15 else r.choice(a)
        return t
    for i in range(args.random):
        k = i % 5
        if k == 0:
            t = rtext(r.randint(0, 20)) if r.random() < 0.5 else ''.join(r.choice('aZ09_-') for _ in range(r.choice([1, 5, 127, 128, 129])))
            cases += [f'F {hx(t)}', f'N {hx(t)}']
        elif k == 1:
            p = rtext(r.randint(0, 60))
            cases += [f'R {hx(p)}', f'O {hx(p)}']
        elif k == 2:
            cases.append(f'Z {hx(rtext(r.randint(0, 40)))} {hx(r.choice(roots))} {r.choice("01")} {hx(rtext(r.randint(0, 6)))}')
        elif k == 3:
            v = ['/a', '/b', '/c', '']
            rv = lambda n: [r.choice(v) for _ in range(n)]
            cases.append(f'B {r.choice("01")} {hx(r.choice(v))} {hx(r.choice(v))} {r.choice("01")} {hx(r.choice(v))} '
                         f'{lst(rv(2 * r.randint(0, 3))) or "-"} {lst(rv(r.randint(0, 4))) or "-"}')
        else:
            cases.append(f'K {hx(rtext(r.randint(0, 10)))} {hx(rtext(r.randint(0, 10)))}')
    return cases


GLUE_LLVM = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'
GLUE_RUST = ''


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'nofolder', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('chats_name', '  return "no-folder-chats";\n}\n\n// NO_FOLDER_LEGACY_DIR', '  return "no-folder-chat";\n}\n\n// NO_FOLDER_LEGACY_DIR'),
    ('span_max', '  if hi - lo < 1 || hi - lo > 128 {', '  if hi - lo < 1 || hi - lo > 127 {'),
    ('span_dash', '|| c == 95 || c == 45)', '|| c == 95)'),
    ('span_upper', '(c >= 65 && c <= 90) || (c >= 97', '(c >= 65 && c <= 89) || (c >= 97'),
    ('fold_range', '    if c >= 65 && c <= 90 {\n      lower = c + 32;', '    if c >= 66 && c <= 90 {\n      lower = c + 32;'),
    ('as_is_cwd', '    && !fold_eq(session_id, 0, len(session_id), "no-folder-cwd");', ';'),
    ('key_sep', '  out = string_push_char(move out, 0);', '  out = string_push_char(move out, 47);'),
    ('sep_back', '  return c == 47 || c == 92;', '  return c == 47;'),
    ('trim_trail', '  while end > 0 && is_sep(path[end - 1])', '  while false && is_sep(path[end - 1])'),
    ('run_one', '  while run > 0 && is_sep(path[run - 1])', '  while false && is_sep(path[run - 1])'),
    ('legacy_kind', '    return Candidate { kind: 2, dir_end: end, name_lo: 0, name_hi: 0 };', '    return Candidate { kind: 1, dir_end: end, name_lo: 0, name_hi: 0 };'),
    ('parent_check', '  if !fold_eq(path, prev_lo, run, "no-folder-chats") || !folder_span(path, last_lo, end) {', '  if !folder_span(path, last_lo, end) {'),
    ('dir_end', '  return Candidate { kind: 1, dir_end: run, name_lo: last_lo, name_hi: end };', '  return Candidate { kind: 1, dir_end: last_lo, name_lo: last_lo, name_hi: end };'),
    ('own_legacy', '  if kind == 2 {\n    return "no-folder-cwd";', '  if kind == 1 {\n    return "no-folder-cwd";'),
    ('cached', '  if cached_has {\n    return 1;', '  if !cached_has {\n    return 1;'),
    ('rebase_old', '  if string_eq(value, old) {', '  if string_eq(value, current) {'),
    ('legacy_empty', '(!string_eq(old, current) || len(legacy) > 0)', '(!string_eq(old, current) || len(legacy) >= 0)'),
    ('key_nul', '  if key[at - 1] != 0 {', '  if key[at - 1] == 47 {'),
    ('place', '  return !no_folder;\n}', '  return no_folder;\n}'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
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
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} cell={n} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
