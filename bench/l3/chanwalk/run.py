"""LMAP-PA: pinned Node cases, rs/rust and rs/llvm, mutants and perf smoke."""
import argparse
import importlib.util
import itertools
import json
import random
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand'
CAP = 4194304
MARKER = 'claude/channel'


def gen_cases(seed, random_count):
    r = random.Random(seed)
    cases = [{'p': 'C'}]
    names = ['', 'a', '@', 'a@b', 'a@', '@a', 'a@@b', 'a b', 'a-b_9.Z',
             'a@b\n', 'é@a', 'a@é', '🙂', '\t', 'a/b', ' a@b ']
    for n in (99, 100, 101):
        names.extend(['a' * n, 'a' * n + '@b', 'a@' + 'b' * n, 'a' * n + '@' + 'b' * n])
    for p in ('P', 'S'):
        cases.extend(dict(p=p, name=name) for name in names)
    cases.extend(dict(p='E', name=name) for name in [
        '', '/', '.js', '..js', '.hidden.JS', '/a/.ts', '/a/b.TS///', 'a.ts/xx',
        'a.js ', 'a.json', 'foo.', 'foo..', '/a.js/b', '/é.PY',
        *('a.' + ext for ext in ('ts', 'mts', 'cts', 'js', 'mjs', 'cjs', 'py')),
    ])
    cases.extend(dict(p='T', size=size, max=cap, text=text)
                 for cap in (0, CAP) for size in (cap - 1, cap, cap + 1)
                 for text in ('', MARKER[:-1], MARKER, 'é' + MARKER, MARKER + '🙂',
                              'claude/channeclaude/channel', 'Claude/channel'))
    cases.extend(dict(p='A', dir=d, file=f, depth=depth, kind=kind, code=code)
                 for d, f, depth, kind, code in itertools.product(
                     (False, True), (False, True), (0, 1, 2), (0, 1, 2), (False, True)))
    paths = ['', '/a', '/', '//host/share', 'C:/a', 'C:\\a', '\\share', '\\\\host\\share',
             'C:a', '0:/a', 'é:/a', 'a/b', 'a\\b']
    cases.extend(dict(p='W', ok=ok, platform=platform, words=words)
                 for ok in (False, True) for platform in (0, 1)
                 for words in ([], paths, ['relative'] * 39 + ['/39', '/40']))
    cases.extend(dict(p='I', ids=['present@x', 'bad', 'wrong@x', 'x@y', 'a@b'],
                      present=[1, 0, 0, 0, 0], arrays=[1, 1, 0, 2, 1], have=have, max=cap)
                 for have, cap in [(0, 0), (0, 1), (1, 3), (2, 1), (0, 10)])

    def fixture(fs=(), plugins=None, mcp=(), project='/project'):
        return dict(p='X', fs=list(fs), plugins=plugins, mcp=list(mcp), project=project)

    base = [
        ['/plugin', 'd', 0, ''], ['/plugin/.hidden', 'd', 0, ''],
        ['/plugin/.hidden/hit.js', 'f', CAP, MARKER], ['/plugin/node_modules', 'd', 0, ''],
        ['/plugin/node_modules/hit.js', 'f', CAP, MARKER],
        ['/plugin/sub', 'd', 0, ''], ['/plugin/sub/deep', 'd', 0, ''],
        ['/plugin/sub/deep/hit.js', 'f', CAP, MARKER],
        ['/plugin/sub/ignored.txt', 'f', CAP, MARKER],
        ['/plugin/sub/unreadable.js', 'x', CAP, MARKER],
        ['/plugin/sub/wide.ts', 'f', CAP + 1, MARKER],
        ['/direct.PY', 'f', CAP, MARKER],
    ]
    installs = [{'installPath': '/missing'}, None, {'installPath': 1}, {'installPath': '/plugin'}]
    plugins = [['telegram@claude-plugins-official', installs], ['bad', installs],
               ['object@x', {'installPath': '/plugin'}], ['real@x', installs]]
    cmd = {'command': '/direct.PY'}
    mcp = [('/project', [
        ['bad!', cmd], ['bad-command', {'command': 1, 'args': ['/direct.PY']}],
        ['filtered', {'command': '', 'args': [3, None] + ['r'] * 38 + ['/direct.PY']}],
        ['too-late', {'command': '', 'args': ['r'] * 39 + ['/direct.PY']}],
        ['folder', {'command': '/plugin'}], ['direct', cmd]]),
        ('/', [['direct', cmd], ['parent', cmd]])]
    cases.append(fixture())
    cases.append(fixture(base, plugins, mcp))
    cases.append(fixture(base + [['/plugin/sub/hit.MTS', 'f', CAP, MARKER]], plugins, mcp))
    cases.append(fixture(base, plugins, [('/project', None), ('/', [['parent', cmd]])]))
    for count in (199, 200, 201):
        files = [['/plugin', 'd', 0, ''], ['/plugin/sub', 'd', 0, '']]
        files += [[f'/plugin/sub/{i}.ts', 'f', 1, ''] for i in range(count)]
        files.append(['/plugin/hit.ts', 'f', 1, MARKER])
        cases.append(fixture(files, plugins))
    many_plugins = [[f'plugin{i}@x', [{'installPath': '/missing' if i < 100 else '/plugin'}]]
                    for i in range(205)]
    cases.append(fixture([['/plugin', 'd', 0, ''], ['/plugin/hit.ts', 'f', 1, MARKER]], many_plugins))
    many_servers = [[f'server{i}', cmd] for i in range(104)]
    cases.append(fixture(base, None, [('/project', many_servers), ('/', [['parent', cmd]])]))
    cases.append(fixture(base, None, [('/project', [[f'skip{i}!', cmd] for i in range(100)]
                                    + [['beyond', cmd]]), ('/', [['parent', cmd]])]))
    deep = '/' + '/'.join(['p'] * 34)
    dirs = [deep]
    for _ in range(33):
        dirs.append(dirs[-1].rsplit('/', 1)[0])
    cases.append(fixture(base, None, [(dirs[k], [[f'level{k}', cmd]]) for k in (0, 31, 32)], deep))

    for i in range(random_count):
        p = r.choice('PSETAX')
        if p in 'PS':
            text = ''.join(r.choices('ab.-_@\t é\n1Z', k=r.randrange(130)))
            if p == 'P' and i % 3 == 0:
                text = r.choice(['a', 'a' * 100, 'a' * 101]) + '@' + r.choice(['b', text])
            cases.append(dict(p=p, name=text))
        elif p == 'E':
            cases.append(dict(p=p, name=r.choice(['/', '/a/', '/.x/', '']) +
                              r.choice(['', '.', 'a.', 'a..', '한.']) +
                              r.choice(['py', 'TS', 'mJs', 'o', 'json', 'js ', ''])))
        elif p == 'T':
            fragment = r.choice([MARKER, MARKER[:-1], ''])
            cases.append(dict(p=p, size=CAP + r.randrange(-2, 3), max=CAP,
                              text='c' * r.randrange(150) + fragment + 'é' * r.randrange(5)))
        elif p == 'A':
            cases.append(dict(p=p, dir=bool(r.getrandbits(1)), file=bool(r.getrandbits(1)),
                              depth=r.randrange(3), kind=r.randrange(3), code=bool(r.getrandbits(1))))
        else:
            fs = [['/plugin', 'd', 0, '']]
            for j in range(r.randrange(9)):
                fs.append([f'/plugin/{j}.' + r.choice(['js', 'ts', 'txt']),
                           r.choice(['f', 'x', 'o']), r.choice([1, CAP, CAP + 1]), r.choice(['', MARKER])])
            cases.append(fixture(fs, plugins, mcp))
    return cases


def entries(pairs):
    """Object.fromEntries overwrites duplicates and enumerates array-index keys first."""
    def key(item):
        s = item[0]
        if re.fullmatch(r'0|[1-9][0-9]{0,9}', s) and int(s) < 2**32 - 1:
            return int(s)
        return 2**32
    return sorted(dict(pairs or []).items(), key=key)


def hx(text):
    return text.encode().hex() or '-'


def harness_line(c):
    p = c['p']
    tokens = [p]

    def add(*values):
        tokens.extend(str(int(v)) if isinstance(v, bool) else str(v) for v in values)

    def words(values):
        add(len(values), *(hx(v) for v in values))

    if p in ('P', 'S', 'E'):
        add(hx(c['name']))
    elif p == 'T':
        add(c['size'], c['max'], hx(c['text']))
    elif p == 'A':
        add(*(c[k] for k in ('dir', 'file', 'depth', 'kind', 'code')))
    elif p == 'W':
        add(c['ok'], c['platform'])
        words(c['words'])
    elif p == 'I':
        add(c['max'], c['have'])
        words(c['ids'])
        add(*c['present'], *c['arrays'])
    elif p == 'X':
        add(hx(c['project']), len(c['fs']))
        for path, kind, size, text in c['fs']:
            add(hx(path), kind, size, hx(text))
        plugins = entries(c['plugins'])
        add(len(plugins))
        for name, installs in plugins:
            array = isinstance(installs, list)
            add(hx(name), array)
            words([x['installPath'] for x in installs if isinstance(x, dict)
                   and isinstance(x.get('installPath'), str)] if array else [])
        add(len(c['mcp']))
        for directory, pairs in c['mcp']:
            servers = entries(pairs)
            add(hx(directory), len(servers))
            for name, config in servers:
                config = config if isinstance(config, dict) else {}
                command = config.get('command')
                args = config.get('args')
                ok = isinstance(command, str)
                add(hx(name), ok)
                words(([command] + ([v for v in args if isinstance(v, str)]
                                    if isinstance(args, list) else [])) if ok else [])
    return ' '.join(tokens)


MUTANTS = [
    ('plugin_second_at', 'at != 0 || i == 0', 'i == 0'),
    ('plugin_left_99', 'i > 100 ||', 'i > 99 ||'),
    ('plugin_right_99', 'n - i - 1 > 100', 'n - i - 1 > 99'),
    ('server_cap_99', 'n == 0 || n > 100', 'n == 0 || n > 99'),
    ('server_no_space', '&& c != 32 {', '{'),
    ('bytes_exclusive', 'if size > max {', 'if size >= max {'),
    ('no_final_match', 'while i <= n - width', 'while i < n - width'),
    ('walk_too_deep', 'if depth < 1 &&', 'if depth < 2 &&'),
    ('walk_hidden', '&& name_kind == 0 { return 1;', '{ return 1;'),
    ('walk_non_code', 'if is_file && ext_is_code {', 'if is_file {'),
    ('extension_case_sensitive', 'lower(name[start + j]) ==', 'name[start + j] =='),
    ('extension_no_py', '.cjs.py ', '.cjs.xy '),
    ('posix_drive', 'if platform != 0 { return false; }', 'if platform < 0 { return false; }'),
    ('word_limit_39', 'i < usize(mcp_pick_limit())', 'i + 1 < usize(mcp_pick_limit())'),
    ('id_presence_ignored', 'vec_get::<i64>(present, i64(i)) == 0 && ', ''),
    ('id_array_ignored', ' && vec_get::<i64>(installs_array, i64(i)) != 0', ''),
    ('id_start_at_zero', 'let mut count: i64 = have;', 'let mut count: i64 = 0;'),
]


def build(g, backend, tag, root=ROOT):
    out = WORK / tag
    out.mkdir(exist_ok=True, parents=True)
    manifest = root.with_name('pruv.json')
    if root != ROOT:
        manifest.write_text((HERE / 'pruv.json').read_text())
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    binding = (HERE / 'harness.rs').read_text().replace('@SOL@', str(sol['rs'])).replace('@HAND@', str(HAND))
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'chanwalk', str(out))
        if err:
            raise RuntimeError(err)
        owned = 'sol::pruv_owned::PruvOwned<i64>'
        binding = binding.replace('@OUTIMPL@', f'impl Ints for {owned} {{ fn ints(&self) -> &[i64] {{ self.as_slice() }} }}')
        binding = binding.replace('@PRESENT@', f'&<super::{owned}>::from_slice(present)')
        binding = binding.replace('@ARRAYS@', f'&<super::{owned}>::from_slice(arrays)')
    binding = binding.replace('@OUTIMPL@', '').replace('@PRESENT@', 'present').replace('@ARRAYS@', 'arrays')
    harness = out / 'main.rs'
    harness.write_text(binding)
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], check=True)
    return exe, None


def judged_cases(args):
    cases = gen_cases(args.seed, args.random)
    case_json, case_text = WORK / 'cases.json', WORK / 'cases.txt'
    case_json.write_text(json.dumps(cases))
    case_text.write_text(''.join(harness_line(cs) + '\n' for cs in cases))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), args.lair_copy or '-', str(case_json)],
                       capture_output=True, text=True, check=True)
    expected = [line.split('\t') for line in p.stdout.splitlines()]
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} verdicts for {len(cases)} cases')
    return cases, case_text, expected


def compare(exe, case_text, expected, lanes=(0, 1)):
    p = subprocess.run([str(exe), 'cases', str(case_text)], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return [], p.stderr
    actual = [line.split('\t') for line in p.stdout.splitlines()]
    if len(actual) != len(expected) or any(len(row) != 2 for row in actual):
        raise RuntimeError('invalid harness output')
    return [(i, lane, e[1], row[lane]) for i, (row, e) in enumerate(zip(actual, expected))
            for lane in lanes if row[lane] != e[1]], None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1500)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--lair-copy', help='directory containing the pinned src/backend/claude-channels.ts')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('rounds must be positive and random nonnegative')
    source = ROOT.read_text()
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    names = pattern.findall(source)
    if names != pattern.findall((HAND / 'chanwalk.rs').read_text()):
        raise RuntimeError('function name/order mismatch')
    print(f'structure: {len(names)} fns in the same order')
    WORK.mkdir(exist_ok=True)
    if args.only != 'perf':
        cases, case_text, expected = judged_cases(args)
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    failed = False
    if args.only in (None, 'cases', 'perf'):
        for _, backend in common.PAIRS:
            exe, err = build(g, backend, 'rs_' + backend)
            if err:
                print(f'rs/{backend}: compile/verify failed: {err}')
                failed = True
                continue
            if args.only != 'perf':
                diffs, err = compare(exe, case_text, expected)
                kd = sum(a != b for a, b in expected)
                print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences, {kd} known differences')
                if err:
                    print(err)
                for i, lane, want, actual in diffs[:8]:
                    print(f'  case {i} lane {lane} {str(cases[i])[:200]}: want {want[:200]!r}, got {actual[:200]!r}')
                failed |= bool(err or diffs)
            if args.only != 'cases':
                for cell in ('plugin_m', 'plugin_l', 'server_m', 'server_l', 'text_l', 'tiny'):
                    p = subprocess.run([str(exe), 'perf', str(args.rounds), cell],
                                       capture_output=True, text=True, check=True, timeout=3600)
                    rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
                    h, s = rows['hand'], rows['pruv']
                    failed |= h['check'] != s['check']
                    print(f'rs/{backend} {cell} smoke, loaded: {s["median_ns"] / max(h["median_ns"], 1):.3f}x'
                          + (' CHECK MISMATCH' if h['check'] != s['check'] else ''))
    if args.only in (None, 'mutants'):
        results = {}
        for name, old, new in MUTANTS:
            if source.count(old) != 1:
                raise RuntimeError(f'mutant anchor mismatch: {name}')
            root = WORK / 'mutants' / name / 'root.pruv'
            root.parent.mkdir(parents=True, exist_ok=True)
            root.write_text(source.replace(old, new, 1))
            exe, err = build(g, 'rust', 'mut_' + name, root)
            if err:
                status = 'rejected'
            else:
                diffs, crash = compare(exe, case_text, expected, lanes=(1,))
                status = 'detected' if diffs or crash else 'SURVIVED'
            results[name] = status
            failed |= status == 'SURVIVED'
            print(f'mutant {name}: {status}')
        (WORK / 'mutants.json').write_text(json.dumps(results, indent=2))
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
