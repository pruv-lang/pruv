"""LMAP-DC runner: generated cases (boundaries + random) judged by Node on the Lair source at 0db0d8f2, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of paths.pruv, check.pruv and list.pruv; a perf smoke (M/L) against hand.
list.pruv returns a bare Vec<String> (LG-27): a pruvc that rejects it on rs/llvm with codegen/unsupported_type leaves
its cells `wait`; any other rs/llvm error for it is a failure. Two rs/llvm modules cannot share a binary (each defines
the host allocator symbols), so rs/llvm links one runner per root.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '0db0d8f2'
LAIR_FILES = ['src/backend/sensitive-paths.ts', 'src/backend/path-compare.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder already holding LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOTS = {'check': 'C', 'list': 'L'}
SOURCES = ['paths.pruv', 'check.pruv', 'check.json', 'list.pruv', 'list.json']
# The one back end gap this bundle expects (LG-27): a bare Vec<String> entry result on rs/llvm.
EXPECTED_WAIT = {('llvm', 'list'): 'unsupported_type'}


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        src = Path(args.lair_copy).resolve()
        dst = WORK / 'lair'
        for f in LAIR_FILES:
            (dst / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src / f, dst / f)
        return dst
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(f'git show {f}: {p.stderr}')
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


# Homes are posix-normalized, or carry one trailing '/' (join drops it, the port does not add a second one): that is
# the only way two different bases give the same target, so it keeps the Set's dedupe (`add`) observable.
HOMES = ['', '/', '/h', '/h/', '/Users/Ab', '/users/ab', '/home/x', 'rel', 'rel/', '../up', '../up/', '/Users/ÉÉ',
         '/Users/İk', '/a b/c', '/h/.ssh', '/h/AppData', '/h/AppData/Local', 'C:\\Users\\A', '/Users/AB/', '/x/Library']
DATAS = [None, '', '/d', '/d/', '/D', '/h/.lair', '/h/Library/Application Support/Lair', 'data', '/']
SEGS = ['a', 'B', 'Ab', 'x y', 'É', 'İ', 'ß', 'K', '한', '.config', 'Library', 'AppData', '.lair', 'Users', '..']


def rand_home(r):
    parts = []
    for i in range(r.randint(0, 4)):
        s = r.choice(SEGS)
        if s == '..' and parts and parts[-1] != '..':
            s = 'z'
        parts.append(s)
    lead = r.random() < 0.7
    if lead:
        parts = [p for p in parts if p != '..']
    h = ('/' if lead else '') + '/'.join(parts)
    if h and h != '/' and r.random() < 0.15:
        h += '/'
    return h


def slash(p):
    """p with one trailing '/' (never a second one, never on '' )."""
    return p if p == '' or p.endswith('/') else p + '/'


def configs_of(r):
    cfgs = []
    for h in HOMES:
        for hr in (h, '/private' + h if h.startswith('/') else slash(h), '/real'):
            cfgs.append({'home': h, 'home_real': hr, 'data': None, 'data_real': ''})
    for d in DATAS:
        for dr in ((d or ''), '/private/d', '/d/', slash(d or '')):
            cfgs.append({'home': '/h', 'home_real': '/h', 'data': d, 'data_real': dr if d else ''})
    for _ in range(max(10, args.random // 50)):
        h = rand_home(r)
        d = r.choice(DATAS + [rand_home(r)])
        cfgs.append({'home': h, 'home_real': r.choice([h, rand_home(r), slash(h)]),
                     'data': d, 'data_real': r.choice([d, rand_home(r)]) if d else ''})
    return cfgs


TAILS = ['', '/', '/.ssh', '/.ssh/id_rsa', '/.sshx', '/.ssh x', '/.SSH', '/.Ssh/k', '/.config', '/.config/', '/.config/gh',
         '/.config/gh/hosts.yml', '/.config/ghx', '/.config/gcloud/a', '/Library', '/Library/Keychains/login',
         '/Library/Application Support', '/Library/Application Support/Google', '/Library/Application Support/Google/Chrome/Default',
         '/AppData', '/AppData/Local/Microsoft/Edge/User Data', '/AppData/Roaming/Mozilla', '/appdata/local/mozilla/x',
         '/engine-homes', '/engine-homes/claude', '/secretsx', '/remote/a', '/x/../.ssh', '/./.ssh', '//.ssh', '\\.ssh',
         '/.mozilla', '/.mozilla/firefox', '/Library/Cookies/C.binarycookies', '/.lair/x', '/.LAIR', '/É/.ssh']


def subjects(r, cfg):
    bases = [cfg['home'], cfg['home_real'], cfg['data'] or '', cfg['data_real'], '/', '', '/other']
    out = []
    for b in bases:
        for t in r.sample(TAILS, 6):
            s = (b.rstrip('/') if b != '/' else '') + t
            k = r.randint(0, 5)
            if k == 0:
                s = s.upper()
            elif k == 1:
                s = s.swapcase()
            elif k == 2:
                s = s.replace('/', '\\')
            out.append(s)
    return out


EXTS = ['.png', '.PNG', '.jpg', '.JpG', '.jpeg', '.jpe', '.gif', '.webp', '.WEBP', '.webpx', 'png', '.svg', '.pngx', '.ſng',
        '.\u212apng', '.jpEg', '.Gif', '']
PARTS = ['engine-homes', 'Engine-Homes', 'tool-results', 'Tool-Results', 'tool-results ', '..', '.', '', 'x', 'claude',
         'projects', 'a b', 'É']


def tool_cases(r, n):
    out = []
    datas = ['/d', '/d/', '/D', 'C:\\Data', 'C:\\Data\\', 'c:/data', '', None, 'data', '/h/Library/Application Support/Lair']
    for _ in range(n):
        plat = r.choice([0, 1, 2, 2, 3])
        d = r.choice(datas)
        dr = r.choice([d or '', '/real/d', 'C:\\Real', '/D'])
        base = r.choice([d or '', dr, '/other', 'C:\\Other'])
        sep = r.choice(['/', '\\']) if plat == 1 else '/'
        k = r.randint(0, 3)
        if k == 0:
            parts = ['engine-homes', r.choice(['claude', 'x']), *r.choices(PARTS, k=r.randint(0, 3)), 'tool-results',
                     *r.choices(PARTS, k=r.randint(0, 2))]
        elif k == 1:
            parts = ['engine-homes', 'tool-results', 'tool-results', *r.choices(['tool-results', 'a'], k=r.randint(0, 2))]
        else:
            parts = r.choices(PARTS, k=r.randint(0, 6))
        name = r.choice(['shot', 'a', 'tool-results', '']) + r.choice(EXTS)
        a = (base.rstrip('/\\') + sep if base else '') + sep.join(parts + [name])
        out.append({'p': 'R', 'plat': plat, 'a': a, 'data': d, 'data_real': dr})
    return out


QPARTS = ['engine-homes', 'tool-results', '..', '.', '', 'x', 'a b', 'Tool-Results']


def crafted_rels(r, n):
    """Q: relative paths Node's relative() never yields, judged on the TS expression itself."""
    fixed = ['engine-homes/x/y/tool-results', 'engine-homes/x/tool-results/../a.png', 'engine-homes/x/tool-results/..',
             'engine-homes/tool-results/a.png', 'engine-homes/x/tool-results', 'engine-homes/x/tool-results/a.png',
             'engine-homes/x/tool-results/tool-results', '../engine-homes/x/tool-results/a.png', 'engine-homes/../tool-results/a',
             'engine-homes/x/a/b/tool-results', '']
    out = []
    for i in range(len(fixed) + n):
        plat = r.choice([0, 1, 2])
        sep = '\\' if plat == 1 else '/'
        if i < len(fixed):
            rel = fixed[i].replace('/', sep)
        else:
            parts = ['engine-homes'] + r.choices(QPARTS, k=r.randint(0, 5))
            rel = sep.join(parts if r.random() < 0.8 else parts[1:])
        other = r.random() < 0.3
        out.append({'p': 'Q', 'plat': plat, 'a': '/d/x.png', 'data': '/d', 'data_real': '/e' if other else '/d',
                    'rel_a': 'x' if other else rel, 'rel_b': rel if other else None})
    return out


FOLD = ['', '/', 'ABC', 'aBc', 'Z@[`az{', '/Users/ÉÉ', 'İ', 'K', 'ß', 'Σ', '한A', '😀Z', 'C:\\USERS\\A', 'e\u0301E']


def gen_cases():
    r = random.Random(args.seed)
    cfgs = configs_of(r)
    cases = []
    for i in range(len(cfgs)):
        cases.append({'p': 'T', 'cfg': i})
    for plat in (0, 1, 2, 3):
        for a in FOLD:
            cases.append({'p': 'F', 'plat': plat, 'a': a})
    for _ in range(args.random):
        cases.append({'p': 'F', 'plat': r.randint(0, 3), 'a': ''.join(r.choices(FOLD + SEGS + ['/'], k=r.randint(0, 6)))})
    for i, cfg in enumerate(cfgs):
        for plat in (0, 1, 2) if i % 4 else (0, 1, 2, 3):
            for s in subjects(r, cfg)[:: 1 if i < 60 else 3]:
                cases.append({'p': r.choice('PD'), 'cfg': i, 'plat': plat, 'a': s})
    cases += tool_cases(r, args.random * 2)
    cases += crafted_rels(r, args.random // 3)
    return cfgs, cases


def h(s):
    return s.encode().hex() or '~'


def harness_line(cs, row, kid):
    if cs['p'] == 'T':
        cfg = cs['cfg_obj']
        return f"T {h(cfg['home'])} {h(cfg['home_real'])} {'N' if cfg['data'] is None else h(cfg['data'])} {h(cfg['data_real'])}"
    if cs['p'] == 'F':
        return f"F {cs['plat']} {h(cs['a'])}"
    if cs['p'] in 'PD':
        return f"{cs['p']} {kid} {cs['plat']} {row['skey']}"
    if cs['p'] == 'Q':
        rb = 'N' if cs['rel_b'] is None else h(cs['rel_b'])
        return f"R {cs['plat']} {h(cs['a'])} {h(cs['data'])} {h(cs['rel_a'])} {rb}"
    rb = 'N' if row['rel_b'] is None else row['rel_b']
    return f"R {cs['plat']} {h(cs['a'])} {'N' if cs['data'] is None else h(cs['data'])} {row['rel_a']} {rb}"


def judged_cases():
    cfgs, cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'configs': cfgs, 'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    j = json.loads(p.stdout)
    rows = j['rows']
    assert len(rows) == len(cases)
    ids = {k: i for i, k in enumerate(j['keysets'])}
    keysets = [','.join(v) for v in j['keysets'].values()]
    # contract boundary: an empty key list is never sensitive (judge-free rows, the TS `some` of an empty list)
    keysets.append('')
    empty = len(keysets) - 1
    kept, expect, lines, host = [], [], [], 0
    for cs, row in zip(cases, rows):
        if cs['p'] in 'PD' and row['skey'] is None:
            host += 1  # a null subject key is answered `false` by the host before the entries
            continue
        if cs['p'] == 'T':
            cs = {**cs, 'cfg_obj': cfgs[cs['cfg']]}
        kid = ids.get(f"{cs.get('cfg')}:{cs.get('plat')}")
        kept.append(cs); expect.append(row); lines.append(harness_line(cs, row, kid))
        if cs['p'] in 'PD' and len(kept) % 97 == 0:
            kept.append({**cs, 'empty': True}); expect.append({'real': 'false', 'spec': 'false'})
            lines.append(f"{cs['p']} {empty} {cs['plat']} {row['skey']}")
    (WORK / 'cases.txt').write_text('\n'.join(lines) + '\n')
    (WORK / 'keysets.txt').write_text('\n'.join(keysets) + '\n')
    print(f'{len(cases)} generated, {len(kept)} for the entries, {host} with a null subject key (host answers false)')
    return kept, expect


def want_of(e):
    """(expected line, known difference id or None). KD-1: Unicode toLowerCase, the port folds ASCII only."""
    if e['real'] != e['spec']:
        return e['spec'], 'KD-1'
    return e['real'], None


def build(backend, tag=None, edit=None):
    """Compile check.pruv and list.pruv for one back end and link one runner. A root that the back end rejects with
    the expected gap is left out (its cells wait); any other rejection is returned in `errs`."""
    out = WORK / (tag or f'rs_{backend}')
    src_dir = out / 'src'
    src_dir.mkdir(parents=True, exist_ok=True)
    for f in SOURCES:
        shutil.copyfile(HERE / f, src_dir / f)
    if edit:
        f, old, new = edit
        src = (src_dir / f).read_text()
        assert src.count(old) == 1, (f, old, src.count(old))
        (src_dir / f).write_text(src.replace(old, new))
    sols, objs_of, waits, errs = {}, {}, {}, {}
    for root in ROOTS:
        pdir = out / root
        pdir.mkdir(exist_ok=True)
        built = g.compile_pruv('rs', str(src_dir / f'{root}.pruv'), str(pdir), backend, ['--manifest', str(src_dir / f'{root}.json')])
        if built['rc']:
            e = built['errors']
            want = EXPECTED_WAIT.get((backend, root))
            if want and e and all(x.get('code') == want for x in e):
                waits[root] = e
            else:
                errs[root] = e or built['stderr']
            continue
        if built['ll']:
            objs, err = g.build_llvm_objects(built['ll'], f'senspaths_{root}', str(pdir))
            if err:
                errs[root] = err
                continue
            objs_of[root] = objs
        sols[root] = built['rs']
    stub = out / 'stub.rs'
    stub.write_text('pub fn fold(_: &str, _: i64) -> String { unreachable!() }\n'
                    'pub fn sensitive_path(_: &Vec<String>, _: &str, _: i64) -> bool { unreachable!() }\n'
                    'pub fn sensitive_folder(_: &Vec<String>, _: &str, _: i64) -> bool { unreachable!() }\n'
                    'pub fn is_tool_result_file(_: &str, _: &Option<String>, _: &str, _: &Option<String>, _: i64) -> bool { unreachable!() }\n'
                    'pub fn target_list(_: &str, _: &str, _: &Option<String>, _: &str) -> Vec<String> { unreachable!() }\n')
    # Each rs/llvm module carries its own host allocator symbols, so two of them cannot share one binary: on rs/llvm
    # every root gets its own runner (the other root stubbed, its lines `wait`) and compare() merges the runners.
    groups = [list(sols)] if backend == 'rust' else [[r] for r in sols]
    exes = []
    for group in groups or [[]]:
        src = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand'))
        src = src.replace('@BYTES@', 'as_slice' if backend == 'llvm' and 'check' in group else 'as_bytes')
        for root, key in ROOTS.items():
            src = src.replace(f'@SOL{key}@', sols[root] if root in group else str(stub))
            src = src.replace(f'@HAVE_{key}@', 'true' if root in group else 'false')
        name = '_'.join(group) or 'none'
        harness = out / f'main_{name}.rs'
        harness.write_text(src)
        exe = out / f'runner_{name}'
        extra = [o for r in group for o in objs_of.get(r, [])]
        p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr[-3000:])
        exes.append(exe)
    return exes, waits, errs


def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {e.get('file')}:{e.get('line')}: {str(e.get('message', ''))[:200]}"
    return str(err)[-300:]


def compare(exes, cases, expect, lanes=('hand', 'pruv')):
    got = ['wait|wait'] * len(cases)
    for exe in exes:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt'), str(WORK / 'keysets.txt')], capture_output=True,
                           text=True, timeout=900)
        if p.returncode:
            return None, p.stderr[-500:]
        lines = p.stdout.splitlines()
        assert len(lines) == len(cases)
        got = [b if a == 'wait|wait' else a for a, b in zip(got, lines)]
    diffs, kd, waits = [], {}, 0
    for cs, e, line in zip(cases, expect, got):
        hd, s = line.split('|')
        if s == 'wait':
            waits += 1
            continue
        want, k = want_of(e)
        if k:
            kd[k] = kd.get(k, 0) + 1
        res = {'hand': hd, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, e, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    print(f'cases by kind: {kinds}')
    for _, backend in c.PAIRS:
        exes, waits, errs = build(backend)
        for root, err in waits.items():
            print(f'rs/{backend}: {root}.pruv waits (gap LG-27): {short(err)}')
        for root, err in errs.items():
            print(f'rs/{backend}: {root}.pruv FAILED to build: {short(err)}'); failed = True
        res, err = compare(exes, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, nwait = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({nwait} waiting), {len(diffs)} unexplained differences {by}; '
              f'known differences judged by spec: {kd}')
        for d in diffs[:12]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
MUTANTS = [
    ('paths.pruv', 'fold_no_win32', 'if platform != 0 && platform != 1 {\n    return string_from(path);',
     'if platform != 0 {\n    return string_from(path);'),
    ('paths.pruv', 'fold_takes_at', 'if 65 <= c && c <= 90', 'if 64 <= c && c <= 90'),
    ('check.pruv', 'path_no_same', 'within_key(vec_get::<String>(keys, i), subject_key, true, p) {\n      return true;',
     'within_key(vec_get::<String>(keys, i), subject_key, false, p) {\n      return true;'),
    ('check.pruv', 'folder_one_way', '\n      || crate::paths::within_key(subject_key, vec_get::<String>(keys, i), true, p) {', ' {'),
    ('check.pruv', 'win_sep_for_darwin', '  if platform == 1 {\n    sep = 92;', '  if platform <= 1 {\n    sep = 92;'),
    ('check.pruv', 'last_part_counts', '  if last_tool {\n    inner = tool - 1;\n  }', ''),
    # `index >= 3` would be an equivalent mutant (an inner tool-results part already needs four parts): test 5
    ('check.pruv', 'five_parts', 'return first && index >= 4 && inner > 0;', 'return first && index >= 5 && inner > 0;'),
    ('check.pruv', 'dotdot_allowed', '      if part_is(rel, start, i, "..") {\n        return false;\n      }\n', ''),
    ('check.pruv', 'no_rel_b', '      return tool_result_rel(rel, sep);', '      return false;'),
    ('check.pruv', 'no_jpeg', ' || ends_ci(path, ".jpeg")', ''),
    ('check.pruv', 'case_sensitive_ext', 'return c == e || (65 <= c && c <= 90 && c + 32 == e);', 'return c == e;'),
    ('check.pruv', 'empty_data_ok', 'has_dir = len(dir) > 0;', 'has_dir = true;'),
    ('list.pruv', 'no_dedupe', '    if string_eq(vec_get::<String>(out, i), target) {\n      return move out;\n    }\n', ''),
    ('list.pruv', 'root_gets_sep', '  if len(base) > 0 && base[len(base) - 1] != 47 {\n    out = string_push_str(move out, "/");\n  }\n  out = string_push_str(move out, rel);',
     '  if len(base) > 0 {\n    out = string_push_str(move out, "/");\n  }\n  out = string_push_str(move out, rel);'),
    ('list.pruv', 'no_home_real', '    out = add_home(move out, home_real);', ''),
    ('list.pruv', 'empty_data_dir', '      if len(dir) > 0 {', '      if len(dir) >= 0 {'),
    ('list.pruv', 'no_data_real', '          out = add_data(move out, data_real);', ''),
    ('list.pruv', 'drop_last_home_rel', '  return ".config/opencode";', '  return ".config/opencod";'),
]


def run_mutants(cases, expect):
    results = []
    for f, name, old, new in MUTANTS:
        exes, waits, errs = build('rust', tag=f'mut_{name}', edit=(f, old, new))
        if errs:
            status = f'rejected ({short(next(iter(errs.values())))[:80]})'
        else:
            res, rerr = compare(exes, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exes, waits, errs = build(backend)
        rows = {}
        for n, exe in [(n, e) for n in args.sizes.split(',') for e in exes]:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                hh = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {hh['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(hh['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{hh['allocs_per_round']}"
                      f"{'' if j['check'] == hh['check'] else ' CHECK MISMATCH'}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
