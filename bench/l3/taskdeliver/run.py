"""LMAP-PG pinned Lair comparison, mutations and performance smoke."""
import argparse
import hashlib
import importlib.util
import json
import os
import random
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/taskdeliver.rs'
MANIFEST = HERE / 'pruv.json'
# Judged Lair names, both from src/backend/automation/deliver.ts: deliveryRequestId, deliveryText.
LAIR_COMMIT = 'dc75b4738'
SOURCE = 'src/backend/automation/deliver.ts'
LAIR = Path(os.getenv('LAIR_REPO') or Path.home() / 'Projects/lair')
# (first line, last line, sha256 of those lines joined by '\n'); no Lair text is stored here
RANGES = [
    (9, 9, '3dbc46ddd581cd87de142552cd869008d0773f877ae5ebcd004e58c016322de3'),
    (15, 18, 'eac09e6785b0dfe4e08c7f3f934d82336450ed1b08313c51aab80153114af890'),
    (21, 34, '33f10d54c91da69ac6f022d79a4f12460d704d190fdb4eef37fb1a1196ee1f04'),
]
PRELUDE = """import { createHash } from 'node:crypto';
type TaskEvent = { scheduleId: string; id: string; data?: unknown };
"""


def lair_copy(copy, work):
    if copy:
        source = (Path(copy) / SOURCE).read_text(encoding='utf-8')
    else:
        source = subprocess.check_output(
            ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'], encoding='utf-8')
    lines = source.split('\n')
    parts, total = [PRELUDE], 0
    for first, last, digest in RANGES:
        piece = lines[first - 1:last]
        joined = '\n'.join(piece)
        if len(piece) != last - first + 1 or hashlib.sha256(joined.encode()).hexdigest() != digest:
            raise ValueError(f'{SOURCE} {first}-{last} does not match {LAIR_COMMIT}')
        parts.append(joined + '\n')
        total += len(piece)
    print(f'source: {total} lines in {len(RANGES)} ranges of {SOURCE} match {LAIR_COMMIT} (number, sha256)', flush=True)
    dst = work / 'lair'
    dst.mkdir()
    (dst / 'lair.ts').write_text(''.join(parts), encoding='utf-8')
    return dst


def gen_cases(seed, count):
    def event(kind, **fields):
        defaults = [
            dict(a='', b=''),
            dict(a='위임', b='completed', excerpt=''),
            dict(a='inner-task', b='inner-event', result='done'),
            dict(body=''),
            dict(a='연결'),
        ][kind]
        return {'op': 'text', 'kind': kind, **defaults, **fields}

    def request(schedule, key, length):
        return dict(op='id', scheduleId=schedule, eventKey=key, hexLength=length)

    yield request('', '', 32)
    yield request('작업', '키😀', 64)
    for kind in range(5):
        yield event(kind)
    yield event(0, a='t\né', b='😀', prefix=' \t\n\v\f\r ')
    yield event(1, title='', excerpt='내용\n')
    yield event(1, title='제목', b='failed', prefix=' \t 앞\n줄 \v\r')
    yield event(2, result='unchanged', prefix='')
    yield event(3, contentType='', body='')
    yield event(3, contentType='text/plain', body='é\n한😀')
    yield event(4, payload=None)
    yield event(4, payload={'z': ['é', '한', '😀', '\n'], 'a': 1})
    yield event(3, body='😀éabcd' * 10_000)
    yield event(0, prefix='한😀')
    yield event(0, prefix='\u00a0', kd=True)
    yield event(3, prefix=' \u2003앞\ufeff ', body='x', kd=True)
    yield event(0, prefix='내부\u00a0공백')
    yield event(3, prefix='x' * 40_001, body='ignored by cut')

    # Header plus the blank line contributes 28 units for a webhook without a type.
    for unit in ('x', 'é', '한'):
        for total in (39_999, 40_000, 40_001):
            yield event(3, body=unit * (total - 28))
    yield event(3, body='x' * (39_999 - 28) + '😀tail', kd=True)
    yield event(3, body='한' * (40_000 - 2 - 28) + '😀')
    yield event(3, body='é' * (40_000 - 2 - 28) + '😀tail')

    rng = random.Random(seed)

    def sample():
        return ''.join(rng.choices('ab12 /\r\n\t\x00é한😀', k=rng.randrange(25)))

    for _ in range(count):
        if rng.randrange(6) == 0:
            yield request(sample(), sample(), rng.choice((32, 64)))
            continue
        kind = rng.randrange(5)
        prefix = rng.choice((None, sample(), ' \t' + sample() + '\r'))
        a, b = sample(), sample()
        fields = [
            dict(a=a, b=b),
            dict(a=a, b=rng.choice(('completed', 'failed')), title=sample(), excerpt=b),
            dict(a=a, b=b, result=rng.choice(('unchanged', 'done', 'judge', 'human', 'retry'))),
            dict(contentType=rng.choice(('', 'application/json', 'text/plain')), body=b),
            dict(a=a, payload={'data': [b, sample(), rng.randrange(100)]}),
        ][kind]
        yield event(kind, prefix=prefix, **fields)


def fixed_cases():
    """boundaries the generators rarely make (LMAPWXWY-T1). The connector JSON is never empty (`null` at least)."""
    def event(kind, **fields):
        return {'op': 'text', 'kind': kind, 'prefix': '', **fields}
    # every kind with all payloads empty and an empty prefix: the exact-length ensures
    yield event(0, a='', b='')
    yield event(1, a='', b='', title='', excerpt='')
    yield event(2, a='', b='', result='')
    yield event(3, contentType='', body='')
    yield event(4, a='', payload=None)
    yield event(0, a='t', b='e', prefix=' \t\n ')
    yield event(1, a='d', b='completed', title='x', excerpt='')
    yield event(3, contentType='text/plain', body='')
    yield event(1, a='d', b='failed', title=' ', excerpt='x')
    yield event(3, contentType=' ', body='x')


def judged_cases(args, work):
    fixed = list(fixed_cases())
    cases = list(gen_cases(args.seed, args.random)) + fixed
    path = work / 'cases.json'
    path.write_text(json.dumps(cases), encoding='utf-8')
    inputs = work / 'cases.txt'
    output = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair_copy(args.lair_copy, work)), str(path), str(inputs)],
        encoding='utf-8', timeout=120)
    rows = output.split('\n')[:-1]
    if len(rows) != len(cases):
        raise ValueError(f'Node returned {len(rows)} rows for {len(cases)} cases')
    expected = []
    known_differences = 0
    for index, (case, row) in enumerate(zip(cases, rows)):
        lair, spec = map(json.loads, row.split('\t'))
        kd = case.get('kd', False)
        if (lair != spec) != kd:
            raise ValueError(f'case {index}: expected difference={kd}, Lair={lair[:100]!r}, spec={spec[:100]!r}')
        known_differences += kd
        expected.append(spec.encode('utf-8').hex())
    print(f'Node: {len(expected)} cases ({len(fixed)} added fixed), {known_differences} known-difference cases', flush=True)
    return inputs, expected


MUTANTS = [
    ('tick_label', '[lair task event: tick]', '[lair task event: task]'),
    ('delegation_state', 'out, " ("', 'out, " ["'),
    ('title_label', '\\ntitle: ', '\\nTitle: '),
    ('result_label', '\\nresult: ', '\\nResult: '),
    ('content_type_label', '\\ncontent-type: ', '\\nContent-Type: '),
    ('connector_label', '\\nid: ', '\\nID: '),
    ('emoji_width', 'if byte >= 240 { 2 } else { 1 }', 'if byte >= 240 { 1 } else { 1 }'),
    ('digest_second_word', 'subview(hex, 8, 12)', 'subview(hex, 12, 16)'),
    ('title_always', 'if len(title) != 0 {', 'if len(title) >= 0 {'),
    ('arm_swap', 'string_push_str(move out, outcome)', 'string_push_str(move out, id)'),
]


def check_structure(source):
    """the same fns and types (struct members, enum variants with payload counts) in file order, per fn the same count
    of loops, ifs, matches and equality / emptiness tests, and one edit site per mutant."""
    hand = re.sub(r'(?m)^\s*//.*\n|\s//[^\n"]*$', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//.*\n', '', source)
    root = re.sub(r'(?m)^\s*(?:requires|ensures|invariant|decreases)\b.*\n', '', root)

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            members = re.findall(r'(?:pub )?(\w+)(\([^)]*\))?(?::[^,]*)?(?:,|$)', body.strip())
            out.append((kind, name, tuple((m.strip(), p.count(',') + 1 if p else 0) for m, p in members)))
        return out

    def form(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        body = src[start:src.index('\n}\n', start)]
        return tuple(len(re.findall(p, body)) for p in (r'\bwhile ', r'\bif ', r'\bmatch ', r'==|!=|is_empty\(\)'))

    diffs = 0
    hf, rf, ht, rt = fns(hand), fns(root), types(hand), types(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name in rf and form(hand, name) != form(root, name):
            diffs += 1
            print(f'  {name}: loops/ifs/matches/eq hand {form(hand, name)}, root {form(root, name)}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    if diffs:
        raise ValueError('structure differs')
    for name, old, _ in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'mutant {name}: expected exactly one edit site')


def build(g, backend, root, out, verify=True):
    out.mkdir(parents=True, exist_ok=True)
    manifest = root.parent / MANIFEST.name
    if root != ROOT:
        manifest.write_text(MANIFEST.read_text())
    flags = ['--manifest', str(manifest)] + ([] if verify else ['--no-verify'])
    compiled = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if compiled['rc']:
        if compiled['errors']:
            return None, compiled['errors']
        raise RuntimeError(compiled['stderr'])
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'taskdeliver', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', *(['--cfg', 'llvm'] if compiled['ll'] else []), str(harness), '-o', str(exe), *extra], check=True)
    return exe, None


def compare(exe, inputs, expected, *, mutant=False):
    output = subprocess.check_output([str(exe), 'cases', str(inputs)], text=True, timeout=1200)
    rows = output.splitlines()
    if len(rows) != len(expected):
        raise ValueError(f'runner returned {len(rows)} rows for {len(expected)} cases')
    differences = []
    for index, (row, want) in enumerate(zip(rows, expected)):
        hand, pruv = row.split('\t')
        for name, actual in [('hand', hand), ('pruv', pruv)]:
            if actual != want:
                if mutant and name == 'hand':
                    raise ValueError(f'hand disagrees with Node in case {index}')
                differences.append((index, name, want, actual))
    return differences


def run_mutants(g, work, source, inputs, expected, verify):
    results = {}
    for name, old, new in MUTANTS:
        directory = work / 'mutants' / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / ROOT.name
        root.write_text(source.replace(old, new, 1))
        exe, rejection = build(g, 'rust', root, directory / 'build', verify)
        if rejection:
            if any(error.get('stage') not in ('parse', 'type', 'verify', 'proof') for error in rejection):
                raise RuntimeError(f'{name}: unexpected compiler failure: {rejection}')
            status = f'rejected ({rejection[0]})'
        else:
            differences = compare(exe, inputs, expected, mutant=True)
            status = f'killed ({len(differences)} cases)' if differences else 'SURVIVED'
        results[name] = status
        print(f'{name}: {status[:200]}', flush=True)
    killed = sum(status != 'SURVIVED' for status in results.values())
    rejected = sum(status.startswith('rejected') for status in results.values())
    print(f'mutants: {killed}/{len(results)} killed ({rejected} by the compiler)')
    return 'SURVIVED' in results.values()


def max_rss(exe, cell, lane):
    """max RSS (KB) of a process that runs one lane of one cell once"""
    p = subprocess.Popen([str(exe), 'perf', '1', cell, lane], stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'perf {cell} {lane} exited {p.returncode}')
    return usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss


def run_perf(exe, cells, rounds):
    failed = False
    for cell in cells:
        output = subprocess.check_output([str(exe), 'perf', str(rounds), cell], text=True, timeout=1800)
        rows = {}
        for line in output.splitlines():
            row = json.loads(line)
            rows.setdefault(row['name'], {})[row['lane']] = row
        rss = {lane: max_rss(exe, cell, lane) for lane in ('hand', 'pruv')}
        for name, lanes in rows.items():
            hand, pruv = lanes['hand'], lanes['pruv']
            match = hand['check'] == pruv['check']
            failed |= not match
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            print(f"{cell} {name}: hand {hand['per_call_ns']:.2f} ns, Pruv {pruv['per_call_ns']:.2f} ns, "
                  f"ratio {ratio:.3f}, allocs/round hand/pruv {hand['allocs_per_round']}/{pruv['allocs_per_round']}, "
                  f"peak heap B {hand['peak']}/{pruv['peak']}, cell max RSS KB {rss['hand']}/{rss['pruv']}"
                  f"{'' if match else ' CHECK MISMATCH'}")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('structure', 'cases', 'mutants', 'perf'))
    parser.add_argument('--no-verify', action='store_true', help='build mutants without the verifier')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--lair-copy', help='directory containing src/ from the pinned Lair commit')
    args = parser.parse_args()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or any(cell not in ('M', 'L') for cell in cells):
        parser.error('expected positive rounds, non-negative random count, and cells M,L')
    source = ROOT.read_text()
    check_structure(source)
    if args.only == 'structure':
        return 0
    with TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        work = Path(directory)
        if args.only != 'perf':
            inputs, expected = judged_cases(args, work)

        common = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
        shared = importlib.util.module_from_spec(common)
        common.loader.exec_module(shared)
        g, _ = shared.configure(work)
        failed = False
        for compiler, backend in shared.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            exe, rejection = build(g, backend, ROOT, work / f'{compiler}_{backend}')
            if rejection:
                print(f'{compiler}/{backend}: compile/verify failed: {rejection}')
                failed = True
                continue
            if args.only in (None, 'cases', 'mutants'):
                differences = compare(exe, inputs, expected)
                print(f'{compiler}/{backend}: {len(expected)} cases, {len(differences)} unexplained differences')
                for index, lane, want, actual in differences[:8]:
                    print(f'  {index} {lane}: expected {want[:100]}, got {actual[:100]}')
                failed |= bool(differences)
            if args.only in (None, 'perf'):
                print(f'{compiler}/{backend}: performance smoke')
                failed |= run_perf(exe, cells, args.rounds)
        if not failed and args.only in (None, 'mutants'):
            failed |= run_mutants(g, work, source, inputs, expected, not args.no_verify)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
