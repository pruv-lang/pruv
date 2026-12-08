"""Compare PlanBits on hand Rust and both Pruv backends against pinned Lair TypeScript."""
import argparse
import hashlib
import importlib.util
from itertools import product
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
COMMIT = '6e0d8b40'
STATUSES = ('pending', 'running', 'done', 'failed', 'skipped', 'not-run')
CELLS = {'C': 'plan_counts', 'T': 'plan_target', 'L': 'action_label',
         'F': 'form_ready', 'S': 'status_parts', 'D': 'draft_dirty'}
RANGES = {
    'app-action-approval.ts': [
        (36, 36, '504cb12939749de113d0491d17f760980909d10e055f369acb708cd3b37ef9c0'),
        (62, 66, 'acc3dd4fce75333c2e9420a3f797ebc03accdbf12b077dd5f7cc56326d9d1507'),
        (278, 287, 'b5cb458c42648f47357ab4c78190a975ec3f0be5315a687630c126d1fda5fb43'),
        (290, 303, '34e961529ff1ef62c7c905fa0ff6d0888e3c068297bb5d02dbeeeeeaf363a2a1'),
    ],
    'sync-settings.ts': [
        (15, 15, '594406a350dce700355acc76f76923d1cdfe3cf11a46d0515cecf5b213b8daf5'),
        (285, 289, '0b0b30e13cfde972c898963f2fd6346f0289739dbede3275c7d4326b1fdf3ea1'),
        (367, 373, 'fa8c6818a5b11fb70fb25dc1197188b9313fd9056c83bcbc5a48e53cebcbd493'),
        (491, 500, '14244323c18d787f500abf705c75cf3ca9198a9064e61a434756564ee7873e54'),
    ],
}

ORACLE_HOST = """

let app = { snapshot: null };
let local;
let savedName;
let translatedName;
const sync = () => savedName === null ? null : { deviceName: savedName };
const appActionName = (_action) => translatedName;
const when = (_iso) => 'host-time';
const t = (key, args) => {
    const tag = key.split('.').at(-1);
    if (tag === 'progress') return 'progress ' + args.done + ' ' + args.total;
    if (tag === 'counts') return 'counts ' + args.done + ' ' + args.failed + ' ' + args.left;
    return args?.n === undefined ? tag : tag + ' ' + args.n;
};
const hex = (text) => Buffer.from(text).toString('hex') || '-';

export function evaluate([op, ...args]) {
    switch (op) {
    case 'C': {
        const [running, steps] = args;
        return planCountsText({ state: running ? 'running' : 'finished', steps });
    }
    case 'T': {
        const [steps, sessions] = args;
        app.snapshot = sessions === null ? null : { sessions };
        const id = planTargetSession({ steps });
        return id ? 'some ' + hex(id) : 'none';
    }
    case 'L': {
        const [appAction, label] = args;
        translatedName = label;
        return hex(actionLabel({ appAction }));
    }
    case 'F':
        return String(formReady(args[0]));
    case 'S':
        return statusLine(args[0]).split(' · ').join('|');
    case 'D':
        [local, savedName] = args;
        return String(draftDirty());
    default:
        throw new Error('Unknown operation ' + op);
    }
}
"""

def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=180, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout}{result.stderr}')
    return result



def oracle(work, copy):
    blocks = []
    for file, ranges in RANGES.items():
        lines = (copy / 'src/renderer' / file).read_text(encoding='utf-8').splitlines()
        for first, last, digest in ranges:
            block = '\n'.join(lines[first - 1:last])
            if hashlib.sha256(block.encode()).hexdigest() != digest:
                raise RuntimeError(f'{file}:{first}-{last} differs from Lair {COMMIT}')
            blocks.append(block)
    path = work / 'oracle.ts'
    path.write_text('\n\n'.join(blocks) + ORACLE_HOST, encoding='utf-8')
    return path


def step(status='pending', action='send', target='A'):
    return dict(status=status, action=action, target=target)


def session(title, id_):
    return dict(title=title, id=id_)


def form(mode='create', phrase='', again='', device='', ack=False, flags=(True, True, True)):
    return dict(mode=mode, passphrase=phrase, again=again, deviceName=device, ack=ack,
                items=dict(zip(('records', 'attachments', 'settings'), flags)))


def draft(form_=None, path=None, password=None, name=None, unlock='', rejoin=''):
    return dict(form=form_, pathInput=None if path is None else {'value': path},
                passwordForm=password, nameDraft=name, unlock=unlock, rejoin=rejoin)


def generate(seed, random_count):
    cases = []

    def add(op, *args):
        cases.append({'input': [op, *args]})

    for running in (False, True):
        for n in range(4):
            for statuses in product(STATUSES, repeat=n):
                add('C', running, [step(status) for status in statuses])
        add('C', running, [step(STATUSES[i % 6]) for i in range(64)])

    a, b, alias, empty = (session('A', 'id'), session('B', 'other'),
                          session('alias', 'id'), session('empty', ''))
    for steps, sessions in [
        ([], [a]), ([step()], None), ([step()], []), ([step()], [a, a]),
        ([step(), step(target='B')], [a, b]), ([step(), step(target='alias')], [a, alias]),
        ([step(target='empty'), step()], [a, empty]), ([step(target='empty')], [empty]),
        ([step(), step(target='empty')], [a, empty]), ([step()] * 3 + [step(target='missing')], [a]),
        ([step()] * 2 + [step(target='missing'), step()], [a]),
        ([step(action='other', target='B')] * 61 + [step()] * 3, [a, b]),
        ([step()], [session(str(i), str(i)) for i in range(63)] + [a]),
        ([step()] * 3 + [step(target='B')], [a, b, b]),
    ]:
        add('T', steps, sessions)
    for action, target in product(
        ('', 'send', 'chat', 'session', 'mail.resendNow', '한😀chatter', 'SESSION', 'SEND', 'ses sion'),
        (None, '', 'A', 'a', ' A ', '한😀'),
    ):
        add('T', [step(action=action, target=target)], [a, session('한😀', '대화😀'), session('', 'blank')])

    for action, title, label in product((None, '', 'send', '😀'), (None, '', '제목'), (None, '', 'Label')):
        add('L', dict(action=action, title=title), label)
    add('L', None, 'Unused')

    whitespace = ['\t', '\n', '\v', '\f', '\r', ' ', '\xa0', '\u1680', '\u2028', '\u2029',
                  '\u202f', '\u205f', '\u3000', '\ufeff', *(chr(c) for c in range(0x2000, 0x200b))]
    for mode, phrase, name, ack, repeat in product(
        ('create', 'join'), ('', 'a'*7, 'a'*8, 'a'*14, 'a'*15, '😀'*3, '😀'*4, '😀'*3+'한a'),
        ('', ' \ufeff\u3000', '\x85', '\u200b', '기기'), (False, True), (False, True),
    ):
        add('F', form(mode, phrase, phrase if repeat else 'different', name, ack))
    for name in whitespace:
        add('F', form('join', 'a'*8, device=name))
    counts = (0, 1, -1, 2**53-1)
    for pending, missing, running in product(counts, counts, (False, True)):
        add('S', dict(pending=pending, missingBlobs=missing, running=running))

    add('D', draft(), None)
    add('D', draft(form()), '')
    for flags in product((False, True), repeat=3):
        add('D', draft(form(flags=flags)), '')
    for touched in (form(phrase=' '), form(again=' '), form(device='x'), form(ack=True)):
        add('D', draft(touched), '')
    for name in ['', ' ', '\x85', '\u180e', '\u200b', '\u2000안😀\u3000', 'a b', *whitespace]:
        add('D', draft(path=name), '')
        add('D', draft(name=name), '')
        add('D', draft(name=name), '안😀')
    for current, next_, again in product(('', ' '), repeat=3):
        add('D', draft(password=dict(current=current, next=next_, again=again)), None)
    add('D', draft(name=''), ' ')
    add('D', draft(name=' \ufeff '), None)
    add('D', draft(unlock=' '), None)
    add('D', draft(rejoin=' '), None)

    rng = random.Random(seed)
    alphabet = ['a', '한', '😀', '\x00', '\x85', '\u200b', *whitespace]

    def text():
        return ''.join(rng.choices(alphabet, k=rng.randrange(20)))

    def flag():
        return bool(rng.getrandbits(1))

    for _ in range(random_count):
        op = rng.choice(tuple(CELLS))
        if op == 'C':
            add(op, flag(), [step(rng.choice(STATUSES)) for _ in range(rng.randrange(65))])
        elif op == 'T':
            titles = [text() for _ in range(5)] + ['A']
            rows = [session(title, rng.choice(['', 'id', text()])) for title in titles]
            steps = [step(action=rng.choice(['SESSION', 'resend', 'xchat', 'session.z', text()]),
                          target=rng.choice([None, *titles])) for _ in range(rng.randrange(12))]
            add(op, steps, rng.choices(rows, k=rng.randrange(12)) if flag() else rows)
        elif op == 'L':
            add(op, dict(action=text(), title=text()), text() if flag() else None)
        elif op == 'F':
            phrase = text()
            add(op, form(rng.choice(('create', 'join')), phrase, phrase if flag() else text(),
                         text(), flag()))
        elif op == 'S':
            add(op, dict(pending=rng.randint(-3, 3), missingBlobs=rng.randint(-3, 3),
                         running=flag()))
        else:
            add(op, draft(form(device=text()) if flag() else None, path='' if flag() else text(),
                          name=text() if flag() else None, unlock=text() if flag() else ''),
                rng.choice([None, '', text()]))

    return cases


def hex_text(text):
    return text.encode().hex() or '-'


def optional(value, encode):
    return [0] if value is None else [1, *encode(value)]


def text_tokens(text):
    return [hex_text(text)]


def form_tokens(value):
    return [int(value['mode'] == 'create'), *map(hex_text, (value['passphrase'], value['again'],
            value['deviceName'])), int(value['ack']), *map(int, value['items'].values())]


def step_tokens(steps):
    return [len(steps), *(token for row in steps for token in [
        row['status'], hex_text(row['action']), *optional(row['target'], text_tokens)])]


def harness_line(case):
    op, *args = case['input']
    if op == 'C':
        tokens = [int(args[0]), *step_tokens(args[1])]
    elif op == 'T':
        steps, sessions = args
        sessions = sessions or []
        tokens = [*step_tokens(steps), len(sessions), *(hex_text(row[key])
                  for row in sessions for key in ('id', 'title'))]
    elif op == 'L':
        action, label = args
        action = action or {}
        tokens = [hex_text(action.get('action') or ''), hex_text(action.get('title') or ''),
                  *optional(label, text_tokens)]
    elif op == 'F':
        tokens = form_tokens(args[0])
    elif op == 'S':
        view = args[0]
        tokens = [view['pending'], view['missingBlobs'], int(view['running'])]
    else:
        local, saved = args
        tokens = [*optional(local['form'], form_tokens),
                  *optional(local['pathInput'], lambda path: text_tokens(path['value'])),
                  *optional(local['passwordForm'], lambda pwd: list(map(hex_text, (
                      pwd['current'], pwd['next'], pwd['again'])))),
                  *optional(local['nameDraft'], text_tokens),
                  hex_text(saved or ''), hex_text(local['unlock']), hex_text(local['rejoin'])]
    return ' '.join(map(str, [op, *tokens])) + '\n'


def judge(work, args):
    path = work / 'cases.json'
    cases = generate(args.seed, args.random)
    path.write_text(json.dumps([case['input'] for case in cases]), encoding='utf-8')
    answers = command(['node', '--no-warnings', HERE / 'judge.mjs',
                       oracle(work, args.lair_copy), path]).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'Node returned {len(answers)} rows for {len(cases)} cases')
    print(f'Lair {COMMIT}: {len(cases)} cases ({len(cases) - args.random} enumerated, '
          f'{args.random} random); KD-1 through KD-3 normalized at the boundary', flush=True)
    return cases, answers, ''.join(map(harness_line, cases))

def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, backend=None, source_path=HERE / 'root.pruv'):
    dest = work / name
    dest.mkdir()
    extra = []
    solution = HERE / 'hand/planbits.rs'
    if backend:
        result = g2.compile_pruv('rs', str(source_path), str(dest), backend, [
            '--manifest', str(source_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen',
                                            rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exe, name, judged):
    cases, expected, wire = judged
    answers = command([exe, 'cases'], input=wire).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'{name}: {len(answers)} output lines for {len(cases)} cases')
    errors = [(i, case['input'], want, got)
              for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)



MUTANTS = [
    ('ignore_not_run', 'StepStatus::NotRun => { left = left + 1; }',
     'StepStatus::NotRun => {}'),
    ('check_two', 'if checked == 3 { break; }', 'if checked >= 2 { break; }'),
    ('progress_total_done', 'PlanCounts::Progress(done, len(steps))', 'PlanCounts::Progress(done, done)'),
    ('no_send', ' || contains(action, "send")', ''),
    ('skip_agreement', '!string_eq(vec_get::<SessionRow>(sessions, previous).id, '
     'vec_get::<SessionRow>(sessions, j).id)', 'false'),
    ('empty_label_falls_back', 'Some(name) => { return own(name); }',
     'Some(name) => { if len(name) == 0 { return string_from(action); } return own(name); }'),
    ('bytes_for_units', 'for u in s.encode_utf16()', 'for u in 0..len(s)'),
    ('ignore_ack', 'string_eq(form.passphrase, form.again) && form.ack',
     'string_eq(form.passphrase, form.again)'),
    ('positive_pending', 'if pending != 0', 'if pending > 0'),
    ('ignore_record_toggle', ' || !form.records', ''),
    ('ignore_rejoin', ' || len(d.rejoin) != 0', ''),
]


def mutants(work, g2, judged, selected):
    original = (HERE / 'root.pruv').read_text(encoding='utf-8')
    killed_count = 0
    total = 0
    for name, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        total += 1
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', dest / 'pruv.json')
        try:
            exe, error = build(work, 'mutant_' + name, g2, 'rust', root)
            if error:
                raise RuntimeError(str(error))
            killed = compare(exe, name, judged)
            killed_count += killed
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
            print(f'{name}: build/run failed, excluded from kill count: {error}', flush=True)
    print(f'Mutants killed by cases: {killed_count}/{total}', flush=True)
    return killed_count != total


def smoke(executables, args):
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # Each lane and cell runs in a fresh process. Darwin reports ru_maxrss in bytes.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    fixtures = generate(args.seed, 0)
    failed = False
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. '
          'Cell values are ns / allocs / peak live heap B / max RSS B.')
    print('| Cell | Inputs x 128 | hand | rs/rust | rs/llvm |')
    print('| --- | ---: | --- | --- | --- |')
    for op, cell in CELLS.items():
        inputs = [case for case in fixtures if case['input'][0] == op]
        sample = inputs[::max(1, len(inputs)//24)]
        if op == 'T':
            sample = inputs
        if op == 'C':
            sample += [case for case in inputs if len(case['input'][2]) == 64 and case not in sample]
        wire = ''.join(map(harness_line, sample))
        results = {lane: [] for lane in lanes}
        peak_rss = {lane: [] for lane in lanes}
        for rep in range(args.k):
            for lane in (lanes if rep % 2 == 0 else lanes[::-1]):
                result = command([*clock, executables[lane], 'smoke', args.rounds], input=wire)
                results[lane].append(json.loads(result.stdout))
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak_rss[lane].append(int(match[1]) * (1024 if linux else 1))
        failed |= len({row['check'] for rows in results.values() for row in rows}) != 1
        times = {lane: statistics.median(row['ns'] for row in results[lane]) for lane in lanes}
        columns = []
        for lane in ('hand', 'rs/rust', 'rs/llvm'):
            if lane not in results:
                columns.append('unavailable')
                continue
            ns = times[lane]
            allocs = statistics.median(row['allocs'] for row in results[lane])
            heap = statistics.median(row['heap'] for row in results[lane])
            rss = str(max(peak_rss[lane])) if peak_rss[lane] else 'n/a'
            ratio = f' ({ns / max(1, times["hand"]):.2f}x)' if lane != 'hand' and 'hand' in times else ''
            off_gate = ' off-gate GAPFIX-5c' if lane == 'rs/llvm' and op == 'T' else ''
            columns.append(f'{ns:.0f} / {allocs:.0f} / {heap:.0f} / {rss}{ratio}{off_gate}')
        print('| ' + ' | '.join([cell, str(len(sample)), *columns]) + ' |', flush=True)
    if failed:
        print('Smoke checksum mismatch', file=sys.stderr)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, default=HERE / '.lair',
                        help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_perf = args.smoke or args.only == 'perf'
    run_cases = not run_perf and args.only != 'mutants'
    run_mutants = not run_perf and args.only != 'cases'
    with TemporaryDirectory(dir=HERE, prefix='.planbits-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if not run_perf else None
        g2 = load_module('g2', REPO / 'bench/g2/run.py')
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        g2.COMPILERS['rs'] = [os.environ.get('PRUVC_RS') or shutil.which('pruvc') or g2.PRUVC_RS]
        executables = {}
        failed = False
        differences = {}
        for lane, backend in [('hand', None), ('rs/rust', 'rust'), ('rs/llvm', 'llvm')]:
            if not (run_perf or run_cases) and lane != 'rs/rust':
                continue
            try:
                exe, error = build(work, lane.replace('/', '_'), g2, backend)
                if error:
                    raise RuntimeError(str(error))
                executables[lane] = exe
                if not run_perf:
                    differences[lane] = compare(exe, lane, judged)
                    failed |= differences[lane]
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: unavailable: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants:
            if differences.get('rs/rust') is False:
                failed |= mutants(work, g2, judged, args.mutant)
            else:
                print('Mutants unrun: rs/rust baseline did not pass', flush=True)
                failed = True
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
