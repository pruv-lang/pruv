"""LMAP-VK differential cases, mutation checks, and performance smoke."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'afb593333'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
SOURCES = 'src/shared/web-sources.ts'
LIMITS = 'src/shared/evidence-types.ts'
# Exact Lair lines (path, first, last, sha256 of the lines joined with '\n').
RANGES = [
    (LIMITS, 55, 55, '75bd5814aa8bfd51b4fd1ac9e71b9474efcbe1a044d214ee37833bbb43c10a64'),
    (SOURCES, 7, 7, '551d41e0ed8821858c3672fcf2b9dc41e58bc986c23e107168eb9e16fc68a20f'),
    (SOURCES, 47, 50, '0ecd39780fe3647af26792fd52ab32210484a55d259bb7d78729798ff7b87b96'),
    (SOURCES, 140, 145, '8014917d25b4adf2c702ac4ced23c3851e6ff6748928ffa197e3aaf8a8c6d6e6'),
    (SOURCES, 154, 225, '27a4ba6ab48d508f2d5a71277dec843557d2181155077b734d17fe470c1781c8'),
    (SOURCES, 229, 231, '6f80918026a7a2ed7fda6038f62463712e4f466227ad419a542203344ffb5105'),
]
EXPORTS = 'export { findSourceByKey };'
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/webcollect.rs'),
}


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    files = {}

    def block(path, first, last, digest):
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [block(*r) for r in RANGES]
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


# ---------------------------------------------------------------- cases
# A url pool per case: each base page has a key and a host; variants (tracking query, upper-case scheme / host) share
# the base key; some urls do not parse (no key; ftp gives a host but no key).
HOSTS = ['example.com', 'docs.example.com', 'a.b.example.com', 'notexample.com', 'x.io', 'news.site.kr', 'localhost',
         'xn--3e0b707e.kr', 'EXAMPLE.net'.lower()]
SITES = [None, [], ['example.com'], ['EXAMPLE.com'], ['example.com', 'x.io'], ['ample.com'], ['b.example.com'],
         ['site.kr', 'localhost'], ['docs.example.com.']]
TEXTS = [None, '', 'x', 'Title', '제목 한국어', '😀', 'a b c', 't' * 199, 't' * 200, 't' * 201, 'x' * 199 + '😀',
         'x' * 198 + '😀', '😀' * 100, '😀' * 101, 'q' * 299, 'q' * 300, 'q' * 301, 'q' * 299 + '😀', 'é' * 250]
STATUS = ['ok', 'empty', 'failed', 'unknown']
CODES = [None, None, 0, 200, 301, 404, 500]
BAD = ['not a url', 'ftp://files.example.com/x', 'mailto:a@b.c', 'http://', '']


def pool(rng, size):
    urls, keys, hosts = [], {}, {}
    for j in range(size):
        host = rng.choice(HOSTS)
        path = f'/p{j}' if rng.random() < 0.8 else f'/p{j}/'
        base = f'https://{host}{path}'
        key = base
        urls.append(base)
        keys[base] = key
        hosts[base] = host
        for variant in (f'{base}?utm_source=x', f'HTTPS://{host.upper()}{path}', f'{base}#frag'):
            if rng.random() < 0.3:
                urls.append(variant)
                keys[variant] = key
                hosts[variant] = host
    for bad in BAD:
        if rng.random() < 0.3:
            urls.append(bad)
            if bad.startswith('ftp://'):
                hosts[bad] = 'files.example.com'
    return urls, keys, hosts


def drop_none(record):
    return {k: v for k, v in record.items() if v is not None}


def gen_collect(rng, events_n, results_max, url_n, ids_n, search_p=0.5):
    urls, keys, hosts = pool(rng, url_n)
    pick_url = lambda: rng.choice(urls)
    events = []
    for e in range(events_n):
        act = 'search' if rng.random() < search_p else rng.choice(['open', 'find'])
        results = None
        if rng.random() < 0.85:
            results = [drop_none({'url': pick_url(), 'title': rng.choice(TEXTS), 'snippet': rng.choice(TEXTS)})
                       for _ in range(rng.randrange(results_max + 1))]
        event = {'itemId': f'i{rng.randrange(ids_n)}' if rng.random() < 0.7 else f'u{e}', 'action': act,
                 'query': rng.choice(TEXTS) if act == 'search' or rng.random() < 0.1 else None,
                 'url': (pick_url() if rng.random() < 0.9 else rng.choice([None, ''])) if act != 'search' or rng.random() < 0.1 else None,
                 'finalUrl': rng.choice([None, '', pick_url(), pick_url()]) if act != 'search' or rng.random() < 0.05 else None,
                 'results': results, 'status': rng.choice(STATUS), 'code': rng.choice(CODES),
                 'error': rng.choice(TEXTS) if rng.random() < 0.4 else None}
        events.append(drop_none(event))
    return {'op': 'C', 'events': events, 'sites': rng.choice(SITES), 'keys': keys, 'hosts': hosts}


def gen_find(rng, n, aliases_max):
    urls, keys, hosts = pool(rng, n + 4)
    good = [u for u in urls if u in keys]
    sources = []
    for _ in range(n):
        record = {'url': rng.choice(urls)}
        if rng.random() < 0.6:
            record['alias'] = [rng.choice(good) for _ in range(rng.randrange(1, aliases_max + 1))]
        sources.append(record)
    key = rng.choice([keys[rng.choice(good)], keys[rng.choice(good)], 'https://none.example/x', ''])
    return {'op': 'F', 'sources': sources, 'key': key, 'keys': keys}


def generate(seed, count):
    rng = random.Random(seed)
    cases = []
    # fixed: empty, each act / status alone, the 200 / 500 caps, duplicate item ids, and a redirect chain.
    cases.append({'op': 'C', 'events': [], 'sites': None, 'keys': {}, 'hosts': {}})
    h = {'https://a.com/1': 'a.com', 'https://a.com/2': 'a.com', 'https://b.com/1': 'b.com', 'ftp://a.com/x': 'a.com'}
    k = {u: u for u in h if not u.startswith('ftp')}
    k['https://a.com/1?utm_x=1'] = 'https://a.com/1'
    h['https://a.com/1?utm_x=1'] = 'a.com'
    for status in STATUS:
        for act in ('search', 'open', 'find'):
            cases.append({'op': 'C', 'sites': ['a.com'], 'keys': k, 'hosts': h, 'events': [
                {'itemId': 'x', 'action': act, 'query': 'q', 'url': 'https://a.com/1?utm_x=1', 'finalUrl': 'https://b.com/1',
                 'results': [{'url': 'https://a.com/1', 'title': 'T'}, {'url': 'https://b.com/1', 'snippet': 'S'},
                             {'url': 'ftp://a.com/x', 'title': 'F'}], 'status': status, 'code': 200, 'error': 'E'}]})
    cases.append({'op': 'C', 'sites': None, 'keys': k, 'hosts': h, 'events': [
        {'itemId': 's', 'action': 'search', 'query': 'first', 'status': 'ok', 'results': [{'url': 'https://a.com/1'}]},
        {'itemId': 'o', 'action': 'open', 'url': 'https://b.com/1', 'finalUrl': 'https://a.com/1', 'status': 'ok', 'code': 301},
        {'itemId': 's', 'action': 'search', 'query': 'last', 'status': 'failed', 'error': '', 'results': [{'url': 'https://a.com/2', 'title': 'two'}]},
        {'itemId': 'p', 'action': 'find', 'url': 'https://a.com/1?utm_x=1', 'status': 'unknown', 'error': 'gone',
         'results': [{'url': 'https://a.com/1', 'title': 'same'}, {'url': 'https://a.com/2', 'title': 'other'}]}]})
    caps = {f'https://c{j}.example.com/': f'c{j}.example.com' for j in range(700)}
    cases.append({'op': 'C', 'sites': ['example.com'], 'keys': {u: u for u in caps}, 'hosts': caps, 'events': [
        {'itemId': f's{e}', 'action': 'search', 'query': f'q{e}', 'status': 'ok',
         'results': [{'url': f'https://c{(e * 3 + r) % 700}.example.com/', 'title': f't{e}'} for r in range(4)]} for e in range(230)]
        + [{'itemId': f'o{e}', 'action': 'open', 'url': f'https://c{650 + e}.example.com/', 'status': 'ok'} for e in range(20)]})
    # the search cap alone: 201 searches with no results (trimmed comes only from the 200-search cap).
    cases.append({'op': 'C', 'sites': None, 'keys': {}, 'hosts': {}, 'events': [
        {'itemId': f'q{e}', 'action': 'search', 'query': f'q{e}', 'status': 'empty'} for e in range(201)]})
    cases.append({'op': 'C', 'sites': None, 'keys': {}, 'hosts': {}, 'events': [
        {'itemId': f'q{e}', 'action': 'search', 'query': f'q{e}', 'status': 'empty'} for e in range(200)]})
    for j in range(6):
        cases.append(gen_find(rng, j * 3, 2))
    fixed = len(cases)
    for n in range(count):
        if n % 5 == 4:
            cases.append(gen_find(rng, rng.randrange(0, 12), 3))
        elif n % 50 == 49:
            cases.append(gen_collect(rng, rng.randrange(150, 400), 8, 300, 400, 0.7))
        else:
            cases.append(gen_collect(rng, rng.randrange(0, 12), 5, rng.randrange(1, 10), rng.randrange(1, 6)))
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode('utf-8').hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    keys = case['keys']
    if case['op'] == 'F':
        parts = ['F', text(case['key']), str(len(case['sources']))]
        for s in case['sources']:
            alias = s.get('alias', [])
            parts += [opt(keys.get(s['url'])), str(len(alias)), *[text(keys[a]) for a in alias]]
        return ' '.join(parts) + '\n'
    hosts = case['hosts']
    sites = case['sites'] or []
    parts = ['C', str(len(sites)), *[text(s) for s in sites], str(len(case['events']))]
    for e in case['events']:
        url, final = e.get('url'), e.get('finalUrl')
        parts += [text(e['itemId']), str(['search', 'open', 'find'].index(e['action'])), opt(e.get('query')), opt(url),
                  opt(keys.get(url) if url else None), opt(hosts.get(url) if url else None), opt(final),
                  opt(keys.get(final) if final else None)]
        results = e.get('results', [])
        parts.append(str(len(results)))
        for r in results:
            parts += [text(r['url']), opt(keys.get(r['url'])), opt(hosts.get(r['url'])), opt(r.get('title')), opt(r.get('snippet'))]
        parts += [str(STATUS.index(e['status'])), '~' if e.get('code') is None else str(e['code']), opt(e.get('error'))]
    return ' '.join(parts) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'])
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {[l for l in result.stderr.splitlines() if l.startswith("kd-differ")][0]} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, expected, [harness_line(case) for case in cases]


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = []
    solution = HERE / spec['hand']
    if not backend:
        extra = ['--cfg', 'lane_hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('searches_cap', 'root', 'fn searches_max() -> usize ensures result == 200 { return 200; }', 'fn searches_max() -> usize ensures result == 199 { return 199; }'),
    ('sources_cap', 'root', 'fn sources_max() -> usize ensures result == 500 { return 500; }', 'fn sources_max() -> usize ensures result == 499 { return 499; }'),
    ('title_max', 'root', 'fn title_max() -> usize ensures result == 200 { return 200; }', 'fn title_max() -> usize ensures result == 201 { return 201; }'),
    ('query_max', 'root', 'fn query_max() -> usize ensures result == 300 { return 300; }', 'fn query_max() -> usize ensures result == 299 { return 299; }'),
    ('error_empty_kept', 'root', '      if len(t) == 0 { return None; }\n', ''),
    ('n_zero_based', 'root', 'Source { n: n + 1, url', 'Source { n: n, url'),
    ('scope_flip', 'root', 'len(sites) > 0 && !host_within(host, sites)', 'len(sites) > 0 && host_within(host, sites)'),
    ('scope_empty', 'root', 'len(sites) > 0 && !host_within(host, sites)', '!host_within(host, sites)'),
    ('title_last_wins', 'root', 'if unset(source.title) {', 'if true {'),
    ('snippet_from_title', 'root', 'source.snippet = Some(clip(t, snippet_max()))', 'source.snippet = Some(clip(t, title_max() - 1))'),
    ('from_dup', 'root', 'if vec_get::<usize>(source.from, k) == i { return; }', 'if false { return; }'),
    ('alias_own', 'root', 'if string_eq(known_key, source.key) || len(source.alias) >= 2 {', 'if len(source.alias) >= 2 {'),
    ('alias_three', 'root', 'len(source.alias) >= 2 {', 'len(source.alias) >= 3 {'),
    ('alias_dup', 'root', 'if string_eq(a.key, known_key) { return; }', 'if false { return; }'),
    ('empty_open', 'root', 'St::Empty => { return Open::Unknown; }', 'St::Empty => { return Open::Done; }'),
    ('latest_first', 'root', '          let old: usize = replace(inout order[s], e);\n', ''),
    ('trimmed_search', 'root', '        trimmed = true;\n        continue;', '        continue;'),
    ('no_final_lookup', 'root', '        if given(ev.final_url) {\n          match fk {', '        if false {\n          match fk {'),
    ('code_kept', 'root', '  source.code = ev.code;\n', ''),
    ('error_kept', 'root', '  source.error = clip_set(ev.error, error_max());\n', ''),
    ('final_not_known', 'root', '    if given(ev.final_url) {\n      match fk {', '    if false {\n      match fk {'),
    ('final_no_alias', 'root', '  if given(ev.final_url) {\n    match ev.final_url {', '  if false {\n    match ev.final_url {'),
    ('same_no_title', 'root', 'title_at(inout sources, s, res.title);', ''),
    ('open_result_from', 'root', 'fill_at(inout sources, t, res, None);', 'fill_at(inout sources, t, res, Some(1));'),
    ('find_no_alias', 'root', 'if string_eq(vec_get::<String>(s.alias, a), key) { return Some(i); }', 'if false { return Some(i); }'),
    ('find_last', 'root', '        if string_eq(k, key) { return Some(i); }', '        if string_eq(k, key) && i > 0 { return Some(i); }'),
]


def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / PIECES[piece]['manifest'], dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<24} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=10000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.webcollect-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
