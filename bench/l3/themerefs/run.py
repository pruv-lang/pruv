"""LMAP-WC differential cases, mutation checks, and performance smoke (Lair src/logic/theme-package.ts reference rewrite and
license rows)."""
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
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = '9c8d6e0f8'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
PACKAGE = 'src/logic/theme-package.ts'
# (path, first, last, sha256): createThemePackageReferences (the host's Map maker) and the three ported functions.
RANGES = [
    (PACKAGE, 231, 233, '25240b2fcf8a9128bd9ff984c198b36dc6e3ffaff173d1e12ba95540c5365128'),
    (PACKAGE, 235, 260, '835a3880149ac14f560eeaf9b5497a04f5400ac97f9532c5436126b896d29bbc'),
    (PACKAGE, 262, 266, 'b14ede77523e052b1a0009b054e035b28921672788fbc14ba52293c7de6c2c77'),
    (PACKAGE, 268, 278, '01988a3703342ab172b1d34a1affa063e88ec5e4029e2c89096693fdc45dff8a'),
]
HAND = 'hand/themerefs.rs'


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
    lines = source(copy, PACKAGE).split('\n')
    blocks = []
    for path, first, last, digest in RANGES:
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(text)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


AREAS = 5          # window, sidebar, chat, panel, target (target is not in THEME_BG_AREAS: always dropped)
FITS = 4
POSITIONS = 5
LICENSES = 7
ALPHA = list('abcdefghijklmnopqrstuvwxyz0123456789-_./ ') + ['é', '😀', '中', 'İ', '\x00', '\n']
FLOATS = [0.0, -0.0, 1.0, 0.5, 0.1 + 0.2, 1e-300, 5e-324, 1.7976931348623157e308, -3.25, 400.0, 700.0, 12.0]
KEYS = ['accent', 'bg', 'font-ui', 'font-code', 'radius', 'text', 'line', 'x', 'é키', '😀', '-', '_a', '__proto__x', 'constructor',
        'toString', 'a.b', '1a', '01', '-1', '1.5', '4294967295', '99999999999']


def font_id(rng):
    if rng.random() < 0.2:
        return ''.join(rng.choice('0123456789') for _ in range(16))
    return ''.join(rng.choice('0123456789abcdef') for _ in range(16))


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n):
        return ''.join(rng.choice(ALPHA) for _ in range(n))

    def font(**kw):
        f = dict(file=pick(['a.woff2', 'b.ttf', '', 'é.otf']), family=pick(['Inter', 'Noto Sans KR', '', '글꼴 😀']),
                 weight=pick([400.0, 700.0, 0.0, -0.0, 350.5, 1e-300]), style=pick(['normal', 'italic', '']),
                 license=pick(['OFL-1.1', 'MIT', '', 'custom é']), source=pick(['https://x.test/f', '', 'user']),
                 notice=pick(['absent', None, '', '0123456789abcdef', 'ffffffffffffffff']))
        f.update(kw)
        return f

    def source_(**kw):
        s = dict(license=rng.randrange(LICENSES), source=pick([None, '', 'https://icons.test', 'é']),
                 notice=pick([None, '', 'n1', 'n2', 'missing', 'é😀']))
        s.update(kw)
        return s

    def icons():
        if rng.random() < 0.3:
            return None
        return dict(file=pick(['', 'abcdef0123456789.json', 'é']), count=pick([0, 1, 37, -5, 2 ** 53 - 1, -(2 ** 53 - 1)]),
                    sources=[source_() for _ in range(rng.randrange(0, 4))])

    def bg(area, names):
        return dict(area=area, image=pick([None, '', *names, 'missing.png', 'é😀.png']), opacity=pick(FLOATS),
                    fit=rng.randrange(FITS), position=rng.randrange(POSITIONS), blur=pick(FLOATS),
                    range=pick([None, [0, 255], [3, 200], [255, 0]]))

    def value(files):
        kind = rng.randrange(4)
        if kind == 0:
            return dict(t='s', s=rtext(rng.randrange(0, 6)))
        if kind == 1:
            return dict(t='n', n=pick(FLOATS))
        return dict(t='f', list=[[rng.random() < 0.6, pick(files + ['local-name', '', 'é', 'gone.woff2'])]
                                 for _ in range(rng.randrange(0, 5))])

    def vmap(files, n):
        keys = rng.sample(KEYS, min(n, len(KEYS)))
        return [[k, value(files)] for k in keys]

    def refs_(files, ids):
        return [[pick(files), pick(ids), font()] for _ in range(rng.randrange(0, 7))]

    def add(op, **fields):
        cases.append({'op': op, **fields})

    def theme_case(files, ids, names, nvals=6):
        frefs = refs_(files, ids)
        images = [[pick(names), pick(['f1.png', 'f2.webp', '', 'é.png']), pick([None, [0, 255], [9, 9]])]
                  for _ in range(rng.randrange(0, 5))]
        areas = rng.sample(range(AREAS), rng.randrange(0, AREAS + 1))
        add('R', name=pick(['', 'Theme', '테마 😀']), values=vmap(files, rng.randrange(0, nvals)), light=vmap(files, rng.randrange(0, nvals)),
            dark=vmap(files, rng.randrange(0, nvals)), bgs=[bg(a, names) for a in areas],
            fonts=[[font_id(rng), font()] for _ in range(rng.randrange(0, 3))], icons=icons(), images=images, refs=frefs)

    # --- R fixed shapes
    add('R', name='', values=[], light=[], dark=[], bgs=[], fonts=[], icons=None, images=[], refs=[])
    f1, f2 = font(file='a.woff2', notice='0123456789abcdef'), font(file='b.ttf', notice=None)
    # same id from two files: first place, last value; values/light/dark order; a missing file drops the whole key
    add('R', name='t', values=[['font-ui', dict(t='f', list=[[True, 'b'], [False, 'sys'], [True, 'a']])],
                               ['font-code', dict(t='f', list=[[True, 'a'], [True, 'nope']])], ['x', dict(t='n', n=-0.0)]],
        light=[['font-ui', dict(t='f', list=[[True, 'c']])]], dark=[['k', dict(t='f', list=[])], ['t', dict(t='s', s='')]],
        bgs=[], fonts=[['ffffffffffffffff', f1]], icons=None, images=[],
        refs=[['a', '1111111111111111', f1], ['b', '2222222222222222', f2], ['c', '1111111111111111', f2], ['a', '3333333333333333', f2]])
    # backgrounds: every image state per area, range kept or replaced, target dropped, catalog order out of input order
    for image in (None, '', 'p', 'q', 'gone'):
        for rng_ in (None, [1, 2]):
            add('R', name='b', values=[], light=[], dark=[], fonts=[], icons=None, refs=[],
                bgs=[dict(area=a, image=image, opacity=0.5, fit=a % FITS, position=a, blur=a * 1.5, range=rng_) for a in (4, 3, 1, 0, 2)],
                images=[['p', 'p.png', None], ['q', 'q.png', [7, 8]], ['p', 'p2.png', [0, 1]]])
    for _ in range(3000):
        theme_case(['a', 'b', 'c', 'd.woff2', '', 'é'], ['1111111111111111', '2222222222222222', '0000000000000000', font_id(rng)],
                   ['p', 'q', '', 'é'])

    # --- I icon notice
    for notice in (None, '', 'n1', 'n2', 'missing', 'é😀'):
        for notices in ([], [['n1', 'f1.txt']], [['n1', ''], ['n2', 'f2.txt']], [['n1', 'a'], ['n1', 'b']], [['', 'x'], ['é😀', 'y']]):
            for src in (None, '', 's'):
                add('I', source=source_(notice=notice, source=src), notices=notices)
    for _ in range(1500):
        add('I', source=source_(), notices=[[pick(['n1', 'n2', '', 'é😀', 'x']), pick(['', 'f.txt', 'é'])] for _ in range(rng.randrange(0, 4))])

    # --- C licenses
    add('C', fonts=[], icons=None)
    add('C', fonts=[], icons=dict(file='', count=0, sources=[]))
    for notice in ('absent', None, '', 'x'):
        add('C', fonts=[['1234567890123456', font(notice=notice)], ['abcdef0123456789', font(notice='y')]],
            icons=dict(file='i.json', count=3, sources=[source_(notice=n) for n in (None, '', 'n1')]))
    for _ in range(1500):
        ids = list(dict.fromkeys(font_id(rng) for _ in range(rng.randrange(0, 5))))
        add('C', fonts=[[i, font()] for i in ids], icons=icons())

    fixed = len(cases)
    for _ in range(count):
        kind = rng.randrange(3)
        if kind == 0:
            files = [rtext(rng.randrange(0, 3)) for _ in range(rng.randrange(1, 5))]
            theme_case(files, [font_id(rng) for _ in range(rng.randrange(1, 4))], [rtext(rng.randrange(0, 2)) for _ in range(3)], 12)
        elif kind == 1:
            names = [rtext(rng.randrange(0, 3)) for _ in range(3)]
            add('I', source=source_(notice=pick([None, *names])), notices=[[pick(names), rtext(rng.randrange(0, 3))] for _ in range(rng.randrange(0, 5))])
        else:
            ids = list(dict.fromkeys(font_id(rng) for _ in range(rng.randrange(0, 6))))
            add('C', fonts=[[i, font(family=rtext(3), notice=pick(['absent', None, '', rtext(2)]))] for i in ids], icons=icons())
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    def bits(value):
        return str(struct.unpack('<Q', struct.pack('<d', value))[0])

    def font(f):
        notice = ['A'] if f['notice'] == 'absent' else ['N'] if f['notice'] is None else ['I', text(f['notice'])]
        return [text(f['file']), text(f['family']), bits(f['weight']), text(f['style']), text(f['license']), text(f['source']), *notice]

    def vmap(pairs):
        out = [len(pairs)]
        for k, v in pairs:
            out.append(text(k))
            if v['t'] == 's':
                out += ['T', text(v['s'])]
            elif v['t'] == 'n':
                out += ['N', bits(v['n'])]
            else:
                out += ['F', len(v['list'])]
                for file, name in v['list']:
                    out += ['F' if file else 'L', text(name)]
        return out

    def rng_(r):
        return ['~'] if r is None else ['R', r[0], r[1]]

    def icons(i):
        if i is None:
            return ['~']
        out = ['I', text(i['file']), i['count'], len(i['sources'])]
        for s in i['sources']:
            out += [s['license'], opt(s['source']), opt(s['notice'])]
        return out

    op = case['op']
    if op == 'R':
        fields = [text(case['name']), *vmap(case['values']), *vmap(case['light']), *vmap(case['dark']), len(case['bgs'])]
        for b in case['bgs']:
            fields += [b['area'], opt(b['image']), bits(b['opacity']), b['fit'], b['position'], bits(b['blur']), *rng_(b['range'])]
        fields.append(len(case['fonts']))
        for i, f in case['fonts']:
            fields += [text(i), *font(f)]
        fields += icons(case['icons'])
        fields.append(len(case['images']))
        for name, file, r in case['images']:
            fields += [text(name), text(file), *rng_(r)]
        fields.append(len(case['refs']))
        for file, i, f in case['refs']:
            fields += [text(file), text(i), *font(f)]
    elif op == 'I':
        s = case['source']
        fields = [s['license'], opt(s['source']), opt(s['notice']), len(case['notices'])]
        for name, file in case['notices']:
            fields += [text(name), text(file)]
    elif op == 'C':
        fields = [len(case['fonts'])]
        for i, f in case['fonts']:
            fields += [text(i), *font(f)]
        fields += icons(case['icons'])
    else:
        raise RuntimeError(op)
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data], env={**os.environ, 'TZ': 'UTC'})
    expected = result.stdout.split('\n')[:-1]
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}', flush=True)
    return cases, expected, [harness_line(case) for case in cases]


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, backend=None, root_path=None):
    dest = work / name
    dest.mkdir()
    root_path = root_path or HERE / 'root.pruv'
    extra = ['--cfg', 'lane_hand']
    solution = HERE / HAND
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra += llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
    return runner, None


def compare(exe, name, judged):
    cases, expected, wire = judged
    out = command([exe, 'cases'], input=''.join(wire)).stdout.split('\n')[:-1]
    if len(out) != len(cases):
        raise RuntimeError(f'{name}: {len(out)} output lines for {len(cases)} cases')
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, out)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:300]}: expected {repr(want)[:300]}, got {repr(got)[:300]}')
    by_op = {op: sum(1 for c in cases if c['op'] == op) for op in 'RIC'}
    print(f'{name}: {len(cases)} cases {by_op}, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('drop_key', 'if !keep {', 'if false {'),
    ('all_found_local', 'if e.kind == FontKind::File && !map_contains', 'if !map_contains'),
    ('first_place', 'let s: usize = vec_get::<usize>(slot, c);\n                    if s < len(refs) { let old: usize = replace(inout refs[s], r); }',
     'let old: usize = replace(inout slot[c], len(refs)); if len(refs) < 1099511627775 { refs = vec_push::<usize>(move refs, r); }'),
    ('last_value', 'if s < len(refs) { let old: usize = replace(inout refs[s], r); }', ''),
    ('canon_by_ref', 'let c: usize = vec_get::<usize>(canon, r);', 'let c: usize = r;'),
    ('rename_id', 'f.name = string_push_str(move f.name, vec_get::<FontRef>(fonts, r).id);',
     'f.name = string_push_str(move f.name, vec_get::<FontRef>(fonts, r).file);'),
    ('by_file_first', 'by_file = map_insert::<ref str, usize>(move by_file, vec_get::<FontRef>(fonts, i).file, i);',
     'if !map_contains::<ref str, usize>(by_file, vec_get::<FontRef>(fonts, i).file) { by_file = map_insert::<ref str, usize>(move by_file, vec_get::<FontRef>(fonts, i).file, i); }'),
    ('bg_order', 'let area: Area = bg_area(a);', 'let area: Area = bg_area(3 - a);'),
    ('bg_target', 'return Area::Panel;\n}', 'return Area::Target;\n}'),
    ('image_empty', 'if len(name) == 0 { return Hit::Plain; }', ''),
    ('image_missing_keep', 'Hit::Missing => {}', 'Hit::Missing => { backgrounds = vec_push::<AreaBg>(move backgrounds, move bg); }'),
    ('range_keep', 'None => {}\n                  }\n                  backgrounds', 'None => { bg.range = None; }\n                  }\n                  backgrounds'),
    ('image_last', 'by_name = map_insert::<ref str, usize>(move by_name, vec_get::<ImageRef>(images, k).name, k);',
     'if !map_contains::<ref str, usize>(by_name, vec_get::<ImageRef>(images, k).name) { by_name = map_insert::<ref str, usize>(move by_name, vec_get::<ImageRef>(images, k).name, k); }'),
    ('icon_empty_file', 'if len(f.file) > 0 { let t: String', 'if true { let t: String'),
    ('icon_empty_notice', 'if len(n) > 0 { hit = last_notice(notices, n); }', 'hit = last_notice(notices, n);'),
    ('notice_first', 'let mut i: usize = len(notices);\n  while i > 0\n    invariant i <= len(notices)\n    decreases i\n  {\n    i = i - 1;\n    if string_eq(vec_get::<NoticeRef>(notices, i).name, name) { return Some(i); }\n  }',
     'let mut i: usize = 0;\n  while i < len(notices)\n    invariant i <= len(notices)\n    decreases len(notices) - i\n  {\n    if string_eq(vec_get::<NoticeRef>(notices, i).name, name) { return Some(i); }\n    i = i + 1;\n  }'),
    ('lic_font_notice_id', 'if len(s) > 0 && len(d.id) <= 167772160 { notice = Some(notice_path(NoticeKind::Font, d.id)); }',
     'if len(s) > 0 && len(s) <= 167772160 { notice = Some(notice_path(NoticeKind::Font, s)); }'),
    ('scheme_order', 'rewrite_map(inout t.values, fonts, by_file, canon, inout seen, inout slot, inout refs);\n  rewrite_map(inout t.light,',
     'rewrite_map(inout t.light, fonts, by_file, canon, inout seen, inout slot, inout refs);\n  rewrite_map(inout t.values,'),
    ('lic_font_empty', 'Notice::Id(s) => { if len(s) > 0 && len(d.id)', 'Notice::Id(s) => { if len(s) >= 0 && len(d.id)'),
    ('lic_icon_empty', 'Some(t) => { if len(t) > 0 && len(t) <= 167772160', 'Some(t) => { if len(t) <= 167772160'),
    ('lic_count', 'count: Some(ic.count)', 'count: None'),
    ('lic_font_count', 'count: None,\n      license', 'count: Some(0),\n      license'),
    ('lic_table', 'return string_from("OFL-1.1");', 'return string_from("OFL-1.0");'),
    ('lic_order', 'if l == IconLicense::User { return string_from("user"); }', 'if l == IconLicense::User { return string_from("own"); }'),
]


def mutants(work, g2, judged, selected):
    failed = False
    original = (HERE / 'root.pruv').read_text(encoding='utf-8')
    for name, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {str(error)[:400]}', flush=True)
        else:
            killed = compare(exe, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            result = command([*clock, executables[lane], 'smoke', args.rounds])
            for line in result.stdout.splitlines():
                row = json.loads(line)
                rows[lane].setdefault(row['cell'], []).append(row)
            if clock:
                pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                match = re.search(pattern, result.stderr)
                if not match:
                    raise RuntimeError(f'{lane}: max RSS was unavailable')
                rss[lane].append(int(match[1]) * (1024 if linux else 1))

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if not rows['hand'] or any(set(cells) != set(rows['hand']) for cells in rows.values()):
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<18} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            ratio = ns / max(hand[0], 1)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ratio:.3f}x'
                           f' alloc {allocations / max(hand[1], 1):.3f}x heap {heap / max(hand[2], 1):.3f}x)'
                           + (' GAP' if ratio > 1.0 or allocations > hand[1] or heap > hand[2] else ''))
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
    with TemporaryDirectory(dir=HERE, prefix='.themerefs-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = build(work, 'hand', g2)[0]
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
                exe, error = build(work, backend, g2, backend)
                if error:
                    print(f'{lane}: compile/verify failed {error}', flush=True)
                    failed = True
                    continue
                executables[lane] = exe
                if run_cases or (run_mutants and backend == 'rust'):
                    failed |= compare(exe, lane, judged)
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
