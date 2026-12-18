"""LMAP-VC differential cases, mutation checks, and performance smoke (Lair src/backend/engine-install.ts)."""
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
COMMIT = 'eaaf5fab3'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/engine-install.ts'
RANGES = [
    (BACKEND, 18, 25, '77c9234ea4184970931594a5c9d0f0973cde7ffb089cb959a936f8230b7224b7'),
    (BACKEND, 28, 28, '614bafec4f909e47f33ae42391c281e449cf4f2f8317a1152cfb16d0f29dee7a'),
    (BACKEND, 32, 32, 'b4c415a534730c670b70afdcd3d5a882a2e22c6ee6e55d447f6380f362336023'),
    (BACKEND, 34, 34, '711ff7135fd5f0dcd3030b26d3ca2ec2b58b5ea4dd081c6c6fa62f1cec2c5f62'),
    (BACKEND, 48, 48, 'ff13d93330af7f64ab6413654883c964eb8614928f6203d99e961df0d2efb211'),
    (BACKEND, 189, 198, 'e6a9d6c1240556ac438bf68162cf83e46849d1bb9179ffa35710a249bf39fc9d'),
    (BACKEND, 327, 333, 'afa360bede03ee40a00d802ba355d778ce0db12fce7a6499c725451ff565cc83'),
    (BACKEND, 345, 350, 'cd4a3a4fe1fc1c121c1853425034e6dc2f0dc766794fe9986d63597f8570f802'),
    (BACKEND, 486, 494, '437435d7608fa04fdd88f81f15682f6d922a28878185cbff09702e56f7ffbbf7'),
    (BACKEND, 501, 548, 'acd2ea547142debc0f6bd7ab92077741512f78861a1296566994069752bdfcc2'),
    (BACKEND, 718, 720, '850bfe30eb95fe0337acfbbdfdfe22669d59da47956096412ca607fe2a9489d0'),
    (BACKEND, 889, 900, 'f03b84139607468cb8ef50b9bf0c42e239dbb66ed3f4a0191f87870f4963ad40'),
    (BACKEND, 997, 1001, '6543ba184598ab87029445913727ab25cee8eb42f0771075736c10be4b15cb81'),
    (BACKEND, 1085, 1087, '0acc9be57ae9b208c9b483951e80150bb6223470b24ce3454760aed367ba16d8'),
    (BACKEND, 1163, 1192, '3af6dfd10637fc0fffc482a2ac6dcc854b3f091ccbdb0b02180fcfaebd79bf05'),
    (BACKEND, 1195, 1204, '3fc466e92f17dabdc8a7c5d4c2fc8ebaf0de0065f9dd1bafd83542c345177aa8'),
    (BACKEND, 1295, 1303, 'eaef38083767fed6c123ef735088c93f82316a4fddf59fa879eb361b908bd34d'),
]
EXPORTS = ('export { buildSnap, policyCommand, execPolicyHit, detailOf, quoteWinArg, fileReplaced, phaseOfStage, '
           'mapWindows, planResult, mergePlanEnv };')
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/installfail.rs'),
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
    lines = source(copy, BACKEND).split('\n')

    def block(first, last, digest):
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{BACKEND}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [block(*r[1:]) for r in RANGES]
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


KINDS = ['ok', 'download', 'execute', 'timeout', 'cancel']
WHYS = ['ok', 'cancel', 'timeout', 'error']
SOURCED = ['claude', 'codex', 'grok', 'agy', 'kiro', 'cursor']
NPM = ['opencode', 'qwen', 'gemini', 'copilot']
LABELS = {'claude': 'Claude Code', 'codex': 'Codex', 'opencode': 'OpenCode', 'gemini': 'Gemini CLI', 'grok': 'Grok', 'kiro': 'Kiro'}
POLICY = ['executionpolicy', 'running scripts is disabled', 'PSSecurityException', 'AppLocker', 'application control', 'WDAC',
          '0x800704ec', 'blocked by your organization', 'schannel', 'SSL certificate problem', 'curl: (60)', 'curl: (35)',
          'proxy authentication', '407 Proxy', 'access is denied']
EXEC = ['executionpolicy', 'running scripts is disabled', 'PSSecurityException', 'cannot be loaded because running scripts',
        'UnauthorizedAccess']
UPDATE = ['EBUSY', 'being used by another process', 'sharing violation', 'EACCES', 'EPERM', 'permission denied']
NEAR = ['executionpolic', 'running scripts is', 'curl: (61)', 'curl: 60', '407Proxy', 'WDA', 'EBUS', 'EACCE', 'EPER',
        'permission  denied', 'accessisdenied', 'sharing-violation', 'ſchannel', 'wdac'.replace('a', 'á'), 'EBUſY', 'ebuſy',
        'Kelvin \u212a', 'eacceſ', 'ı', 'executıonpolicy']
LINE = list('abcxyz019 :.-') + ['\n', '\n', '\r', '\t', '한', '글', 'é', '😀', '\\', '"', '\u3000', '\xa0']
ARG = list('abc /-_.:=') + ['\\', '\\', '\\', '"', '"', ' ', '\t', '\n', '\x0b', '\xa0', '\u2028', '\u3000', '\ufeff', '\u200b',
                           '\u180e', '\x85', '한', '😀', "'"]
ENVKEYS = ['PATH', 'Path', 'path', 'HOME', 'Home', 'CODEX_HOME', 'codex_home', 'GROK_CHANNEL', 'a', 'A', 'b', 'x_y', 'X_Y',
           'ß', 'SS', 'ss', 'ı', 'I', 'i', 'é', 'É', 'Ǆ', 'ǅ', 'ǆ']


def flip(text, rng):
    return ''.join(ch.upper() if rng.random() < 0.5 else ch.lower() for ch in text)


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n, alphabet=LINE):
        return ''.join(rng.choice(alphabet) for _ in range(n))

    def add(op, **fields):
        cases.append({'op': op, **fields})

    def tail():
        r = rng.random()
        if r < 0.1:
            return ''
        if r < 0.2:
            return pick(['\n', '\n\n', 'one', 'one\n', 'a\nb\nc\nd\n\n', '\n\na', 'x\r\ny', '😀\n'])
        text = rtext(rng.randrange(0, 40))
        if rng.random() < 0.3:
            text += pick(POLICY + EXEC + UPDATE + NEAR)
        return text

    def raw():
        r = rng.random()
        text = rtext(rng.randrange(0, 30))
        if r < 0.35:
            at = rng.randrange(len(text) + 1)
            text = text[:at] + flip(pick(POLICY + EXEC), rng) + text[at:]
        elif r < 0.5:
            at = rng.randrange(len(text) + 1)
            text = text[:at] + pick(NEAR) + text[at:]
        return text

    def long_tail(units):
        text = ''
        while len(text.encode('utf-16-le')) // 2 < units:
            text += pick(['a', 'b\n', '한', '😀', 'é', '\n'])
        return text

    # manualInstallCommand
    for engine in SOURCED + NPM + ['zzz', 'aider']:
        for windows in (False, True):
            add('K', engine=engine, windows=windows, unix=f'curl {engine} | sh', win=f'irm {engine} | iex')
    # buildSnap omission
    for units in [0, 1, 7987, 7988, 7989, 7990, 7999, 8000, 8001, 9000, 20000]:
        for omission in (False, True):
            for fill in ('a', '😀', 'a😀', '한', '😀a'):
                text = ''
                while len(text.encode('utf-16-le')) // 2 < units:
                    text += fill
                add('S', tail=text, omission=omission)
    for _ in range(40):
        add('S', tail=long_tail(rng.randrange(7980, 8030)), omission=rng.random() < 0.8)
    # detailOf
    fixed_tails = ['', '\n', 'one line', 'a\nb', 'a\nb\nc\nd', 'a\nb\nc\nd\n\n\n', '\n\n\nx', 'x\r\ny\r\n', '😀\n한글', 'last\n']
    fixed_raws = [[], [''], ['nothing here'], ['Running scripts is disabled on this system'], ['ok', 'curl: (35) schannel'],
                  ['a', 'b', 'ACCESS IS DENIED'], ['407proxy'], ['UnauthorizedAccess only']]
    for kind in KINDS:
        for t in fixed_tails:
            for raws in fixed_raws:
                for fallback in (None, '', 'curl이 파일을 받지 못했어.'):
                    add('D', kind=kind, tail=t, raws=raws, fallback=fallback, engine=pick(SOURCED + NPM), windows=rng.random() < 0.5,
                        unix='npm i -g x', win='powershell -c "irm x | iex"')
    # policy / exec policy
    for needle in POLICY + EXEC + NEAR:
        for variant in (needle, needle.upper(), needle.lower(), flip(needle, rng), 'x' + needle + 'y', needle[:-1]):
            add('P', raws=[variant])
    add('P', raws=[])
    add('P', raws=['', '', ''])
    # quoteWinArg
    for arg in ['', 'a', 'a b', 'a"b', 'a\\b', 'a\\"b', 'a\\\\"b', 'a\\', 'a b\\', 'a b\\\\', '"', '\\', '\\"', '"\\', ' ', '\t',
                '\xa0', '\u3000', '\ufeff', '\u200b', '\u180e', '\x85', '\u2028', 'C:\\Program Files\\x\\', 'x=1', '한 글', '😀"',
                'a\\\\\\"b c']:
        add('Q', arg=arg)
    # fileReplaced
    for size in (0, 5, 10):
        for pos in (0, 5, 10):
            for dev, tdev in ((1, 1), (1, 2)):
                for ino, tino in ((7, 7), (7, 8)):
                    add('F', size=size, pos=pos, dev=dev, ino=ino, tdev=tdev, tino=tino)
    add('F', size=2**53, pos=2**53 - 1, dev=2**40, ino=2**50, tdev=2**40, tino=2**50)
    # phaseOfStage
    for stage in ['', 'execute', 'download', 'Execute', 'execute ', 'exec', 'executes']:
        add('H', stage=stage)
    # mapWindows
    for why in WHYS:
        for code in (None, 0, 1, 99, -1):
            for stage in ('', 'download', 'execute', 'Download', 'other'):
                add('W', why=why, code=code, stage=stage)
    # planResult
    for why in WHYS:
        for code in (None, 0, 1):
            for t in fixed_tails:
                add('R', why=why, code=code, tail=t)
    # classifyUpdateFailure
    for ok, kind in [(True, 'ok'), (False, 'download'), (False, 'execute'), (False, 'timeout'), (False, 'cancel')]:
        for raw_text in (None, '', 'EBUSY: x', 'EPERM y', 'nothing'):
            for t in ('', 'being used by another process', 'Permission Denied', 'ebusy and eacces'):
                for d in ('', 'sharing violation', 'eacces'):
                    add('C', ok=ok, kind=kind, raw=raw_text, tail=t, detail=d)
    # mergePlanEnv
    env_fixed = [
        ([['PATH', '1'], ['HOME', 'h']], [['Path', '2']]),
        ([['Path', '1'], ['PATH', 'x'], ['HOME', 'h']], [['path', '2']]),
        ([['PATH', '1']], [['PATH', '2']]),
        ([['PATH', '1'], ['HOME', 'h']], [['PATH', '2'], ['Path', '3']]),
        ([['PATH', '1'], ['HOME', 'h']], [['Path', '3'], ['PATH', '2']]),
        ([], [['a', '1'], ['A', '2'], ['b', '3']]),
        ([['a', '0']], [['A', '1'], ['a', '2']]),
        ([['ß', '1']], [['SS', '2']]),
        ([['ı', '1']], [['I', '2']]),
        ([['é', '1']], [['É', '2']]),
        ([['ǅ', '1']], [['Ǆ', '2']]),
    ]
    for base, extra in env_fixed:
        for windows in (False, True):
            add('E', base=base, extra=extra, windows=windows, kd=windows and any(not k.isascii() for k, _ in base + extra))
    # notFound
    for engine in LABELS:
        for t in fixed_tails:
            add('N', engine=engine, tail=t)
    fixed = len(cases)
    for _ in range(count):
        op = pick('KSDDDPPQQFHWRCCEEN')
        if op == 'K':
            engine = pick(SOURCED + NPM + ['zzz'])
            add('K', engine=engine, windows=rng.random() < 0.5, unix=rtext(rng.randrange(0, 10)), win=rtext(rng.randrange(0, 10)))
        elif op == 'S':
            add('S', tail=tail() if rng.random() < 0.7 else long_tail(rng.randrange(7900, 8100)), omission=rng.random() < 0.6)
        elif op == 'D':
            add('D', kind=pick(KINDS), tail=tail(), raws=[raw() for _ in range(rng.randrange(0, 4))],
                fallback=pick([None, '', rtext(rng.randrange(0, 6)), 'curl이 파일을 받지 못했어.']), engine=pick(SOURCED + NPM),
                windows=rng.random() < 0.5, unix=rtext(rng.randrange(0, 8)), win=rtext(rng.randrange(0, 8)))
        elif op == 'P':
            add('P', raws=[raw() for _ in range(rng.randrange(0, 4))])
        elif op == 'Q':
            add('Q', arg=rtext(rng.randrange(0, 12), ARG))
        elif op == 'F':
            vals = [rng.choice([0, 1, 2, 3, 2**32, 2**53 - 1]) for _ in range(6)]
            add('F', size=vals[0], pos=vals[1], dev=vals[2], ino=vals[3], tdev=pick([vals[2], vals[4]]), tino=pick([vals[3], vals[5]]))
        elif op == 'H':
            add('H', stage=pick(['', 'execute', 'download', rtext(rng.randrange(0, 8))]))
        elif op == 'W':
            add('W', why=pick(WHYS), code=pick([None, 0, 1, -1, 99, 2**31]), stage=pick(['', 'download', 'execute', rtext(3)]))
        elif op == 'R':
            add('R', why=pick(WHYS), code=pick([None, 0, 1, 2]), tail=tail())
        elif op == 'C':
            ok = rng.random() < 0.1
            add('C', ok=ok, kind='ok' if ok else pick(KINDS[1:]), raw=pick([None, '', tail()]), tail=tail(), detail=tail())
        elif op == 'E':
            windows = rng.random() < 0.6
            base = list({k: rtext(rng.randrange(0, 4)) for k in rng.sample(ENVKEYS, rng.randrange(0, 8))}.items())
            extra = list({k: rtext(rng.randrange(0, 4)) for k in rng.sample(ENVKEYS, rng.randrange(0, 6))}.items())
            add('E', base=[list(p) for p in base], extra=[list(p) for p in extra], windows=windows,
                kd=windows and any(not k.isascii() for k, _ in base + extra))
        else:
            add('N', engine=pick(list(LABELS)), tail=tail())
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    op = case['op']
    if op == 'K':
        fields = [int(case['engine'] in NPM), int(case['engine'] in SOURCED), int(case['windows']), text(case['unix']), text(case['win'])]
    elif op == 'S':
        fields = [text(case['tail']), int(case['omission'])]
    elif op == 'D':
        manual = case['win'] if case['windows'] else case['unix']
        fields = [KINDS.index(case['kind']), text(case['tail']), len(case['raws']), *[text(r) for r in case['raws']],
                  opt(case['fallback']), text(manual)]
    elif op == 'P':
        fields = [len(case['raws']), *[text(r) for r in case['raws']]]
    elif op == 'Q':
        fields = [text(case['arg'])]
    elif op == 'F':
        fields = [case['size'], case['pos'], case['dev'], case['ino'], case['tdev'], case['tino']]
    elif op == 'H':
        fields = [text(case['stage'])]
    elif op == 'W':
        fields = [WHYS.index(case['why']), '~' if case['code'] is None else case['code'], text(case['stage'])]
    elif op == 'R':
        fields = [WHYS.index(case['why']), '~' if case['code'] is None else case['code'], text(case['tail'])]
    elif op == 'C':
        fields = [int(case['ok']), KINDS.index(case['kind']), opt(case['raw']), text(case['tail']), text(case['detail'])]
    elif op == 'E':
        fields = [int(case['windows']), len(case['base']), *[text(x) for p in case['base'] for x in p],
                  len(case['extra']), *[text(x) for p in case['extra'] for x in p]]
    elif op == 'N':
        fields = [text(case['tail']), text(LABELS[case['engine']])]
    else:
        raise RuntimeError(op)
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'])
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    differ = re.search(r'kd-differ \d+', result.stderr)[0]
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {differ} '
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
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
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
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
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
        at = next((k for k, (x, y) in enumerate(zip(want, got)) if x != y), min(len(want), len(got)))
        print(f'{name} case {i} {repr(case)[:400]}: from {at}: expected ...{want[max(0, at - 20):at + 120]!r}, '
              f'got ...{got[max(0, at - 20):at + 120]!r}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)



MUTANTS = [
    ('manual_npm', 'root', 'if !npm && !sourced { return Manual::UseNpm; }', 'if !sourced { return Manual::UseNpm; }'),
    ('manual_windows', 'root', 'if windows { return Manual::Windows; }', 'if !windows { return Manual::Windows; }'),
    ('snap_bound', 'root', 'if utf16_units(merged) <= display_utf16_max() { return move merged; }',
     'if utf16_units(merged) <= display_utf16_max() + 1 { return move merged; }'),
    ('snap_note', 'root', '"\\n…(일부 출력 생략)"', '"…(일부 출력 생략)"'),
    ('snap_omission', 'root', 'if !omission { return string_from(tail); }', 'if omission { return string_from(tail); }'),
    ('fold_range', 'root', 'if c >= 65 && c <= 90 { return c + 32; }', 'if c >= 65 && c < 90 { return c + 32; }'),
    ('policy_needle', 'root', 'has_ci(t, "407 proxy")', 'has_ci(t, "407proxy")'),
    ('policy_wdac', 'root', '|| has_ci(t, "wdac") ', ''),
    ('exec_needle', 'root', '|| has_ci(t, "unauthorizedaccess")', ''),
    ('has_ci_end', 'root', 'while i + m <= n\n', 'while i + m < n\n'),
    ('policy_first', 'root', 'if policy_text(vec_get::<String>(raw_tails, i)) { return true; }',
     'if policy_text(vec_get::<String>(raw_tails, i)) { return true; }\n    return false;'),
    ('execute_count', 'root', 'let extra: String = last_lines(tail, 3);\n    if len(extra) > 0 { lines = joined(10, extra); }',
     'let extra: String = last_lines(tail, 2);\n    if len(extra) > 0 { lines = joined(10, extra); }'),
    ('fallback_curl', 'root', 'curl = kind == Kind::Download;', 'curl = true;'),
    ('fallback_empty', 'root', 'if len(f) > 0 && len(f) <= 100000000 {', 'if len(f) <= 100000000 {'),
    ('download_or_timeout', 'root', 'if kind == Kind::Download || kind == Kind::Timeout {', 'if kind == Kind::Download {'),
    ('command_fine', 'root', 'if kind != Kind::Fine && len(manual) > 0 {', 'if len(manual) > 0 {'),
    ('command_empty', 'root', 'key: key_of(kind, hit && len(manual) > 0, curl)', 'key: key_of(kind, hit, curl)'),
    ('curl_lines', 'root', 'if curl { lines = string_new(); }', ''),
    ('suffix_text', 'root', '" 회사 컴퓨터면 관리자가 허용한 설치 방법을 써 줘. 직접 설치: "', '" 회사 컴퓨터면 관리자가 허용한 설치 방법을 써 줘. 직접 설치:"'),
    ('key_cancel', 'root', 'Kind::Cancel => { if hit { return Key::CancelPolicy; } return Key::Cancel; },',
     'Kind::Cancel => { return Key::Cancel; },'),
    ('key_curl', 'root', 'if curl { if hit { return Key::DownloadCurlPolicy; } return Key::DownloadCurl; }',
     'if curl { if hit { return Key::DownloadPolicy; } return Key::DownloadCurl; }'),
    ('quote_empty', 'root', 'if len(arg) > 0 && !needs_quote(arg) { return string_from(arg); }',
     'if !needs_quote(arg) { return string_from(arg); }'),
    ('quote_slashes', 'root', 'out = push_slashes(move out, slashes + 1);', 'out = push_slashes(move out, slashes);'),
    ('quote_end', 'root', 'out = push_slashes(move out, slashes);\n  out = string_push_char(move out, 34);',
     'out = string_push_char(move out, 34);'),
    ('quote_reset', 'root', 'if c == 92 { slashes = slashes + 1; } else { slashes = 0; }', 'if c == 92 { slashes = slashes + 1; }'),
    ('quote_space', 'root', 'if space_width(arg, i) > 0 { return true; }', 'if c == 32 { return true; }'),
    ('replaced_size', 'root', 'if size < pos { return true; }', 'if size <= pos { return true; }'),
    ('replaced_ino', 'root', 'if dev != track_dev || ino != track_ino { return true; }', 'if dev != track_dev { return true; }'),
    ('phase_stage', 'root', 'if string_eq(stage, "execute") { return Phase::Installing; }', 'if len(stage) > 0 { return Phase::Installing; }'),
    ('windows_empty', 'root', 'if string_eq(stage, "download") || len(stage) == 0 { return Kind::Download; }',
     'if string_eq(stage, "download") { return Kind::Download; }'),
    ('windows_ok', 'root', 'match code { Some(c) => { if c == 0 { return Kind::Fine; } }, None => {} }',
     'match code { Some(c) => { if c == 0 { return Kind::Fine; } }, None => { return Kind::Fine; } }'),
    ('plan_raw', 'root', 'lines: move lines, raw: true };', 'lines: move lines, raw: false };'),
    ('plan_error_ok', 'root', '  if ended.why == End::Fine {\n    match ended.code {', '  if ended.why != End::Cancel {\n    match ended.code {'),
    ('classify_timeout', 'root', 'if ok || kind == Kind::Cancel || kind == Kind::Timeout { return Why::Same; }',
     'if ok || kind == Kind::Cancel { return Why::Same; }'),
    ('classify_order', 'root', 'if busy || busy_text(tail) || busy_text(detail) { return Why::Busy; }',
     'if busy || busy_text(tail) { return Why::Busy; }'),
    ('classify_raw', 'root', 'Some(r) => { busy = busy_text(r); permission = permission_text(r); },', 'Some(r) => { busy = busy_text(r); },'),
    ('merge_shadow_from', 'root', 'if !(windows && shadowed(extra, key, j + 1)) {', 'if !(windows && shadowed(extra, key, 0)) {'),
    ('merge_base_value', 'root', 'Some(j) => { out = vec_push::<Pair>(move out, pair_of(key, vec_get::<Pair>(extra, j).value)); },',
     'Some(j) => { out = vec_push::<Pair>(move out, pair_of(key, vec_get::<Pair>(base, i).value)); },'),
    ('merge_placed', 'root', 'Some(_) => { placed = !(windows && shadowed(extra, key, 0)); },', 'Some(_) => { placed = true; },'),
    ('merge_exact', 'root', 'if !string_eq(other, key) && ci_eq(other, key) { return true; }', 'if ci_eq(other, key) { return true; }'),
    ('not_found_line', 'root', 'if len(one) > 0 { line = joined(32, one); }', 'line = joined(32, one);'),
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
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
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
    with TemporaryDirectory(dir=HERE, prefix='.installfail-') as directory:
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
