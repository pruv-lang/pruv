"""LMAP-CN runner: generated cases (boundaries + random) judged by Node on the Lair source at f5eacd9d, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf smoke (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'f5eacd9d'
SOURCE = 'src/backend/release-notes-state.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS   # rs/rust and rs/llvm; on rs/llvm the `V` cell (Option<String> entry param) is off, LGOPTSTR-L1

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='100,100000', help='perf cells: number of seen strings (M, L)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/release-notes-state.ts at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/relnotesseen.rs'

# The whole file is judged (24 lines). It is asserted equal to the file at LAIR_COMMIT; these are its lines, kept here so a
# changed source is caught even with --lair-copy.
LINES = r'''// 판별 패치노트 본 판 기록의 읽기·검사·스냅숏 모양(docs/notes/version-release-notes-2026-10-28.md I5·R1·R2). 저장은 store.ts 의 앱 설정에 실린다.
import type { ReleaseNotesView } from '../shared/requests/release-notes';

/** 앱 설정에 저장하는 칸(store.ts AppSettings.releaseNotes 와 같은 모양) */
export interface ReleaseNotesSetting { seen?: string; showAfterUpdate?: boolean }

/** 본 판 기록의 판 형식(x.y.z, 칸마다 정수) */
export const RELEASE_VERSION_PATTERN = /^\d{1,5}\.\d{1,5}\.\d{1,5}$/;

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);

/** 저장된 값에서 releaseNotes 칸만 읽는다. seen 은 ''(새 설치) 또는 x.y.z 만, showAfterUpdate 는 끈 값(false)만 남긴다. 틀린 칸은 버린다. */
export function readReleaseNotesSetting(value: unknown): { releaseNotes?: ReleaseNotesSetting } {
  if (!isRecord(value)) return {};
  const seen = typeof value.seen === 'string' && (value.seen === '' || RELEASE_VERSION_PATTERN.test(value.seen)) ? value.seen : undefined;
  const off = value.showAfterUpdate === false;
  if (seen === undefined && !off) return {};
  return { releaseNotes: { ...(seen !== undefined ? { seen } : {}), ...(off ? { showAfterUpdate: false } : {}) } };
}

/** 스냅숏 칸. 칸이 없으면 seen null, 끈 적이 없으면 보임. */
export function releaseNotesView(value: ReleaseNotesSetting | undefined): ReleaseNotesView {
  return { seen: value?.seen ?? null, showAfterUpdate: value?.showAfterUpdate !== false };
}
'''


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SOURCE).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    src = source_text()
    assert src == LINES, 'release-notes-state.ts differs from the judged lines'
    print(f'source: {LINES.count(chr(10))} lines (the whole file) match {LAIR_COMMIT}')
    (dst / 'lair.ts').write_text(src)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


# version strings: 1..5 and 6 digits per part, empty parts, extra / missing dots, signs, spaces, new lines (`$` without
# `m` does not match before a trailing \n), non-ASCII digits (`\d` is ASCII without `u`), other dots
VERSIONS = ['', '1.2.3', '0.0.0', '00000.00000.00000', '12345.12345.12345', '123456.1.1', '1.123456.1', '1.1.123456',
            '1..1', '.1.1', '1.1.', '1.1', '1', '1.2.3.4', '1.2.3.', 'v1.2.3', '1.2.3-beta', '1.2.3 ', ' 1.2.3', '1.2.3\n',
            '\n1.2.3', '1.2.3\r', '+1.2.3', '-1.2.3', '1.2.3a', '١.٢.٣', '１.２.３', '1.2.３', '1。2。3', '1,2,3',
            '1.2.3\x00', '99999.0.1', '0.99999.100000', '1.2.e', '..', '...', '.', 'a.b.c', '1.2.3 ', '1.2.٣',
            '0.1.10', '10.0.0', '2026.12.4', '1.2.3😀', '😀', '가.나.다', '1 .2.3', '1.2 .3']


def r_version(r):
    def part():
        k = r.random()
        if k < 0.6:
            return ''.join(r.choice('0123456789') for _ in range(r.randint(1, 5)))
        if k < 0.75:
            return ''.join(r.choice('0123456789') for _ in range(r.randint(6, 8)))
        if k < 0.85:
            return ''
        return ''.join(r.choice('0123456789٣７a .-é\n') for _ in range(r.randint(1, 4)))
    n = r.choice([3, 3, 3, 3, 1, 2, 4])
    s = '.'.join(part() for _ in range(n))
    if r.random() < 0.1:
        s = r.choice(['', ' ', 'v', '.']) + s + r.choice(['', '\n', '.', 'x'])
    return s


# stored values for readReleaseNotesSetting: non-records (the host's isRecord is false) and records with each seen / show form
NONREC = ['undef', 'null', 'arr', 'str', 'num', 'bool']
SEEN_FORMS = [None, ['num', 1], ['bool', True], ['null'], ['arr'], ['obj'], ['undef']]
SHOW_FORMS = [None, ['bool', False], ['bool', True], ['num', 0], ['str', hx('false')], ['null'], ['undef']]


def r_case(v):
    return {'p': 'R', 'v': v}


def host_flags(v):
    """the host's read of the `unknown`: isRecord, typeof seen === 'string', the seen text, showAfterUpdate === false"""
    rec = v['t'] == 'rec'
    seen = v.get('seen') if rec else None
    show = v.get('show') if rec else None
    is_str = seen is not None and seen[0] == 'str'
    return rec, is_str, seen[1] if is_str else '-', show == ['bool', False]


def v_case(has_value, has_seen, seen, set_, show):
    return {'has_value': int(has_value), 'has_seen': int(has_seen), 'seen': seen, 'set': int(set_), 'show': int(show)}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'P', 's': hx(s)} for s in VERSIONS]
    for t in NONREC:
        cases.append(r_case({'t': t}))
        cases.append(r_case({'t': t, 'seen': ['str', hx('1.2.3')]}))
    for seen in SEEN_FORMS + [['str', hx(s)] for s in VERSIONS]:
        for show in SHOW_FORMS:
            cases.append(r_case({'t': 'rec', 'seen': seen, 'show': show, 'extra': 0}))
    cases.append(r_case({'t': 'rec', 'seen': ['str', hx('1.2.3')], 'show': ['bool', False], 'extra': 1}))
    for has_value in (0, 1):
        for has_seen in (0, 1):
            for s in ['', '1.2.3', 'not a version', '가', '😀']:
                for set_ in (0, 1):
                    for show in (0, 1):
                        cases.append({'p': 'V', **v_case(has_value, has_seen, hx(s), set_, show)})
    for _ in range(args.random):
        k = r.random()
        if k < 0.5:
            cases.append({'p': 'P', 's': hx(r_version(r))})
        elif k < 0.85:
            if r.random() < 0.1:
                cases.append(r_case({'t': r.choice(NONREC)}))
            else:
                seen = r.choice(SEEN_FORMS) if r.random() < 0.2 else ['str', hx(r_version(r) if r.random() < 0.8 else r.choice(VERSIONS))]
                cases.append(r_case({'t': 'rec', 'seen': seen, 'show': r.choice(SHOW_FORMS), 'extra': int(r.random() < 0.2)}))
        else:
            cases.append({'p': 'V', **v_case(r.random() < 0.8, r.random() < 0.7, hx(r_version(r)), r.random() < 0.5, r.random() < 0.5)})
    # every V case also as W (the pair entry, both back ends)
    cases += [{**cs, 'p': 'W'} for cs in cases if cs['p'] == 'V']
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'P':
        return f"P {cs['s']}"
    if p == 'R':
        rec, is_str, seen, off = host_flags(cs['v'])
        return f'R {int(rec)} {int(is_str)} {seen} {int(off)}'
    # V / W: the host lends value?.seen (undefined value or field -> None) and whether showAfterUpdate is set
    has = cs['has_value'] and cs['has_seen']
    set_ = cs['has_value'] and cs['set']
    return f"{p} {int(has)} {cs['seen'] if has else '-'} {int(set_)} {cs['show']}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


VIEW_RUST = '{ let opt: Option<String> = if has { Some(seen.clone()) } else { None }; show_opt($m::release_notes_view_seen(&opt)) }'
OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes_of(&self) -> &[u8] { self.as_slice() } }'
VIEW_LLVM = '"skip".to_string()'
# rs/llvm: the Option<String> entry param is refused for the whole module (LGOPTSTR-L1), so its build drops that one fn
VIEW_FN = re.compile(r'// releaseNotesView: value\?\.seen \?\? null.*?\n}\n\n', re.S)


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if backend == 'llvm':
        text = root.read_text()
        cut, k = VIEW_FN.subn('', text)
        assert k == 1
        lroot = out / 'root.pruv'
        lroot.write_text(cut)
        root = lroot
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'relnotesseen', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@VIEW@', VIEW_LLVM if sol['ll'] else VIEW_RUST)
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
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, skipped = [], 0
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        if s == 'skip':
            skipped += 1
            continue
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, skipped), None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, skipped = res
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'V cells off (LGOPTSTR-L1): {skipped}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('run_max', 'if k - start < 1 || k - start > 5 {', 'if k - start < 1 || k - start > 6 {'),
    ('run_min', 'if k - start < 1 || k - start > 5 {', 'if k - start < 0 || k - start > 5 {'),
    ('digit_hi', 'while k < n && s[k] >= 48 && s[k] <= 57', 'while k < n && s[k] >= 48 && s[k] <= 58'),
    ('dot', 'if k >= n || s[k] != 46 {', 'if k >= n || s[k] == 47 {'),
    ('parts', 'while part < 3\n', 'while part < 2\n'),
    ('end', 'return k == n;', 'return k <= n;'),
    ('empty_seen', '(len(seen) == 0 || release_version_ok(seen))', '(len(seen) == 1 || release_version_ok(seen))'),
    ('seen_string', 'return is_record && seen_is_string && (', 'return is_record && ('),
    ('kind_off', 'kind = kind + 2;', 'kind = kind + 1;'),
    ('kind_rec', 'if !is_record {\n    return 0;', 'if !is_record {\n    return 2;'),
    ('read_seen_kept', 'if seen_kept(is_record, seen_is_string, seen) {\n    return string_from(seen);',
     'if is_record {\n    return string_from(seen);'),
    ('view_none', '    None => { return None; },', '    None => { return Some(string_new()); },'),
    ('pair_has', 'if !has {\n    return None;', 'if has {\n    return None;'),
    ('view_show', 'return !(set && !show);', 'return !(set && show);'),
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


# ---------------------------------------------------------------- perf (smoke only; counted numbers are REMEAS-n's)
def run_perf():
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf smoke (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<5} {n:<8} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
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
