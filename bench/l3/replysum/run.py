#!/usr/bin/env python3
"""Compare the reply summary ports with Lair at LAIR_COMMIT."""
import argparse
from collections import Counter, defaultdict
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SHARED = 'src/shared/requests/reply-summary.ts'
BACKEND = 'src/backend/requests/reply-summary.ts'
BACKENDS = ('rust', 'llvm')

# The judged Lair lines: (file, first line, last line, sha256 of those lines joined by '\n'). judge.mjs evaluates
# them in this order.
RANGES = [
    (SHARED, 4, 4, 'a9e0d7d943cd44cfc2422afb4e21e04924267092ca98e0d02a1f7cc27034c8c2'),  # REPLY_SUMMARY_LIMITS
    (BACKEND, 18, 19, 'e88013e053abfec5ea3d099791c482654c75a6eaf7ff8a5e35d020a4970fb02d'),  # limits, QUOTE_CHARS
    (BACKEND, 23, 23, '80243defc02d591d9933875109fda3920e2a61b4080305257af84f0cf3daac09'),  # GROWING
    (BACKEND, 25, 25, '213ab662aa6cd93fdf2a391ed7bbf709eb0722987706ddf26e881a81f2d3c667'),  # LIGHT_PATTERNS
    (BACKEND, 66, 69, 'ebeeeffc51cf0c66f4cb1e7662bfaf770de384b9d5ce0367570810d5d345e02c'),  # matchesPattern
    (BACKEND, 72, 79, '129a4736487b4011cfc8a53fb7ca2d45b7603feb749dd2d01400c2e70fbe6f99'),  # lightestModel
    (BACKEND, 82, 92, '01ffcc0005588229c6d03eb512eb3d7b0545b95f65bed64c632a7381a973dc78'),  # languageRule
    (BACKEND, 95, 109, '750d01941038930082251966ef3b1eb15403a9edbb3784ec2ca43c71daa8153a'),  # summaryPrompt
    (BACKEND, 112, 116, 'd86edb0be74b258107e0a56ce21b76bb53ef38a7266713d790479568624f688a'),  # cleanReply
    (BACKEND, 132, 139, '9a40a10bbce34aa20510933898651c0e5a0c1bb5ef14e8a74cdd945c170051da'),  # latestFinishedTurn
    (BACKEND, 142, 148, '48c8f2d37ad1a337a839942ff3b5f5288e7220becff695370a753cc6d6626dec'),  # replyBody
    (BACKEND, 151, 161, '89c52dac415b6ff8dec8767eeacd04b23adc3e401d8d60fe8bc5f0da52a2cbdc'),  # targetOf
]

MUTANTS = [
    ('mini_suffix', '!letter(id[i + m])', 'letter(id[i + m])'),
    ('pattern_priority', 'Pattern::Haiku => { return Some(Pattern::Luna); }', 'Pattern::Haiku => { return Some(Pattern::Mini); }'),
    ('include_fast', '!scan(id, fast, false) && matches_pattern', 'matches_pattern'),
    ('ignore_stopping', 'Status::Stopping => { return true; }', 'Status::Stopping => { return false; }'),
    ('kana_strict', 'if kana * 20 >= letters', 'if kana * 20 > letters'),
    ('hangul_strict', 'if hangul * 5 >= letters', 'if hangul * 5 > letters'),
    ('cjk_strict', 'if cjk * 10 >= letters * 3', 'if cjk * 10 > letters * 3'),
    ('no_empty_fence', 'if n >= 7 && fence', 'if n > 7 && fence'),
    ('selection_max_exclusive', 'if units > selection_max()', 'if units >= selection_max()'),
    ('reply_min_exclusive', 'if units < reply_min()', 'if units <= reply_min()'),
    ('cut_strict', 'if units + width > max_units', 'if units + width >= max_units'),
    ('last_eligible', 'if eligible(vec_get::<String>(ids, i), p) { return Some(i); }',
     'let count: usize = len(ids);\n            let k: usize = count - 1 - i;\n            if eligible(vec_get::<String>(ids, k), p) { return Some(k); }'),
    ('latest_skips_first', 'while i > 0\n', 'while i > 1\n'),
    ('finished_is_growing', 'return Body::Ok;', 'return Body::Growing;'),
    ('empty_reply_short', 'if units == 0 { return Reply::NoReply; }', 'if units == 0 { return Reply::TooShort; }'),
]


def driver(work):
    path = HERE.parent / 'supervisor' / 'common.py'
    spec = importlib.util.spec_from_file_location('replysum_common', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def cut_lair(args, work):
    """Check every range of RANGES by number and hash; write the cut lines to one file."""
    files = {}
    for name in (SHARED, BACKEND):
        if args.lair_copy:
            files[name] = (args.lair_copy / name).read_text(encoding='utf-8').split('\n')
        else:
            files[name] = subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{name}']).decode().split('\n')
    blocks = []
    for name, first, last, digest in RANGES:
        block = '\n'.join(files[name][first - 1:last])
        if hashlib.sha256(block.encode()).hexdigest() != digest:
            raise RuntimeError(f'{name}:{first}-{last} is not the text of {LAIR_COMMIT}')
        blocks.append(block)
    print(f'source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)', flush=True)
    out = work / 'cut.ts'
    out.write_text('\n'.join(blocks) + '\n', encoding='utf-8')
    return out


def fixtures(args, work):
    result = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(cut_lair(args, work)), str(args.seed), str(args.random)],
        timeout=120,
    )
    return json.loads(result)


def check_structure():
    """root.pruv against the hand: the same types (member names) and fns in file order, and per fn the same count of
    loops and string allocations / appends. `next_pattern` is the one root-only fn: it stands for the hand's
    `LIGHT_PATTERNS` array (LMAPPLAN136-G1)."""
    hand = re.sub(r'//[^\n]*', '', (HERE / 'hand' / 'replysum.rs').read_text())
    root = re.sub(r'//[^\n]*', '', (HERE / 'root.pruv').read_text())

    def types(src):
        found = re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S)
        return [(kind, name, tuple(m.strip().removeprefix('pub ').split(':')[0] for m in body.split(',') if m.strip()))
                for kind, name, body in found]

    def fns(src):
        marks = list(re.finditer(r'^(?:pub )?(?:fn|const|struct|enum) (\w+)', src, re.M))
        ends = [m.start() for m in marks[1:]] + [len(src)]
        return {m.group(1): src[m.start():end] for m, end in zip(marks, ends) if ' fn ' in ' ' + m.group(0)}

    def shape(body, allocs):
        return len(re.findall(r'\b(?:while|for) ', body)), tuple(len(re.findall(p, body)) for p in allocs)

    hf, rf = fns(hand), fns(root)
    rf.pop('next_pattern', None)
    diffs = 0
    if types(hand) != types(root):
        diffs += 1
        print(f'types differ: hand {types(hand)}\n  root {types(root)}')
    if list(hf) != list(rf):
        diffs += 1
        print(f'fns differ: hand {list(hf)}\n  root {list(rf)}')
    for name in hf:
        if name not in rf:
            continue
        # `forall` / `exists` clauses of root contracts hold no `while` / `for ` word.
        h = shape(hf[name], (r'String::with_capacity\(', r'String::from\(', r'\.push_str\('))
        r = shape(rf[name], (r'string_with_capacity\(', r'string_from\(', r'string_push_str\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/allocs {h}, root {r}')
    print('language-forced difference: next_pattern (root) for the LIGHT_PATTERNS array (hand), LMAPPLAN136-G1')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(types(hand))} types)', flush=True)
    return bool(diffs)


def build(tools, backend, source, out):
    out.mkdir()
    manifest = source.parent / 'pruv.json'
    result = tools.compile_pruv('rs', str(source), str(out), backend, ['--manifest', str(manifest)])
    if result['rc']:
        return None, result
    link = []
    if backend == 'llvm':
        link, error = tools.build_llvm_objects(result['ll'], 'replysum', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text(
        (HERE / 'harness.rs').read_text()
        .replace('@SOL@', result['rs']).replace('@HAND@', str(HERE / 'hand' / 'replysum.rs'))
    )
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', str(harness),
                    '-o', str(binary), *link], check=True, timeout=120)
    return binary, None


def answers(binary, payload, expected):
    process = subprocess.run([binary, 'cases'], input=payload, text=True, capture_output=True, timeout=120)
    if process.returncode:
        raise RuntimeError(f'runner exit {process.returncode}: {process.stderr}')
    rows = [row.split('|') for row in process.stdout.splitlines()]
    if len(rows) != expected or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'invalid runner output ({len(rows)} rows for {expected} fixtures)')
    return rows


def compare(rows, cases, lane):
    return [(i, case['input'][:120], case['expected'][:120], row[lane][:120])
            for i, (case, row) in enumerate(zip(cases, rows))
            if case['expected'] != row[lane]]


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def cases_run(tools, work, cases, payload):
    failed = False
    kd = Counter(case['difference'] for case in cases if case['difference'])
    print(f'Lair {LAIR_COMMIT}: {len(cases)} fixtures, spec differences {dict(kd)}', flush=True)
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, HERE / 'root.pruv', work / backend)
            if error:
                raise RuntimeError(describe(error))
            rows = answers(binary, payload, len(cases))
            for lane, name in enumerate(('hand', 'Pruv')):
                bad = compare(rows, cases, lane)
                print(f'rs/{backend} {name}: {len(cases)-len(bad)} passed, {len(bad)} failed', flush=True)
                for diff in bad[:5]:
                    print('  fixture, input, expected, actual:', diff)
                failed |= bool(bad)
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def mutants_run(tools, work, cases, payload):
    original = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, old, new in MUTANTS:
        directory = work / name
        directory.mkdir()
        source = directory / 'root.pruv'
        if original.count(old) != 1:
            print(f'{name}: ERROR mutation site is ambiguous or missing', flush=True)
            continue
        source.write_text(original.replace(old, new))
        (directory / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        try:
            binary, error = build(tools, 'rust', source, directory / 'build')
            if error:
                codes = error['errors']
                if codes and all(item.get('stage') == 'verify' for item in codes):
                    status = f"killed by proof ({codes[0]['code']})"
                    killed += 1
                else:
                    status = f'ERROR {describe(error)}'
            else:
                bad = compare(answers(binary, payload, len(cases)), cases, 1)
                status = f'killed by judge ({len(bad)} fixtures)' if bad else 'SURVIVED'
                killed += bool(bad)
        except (RuntimeError, subprocess.SubprocessError) as error:
            status = f'ERROR {error}'
        print(f'{name}: {status}', flush=True)
    print(f'{killed} killed, {len(MUTANTS)-killed} failed', flush=True)
    return killed != len(MUTANTS)


def perf_run(tools, work, rounds, size):
    failed = False
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, HERE / 'root.pruv', work / f'perf_{backend}')
            if error:
                raise RuntimeError(describe(error))
            stdout = subprocess.check_output([binary, 'perf', str(rounds), str(size)], text=True, timeout=600)
            times = defaultdict(list)
            memory = {}
            for row in stdout.splitlines():
                words = row.split()
                if words[0] == 'mem':
                    memory[words[1], words[2]] = int(words[3]), int(words[4])
                else:
                    times[words[1], words[2]].append(int(words[3]))
            for cell in ('language', 'model', 'clean'):
                hand = statistics.median(times['hand', cell])
                pruv = statistics.median(times['pruv', cell])
                (ha, hp), (pa, pp) = memory['hand', cell], memory['pruv', cell]
                print(f'rs/{backend} {cell} n={size} median ns: hand {hand:g}, Pruv {pruv:g}, ratio {pruv/hand:.3f}; '
                      f'allocs hand {ha}, Pruv {pa}; peak heap bytes hand {hp}, Pruv {pp}', flush=True)
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'structure', 'perf'))
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=2000)
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--size', type=int, default=100000, help='items per perf cell')
    cli.add_argument('--lair-copy', type=Path, help=f'source tree containing both files at {LAIR_COMMIT}')
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1 or args.size < 1:
        cli.error('random must be nonnegative, rounds and size must be positive')
    if args.only == 'structure':
        return int(check_structure())
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as tmp:
        work = Path(tmp)
        os.environ['TMPDIR'] = str(work)
        tools = driver(work)
        failed = check_structure() if args.only is None else False
        if args.only != 'perf':
            cases = fixtures(args, work)
            payload = ''.join(case['input'] + '\n' for case in cases)
            if args.only != 'mutants':
                failed |= cases_run(tools, work, cases, payload)
            if args.only != 'cases':
                failed |= mutants_run(tools, work, cases, payload)
        if args.only in (None, 'perf'):
            failed |= perf_run(tools, work, args.rounds, args.size)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
