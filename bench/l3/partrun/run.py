"""LMAP-DD runner: generated cases (every participantProblem branch, id bytes, home parts, homes prefix edges) judged
by Node on the Lair sources at 0db0d8f2, hand Rust and Pruv compared on rs/rust and rs/llvm. rs/llvm builds root.pruv
without the record entry `participant_home_path` (cut between the @path-entry markers: an owned-field struct result has
no C ABI on rs/llvm, LG-REC-OUT-F), so its `S` cases print `skip`. Mutants of root.pruv; a small perf cell (M/L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '0db0d8f2'
PR, CONTRACTS = 'src/backend/participant-run.ts', 'src/shared/contracts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf calls for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
SRC, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
PATH_ENTRY = re.compile(r'// @path-entry-begin.*?// @path-entry-end\n', re.S)
OUT_LLVM = ('type SolInts = sol::pruv_owned::PruvOwned<i64>;\n'
            'fn sol_ints(v: &[i64]) -> SolInts { SolInts::from_slice(v) }\n'
            'fn sol_path(_d: &str, _a: &str, _b: &str) -> Option<[String; 5]> { None }')
OUT_RUST = ('type SolInts = Vec<i64>;\nfn sol_ints(v: &[i64]) -> SolInts { v.to_vec() }\n'
            'fn sol_path(d: &str, a: &str, b: &str) -> Option<[String; 5]> {\n'
            '    let r = sol::participant_home_path(d, a, b);\n'
            '    Some([r.root, r.home, r.tmp, r.claude, r.codex])\n}')

# The judged source lines: (file, first line, last line, sha256 prefix of the joined lines, first words).
PIECES = [
    (PR, 31, 31, '842474728db428c1', 'export interface ParticipantHome {'),
    (PR, 36, 36, 'a47a13c8fcb20e63', 'const ID_PATTERN ='),
    (PR, 43, 120, 'f97aa138cc9fc1cd', 'export function participantProfile(): string {'),
    (PR, 162, 164, '32e27a3000b44fc8', 'function homesRoot('),
    (PR, 166, 169, 'b30f1b9946ff7a65', 'function checkedId('),
    (PR, 172, 175, '1105857fcca8d6c3', 'export function participantHomePath('),
    (PR, 499, 502, 'b0f12560fc9e77bc', 'function insideHomes('),
    (PR, 554, 561, '8a4c829abcb591b0', 'export interface ParticipantProblemDeps {'),
    (PR, 567, 588, '635bae5735c7b867', 'export function participantProblem('),
    (CONTRACTS, 472, 472, '9c51e8a54c67ca39', 'export const ENGINE_IDS:'),
    (CONTRACTS, 1734, 1734, '1fe86a24a87e9394', 'export type ParticipantRunEngine ='),
    (CONTRACTS, 1736, 1737, '14206b72afc2554d', 'export const PARTICIPANT_RUN_ENGINES:'),
]
STUBS = '''import _path from 'node:path';
const path = _path.posix;
type EngineId = string; type EngineInfo = { state: string }; type ParticipantRunLimits = { allowed: boolean; engines: string[] };
type ParticipantKeyProvider = 'anthropic' | 'openai'; type ParticipantRunBoundary = { available: boolean; kind?: string; reason?: string; reasonI18n?: unknown };
type ParticipantRunGrant = { projectIds: string[]; keys: Partial<Record<ParticipantKeyProvider, string>> }; type WireText = unknown;
export class WireError extends Error { key: unknown; constructor(key: unknown, message?: string) { super(message); this.key = key; } }
const wire = (key: string, _values?: unknown) => key;
let INSTALLING = false;
export const setInstalling = (v: boolean) => { INSTALLING = v; };
const engineInstallOnlyJob = (_engine: string) => INSTALLING;
const installingError = (_engine: string) => new WireError('installing', 'installing');
const withJosa = (s: string, _josa: string) => s;
const ENGINE_LABELS: Record<string, string> = { claude: 'Claude', codex: 'Codex' };
'''
EXPORTS = 'export { ID_PATTERN, homesRoot, checkedId, insideHomes };'


# ---------------------------------------------------------------- cases
def lair_copy():
    """pr.ts: the stubs, the judged line ranges as of LAIR_COMMIT (git show, or --lair-copy) and one export line."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f in (PR, CONTRACTS):
        if args.lair_copy:
            texts[f] = (Path(args.lair_copy) / f).read_text().split('\n')
        else:
            texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                      check=True).stdout.split('\n')
    out = [STUBS]
    for f, a, b, sha, head in PIECES:
        t = '\n'.join(texts[f][a - 1:b])
        assert t.startswith(head) and hashlib.sha256(t.encode()).hexdigest()[:16] == sha, (f, a, b, head)
        out.append(t)
    out.append(EXPORTS)
    (dst / 'pr.ts').write_text('\n'.join(out) + '\n')
    return dst


def hexw(s):
    return 'x' + s.encode('utf-8').hex()


def optw(s):
    return 'n' if s is None else hexw(s)


def listw(xs, f=str):
    return ','.join(f(x) for x in xs) if xs else '-'


def b01(x):
    return '1' if x else '0'


def uuid(r):
    return '%08x-%04x-4%03x-a%03x-%012x' % (r.getrandbits(32), r.getrandbits(16), r.getrandbits(12), r.getrandbits(12),
                                             r.getrandbits(48))


# id bytes: every ASCII byte class edge, '/', '.', white space, non-ASCII, and the JS `$` edge (trailing '\n')
ID_BYTES = ['a', 'z', 'A', 'Z', '0', '9', '_', '-', '`', '{', '@', '[', '/', ':', '.', ' ', '\n', '\t', '\x00', '\x7f', 'é',
            '한', '\U0001F980', '+', '*', '^', '$', '\\']
NORM_DIRS = ['/', '/a', '/Users/u/Library/Application Support/Lair', '/var/lair data', '/한글/데이터', '/a/b/c/d/e',
             '/participant-homes', '/x/participant-homes']
KD_DIRS = ['/a/', '/a//b', '/a/./b', '/a/../b', 'rel/dir', '', '.', '//', '/a/.', '/..']


def gen_cases():
    """Each case is (harness line, judge object)."""
    r = random.Random(args.seed)
    cases = []

    # participantProblem
    def P(engine, pid, allowed, policy, boundary, i18n, reason, grant, projects, has_project, cleaning, key_a, key_o,
          installing, missing):
        line = ' '.join(['P', str(engine), optw(pid), b01(allowed), listw(policy), str(boundary), b01(i18n), optw(reason),
                         b01(grant), listw(projects, hexw), b01(has_project), b01(cleaning), b01(key_a), b01(key_o),
                         b01(installing), b01(missing)])
        cases.append((line, {'p': 'P', 'engine': engine, 'pid': pid, 'allowed': allowed, 'policy': policy,
                             'boundary': boundary, 'i18n': i18n, 'reason': reason, 'grant': grant, 'projects': projects,
                             'hasProject': has_project, 'cleaning': cleaning, 'keyA': key_a, 'keyO': key_o,
                             'installing': installing, 'missing': missing}))

    # A: the head branches 1..7 (tail ready)
    for engine, allowed, policy, boundary, i18n, reason in itertools.product(
            [0, 1, 2, 3, 9], [False, True], [[], [0], [1], [1, 0, 5], [9, 2]], [0, 1, 2], [False, True],
            [None, '', 'r', '이 컴퓨터는 경계가 없습니다.']):
        P(engine, 'p1', allowed, policy, boundary, i18n, reason, True, ['p1'], True, False, True, True, False, False)
    # B: the tail branches 8..12 (head passes)
    for engine, grant, pid, projects, has_project, cleaning, key_a, key_o, installing, missing in itertools.product(
            [0, 1], [False, True], [None, '', 'p1', 'p2'], [[], ['p1'], ['p2', 'p1'], ['p1 '], ['']], [False, True],
            [False, True], [False, True], [False, True], [False, True], [False, True]):
        P(engine, pid, True, [0, 1], 1, False, None, grant, projects, has_project, cleaning, key_a, key_o, installing,
          missing)
    # random: grant project lists of 0..50 UUIDs, ids in / not in the list, near misses (case, one byte off)
    for _ in range(args.random):
        projects = [uuid(r) for _ in range(r.randint(0, 50))]
        pick = r.random()
        if projects and pick < 0.6:
            pid = r.choice(projects)
        elif projects and pick < 0.7:
            q = r.choice(projects)
            pid = q.upper() if r.random() < 0.5 else q[:-1]
        else:
            pid = r.choice([None, '', uuid(r)])
        P(r.choice([0, 1, 0, 1, 2, 4, 9, -1, 10]), pid, r.random() < 0.9,
          r.sample(range(10), r.randint(0, 4)) if r.random() < 0.3 else r.choice([[0, 1], [1], [0], [1, 0]]),
          r.choice([1, 1, 1, 1, 0, 2]), r.random() < 0.3, r.choice([None, '', 'x', '경계']), r.random() < 0.9, projects,
          r.random() < 0.9, r.random() < 0.1, r.random() < 0.85, r.random() < 0.85, r.random() < 0.1, r.random() < 0.1)

    # checkedId / ID_PATTERN
    C = lambda v: cases.append((f'C {hexw(v)}', {'p': 'C', 'v': v}))
    C('')
    for a in ID_BYTES:
        C(a)
        for b in ID_BYTES:
            C(a + b)
        C('ok' + a + 'ok')
        C(a + 'id')
        C('id' + a)
    C('a' * 1000)
    C('a' * 999 + '\n')
    for _ in range(args.random):
        C(''.join(r.choice(ID_BYTES[:8] * 6 + ID_BYTES) for _ in range(r.randint(1, 12))))

    # participantHomePath per part and as a record; person error first
    ids = ['p', 'P_1-x', 'a' * 64, '', 'a/b', 'a.b', '..', 'é', 'x\n', '-', '_']
    for d in NORM_DIRS + KD_DIRS:
        for person in ids:
            for project in ids:
                if (person in ('', 'a/b') and project not in ('p', '')) or (project in ('é', '..') and person != 'p'):
                    continue
                cases.append((f'S {hexw(d)} {hexw(person)} {hexw(project)}', {'p': 'S', 'd': d, 'person': person,
                                                                            'project': project}))
                for part in range(5):
                    cases.append((f'H {hexw(d)} {hexw(person)} {hexw(project)} {part}',
                                  {'p': 'H', 'd': d, 'person': person, 'project': project, 'part': part}))
    for _ in range(args.random // 4):
        d = r.choice(NORM_DIRS + KD_DIRS)
        person = uuid(r) if r.random() < 0.8 else r.choice(ids)
        project = uuid(r) if r.random() < 0.8 else r.choice(ids)
        part = r.randrange(5)
        cases.append((f'H {hexw(d)} {hexw(person)} {hexw(project)} {part}',
                      {'p': 'H', 'd': d, 'person': person, 'project': project, 'part': part}))

    # insideHomes: the root itself, root + '/', one byte longer, prefix edits at every position, other dirs
    def I(d, t):
        cases.append((f'I {hexw(d)} {hexw(t)}', {'p': 'I', 'd': d, 't': t}))
    for d in NORM_DIRS + KD_DIRS:
        root = ('' if d == '/' else d) + '/participant-homes'
        for t in ['', root, root + '/', root + '/a', root + '//', root + '/a/b', root + 'x/a', root[:-1] + '/a',
                  root + '\\a', '/participant-homes/a', d, d + '/a', root.upper() + '/a', root + '/participant-homes/a']:
            I(d, t)
        full = root + '/p/q'
        for k in range(len(full.encode())):
            b = bytearray(full.encode())
            b[k] = (b[k] + 1) % 128 or 1
            try:
                I(d, b.decode())
            except UnicodeDecodeError:
                pass
            I(d, full[:k] if k < len(full) else full)
    for _ in range(args.random // 4):
        d = r.choice(NORM_DIRS + KD_DIRS)
        root = ('' if d == '/' else d) + '/participant-homes'
        I(d, r.choice([root, root + '/', root[:r.randint(0, len(root))], d]) + r.choice(['', '/', '/' + uuid(r), 'x', 'é']))

    cases.append(('F', {'p': 'F'}))
    return cases


def manifest(root):
    return Path(root).parent / 'pruv.json'


def build(backend, tag, src=SRC):
    """Returns (exe, err)."""
    src = Path(src)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if backend == 'llvm':
        cut, k = PATH_ENTRY.subn('', src.read_text())
        assert k == 1
        lsrc = out / 'root.pruv'
        lsrc.write_text(cut)
        (out / 'pruv.json').write_text(manifest(src).read_text())
        src = lsrc
    r = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest(src))])
    if r['rc']:
        return None, r['errors'] or r['stderr']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', r['rs'])
                       .replace('@HAND@', str(HERE / 'hand/partrun.rs'))
                       .replace('@OUTIMPL@', OUT_LLVM if r.get('ll') else OUT_RUST))
    extra = []
    if r.get('ll'):
        extra, error = g.build_llvm_objects(r['ll'], tag, str(out))
        if error:
            raise RuntimeError(error)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe)] + [str(x) for x in extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cs[0] for cs in cases) + '\n')
    (WORK / 'cases.json').write_text(json.dumps([cs[1] for cs in cases]))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd, skips = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs)
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and s == 'skip':
                skips += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs[0][:160], want[:80], res[lane][:80]))
    return (diffs, kd, skips), None


def run_cases(cases, expect):
    failed = False
    ops, codes = {}, {}
    for cs, e in zip(cases, expect):
        ops[cs[1]['p']] = ops.get(cs[1]['p'], 0) + 1
        if cs[1]['p'] == 'P':
            codes[int(e.split('|')[0])] = codes.get(int(e.split('|')[0]), 0) + 1
    print(f'participantProblem codes reached: {dict(sorted(codes.items()))}')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, skips = res
        by, kby = {}, {}
        for _, line, _, _ in diffs:
            by[line[0]] = by.get(line[0], 0) + 1
        for cs in kd:
            kby[cs[1]['p']] = kby.get(cs[1]['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {ops}, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kby}; pruv skip: {skips}' + (' (S: record entry cut on rs/llvm, LG-REC-OUT-F)' if skips else ''))
        for d in diffs[:10]:
            print('  DIFF', ascii(d))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('id_no_dash', ' || b == 95 || b == 45;', ' || b == 95;'),
    ('id_empty_ok', '  if len(value) == 0 {\n    return false;', '  if len(value) == 0 {\n    return true;'),
    ('root_dir_kept', '  if len(data_dir) == 1 && data_dir[0] == 47 {\n    return 0;',
     '  if len(data_dir) == 1 && data_dir[0] == 47 {\n    return 1;'),
    ('tmp_suffix', '    return "/tmp";', '    return "/temp";'),
    ('inside_root_slash', '  if len(target) <= d + 19 {', '  if len(target) <= d + 18 {'),
    ('inside_no_sep', '  return target[d + 18] == 47;', '  return true;'),
    ('claude_openai', '  if engine == 1 {\n    return 0;\n  }\n  return 1;', '  if engine == 0 {\n    return 0;\n  }\n  return 1;'),
    ('policy_first_only', 'if vec_get::<i64>(list, i) == engine {', 'if vec_get::<i64>(list, 0) == engine {'),
    ('grant_first_only', 'if string_eq(vec_get::<String>(list, i), text) {', 'if string_eq(vec_get::<String>(list, 0), text) {'),
    ('empty_reason_plain', '    Some(s) => { return len(s) == 0; },', '    Some(s) => { return false; },'),
    ('empty_pid_ok', 'return len(p) > 0 && has_text(', 'return has_text('),
    ('no_has_project', ' && has_project; },', '; },'),
    ('cleaning_after_key', '  if cleaning {\n    return 9;\n  }\n', ''),
    ('no_installing', '  if installing {\n    return 11;', '  if false {\n    return 11;'),
    ('i18n_after_reason', '    if reason_i18n {\n      return 5;\n    }\n    if empty_text(reason) {\n      return 6;\n    }',
     '    if empty_text(reason) {\n      return 6;\n    }\n    if reason_i18n {\n      return 5;\n    }'),
]
EQUIVALENT = set()


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    src = SRC.read_text()
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'pruv.json').write_text(MANIFEST.read_text())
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
        pool = subprocess.run([str(exe), 'pool'], capture_output=True, text=True).stdout.strip()
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round; '
              f'problem pool codes 0..12: {pool})')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """Fn names in the same order in hand and Pruv (pred fns aside)."""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    h = pat.findall((HERE / 'hand/partrun.rs').read_text())
    p = pat.findall(SRC.read_text())
    print(f'structure: hand {len(h)} fns, pruv {len(p)} fns, ' + ('same order' if h == p else f'DIFF {h} vs {p}'))
    return h != p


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
