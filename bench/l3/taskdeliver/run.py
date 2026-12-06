"""LMAP-PG pinned Lair comparison, mutations and performance smoke."""
import argparse
import importlib.util
import json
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
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '509849fc'
SOURCE = 'src/backend/automation/deliver.ts'

# Real source text at the pinned line numbers, including comments and blank lines.
EXCERPTS = [
    (9, "const DELIVER_TEXT_MAX = 40_000;\n"),
    (15, r"""export function deliveryRequestId(scheduleId: string, eventKey: string): string {
  const hex = createHash('sha256').update(scheduleId + eventKey).digest('hex').slice(0, 32);
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20, 32)}`;
}
"""),
    (21, r"""export function deliveryText(event: TaskEvent, prefix: string | undefined): string {
  const data = event.data;
  // 주기 사건(자료 없음)은 작업 번호와 사건 번호만 싣는다.
  const lines = [`[lair task event: ${data?.kind ?? 'tick'}]`];
  if (!data) lines.push(`task: ${event.scheduleId}`, `event: ${event.id}`);
  else switch (data.kind) {
    case 'delegation': lines.push(`delegation: ${data.delegationId} (${data.state})`, ...(data.title ? [`title: ${data.title}`] : []), '', data.excerpt); break;
    case 'task': lines.push(`task: ${data.scheduleId}`, `event: ${data.eventId}`, `result: ${data.result}`); break;
    case 'webhook': lines.push(...(data.contentType ? [`content-type: ${data.contentType}`] : []), '', data.body); break;
    case 'connector': lines.push(`id: ${data.id}`, '', JSON.stringify(data.data) ?? 'null'); break;
  }
  const head = prefix?.trim() ? prefix.trim() + '\n\n' : '';
  return (head + lines.join('\n')).slice(0, DELIVER_TEXT_MAX);
}
"""),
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
    parts = [PRELUDE]
    for first, excerpt in EXCERPTS:
        pinned = excerpt.split('\n')[:-1]
        for number, line in enumerate(pinned, first):
            if lines[number - 1:number] != [line]:
                raise ValueError(f'{SOURCE}:{number} differs from {LAIR_COMMIT}')
        parts.append('\n'.join(lines[first - 1:first - 1 + len(pinned)]) + '\n')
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


def judged_cases(args, work):
    cases = list(gen_cases(args.seed, args.random))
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
    print(f'Node: {len(expected)} cases, {known_differences} known-difference cases', flush=True)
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
]


def check_structure(source):
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pruv, hand = pattern.findall(source), pattern.findall(HAND.read_text())
    if pruv != hand:
        raise ValueError(f'function order mismatch: {pruv} vs {hand}')
    print(f'structure: {len(pruv)} functions in the same order')
    for name, old, _ in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'mutant {name}: expected exactly one edit site')


def build(g, backend, root, out):
    out.mkdir(parents=True, exist_ok=True)
    manifest = root.parent / MANIFEST.name
    if root != ROOT:
        manifest.write_text(MANIFEST.read_text())
    compiled = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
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


def run_mutants(g, work, source, inputs, expected):
    results = {}
    for name, old, new in MUTANTS:
        directory = work / 'mutants' / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / ROOT.name
        root.write_text(source.replace(old, new, 1))
        exe, rejection = build(g, 'rust', root, directory / 'build')
        if rejection:
            if any(error.get('stage') not in ('parse', 'type', 'verify', 'proof') for error in rejection):
                raise RuntimeError(f'{name}: unexpected compiler failure: {rejection}')
            status = f'rejected ({rejection[0]})'
        else:
            differences = compare(exe, inputs, expected, mutant=True)
            status = f'killed ({len(differences)} cases)' if differences else 'SURVIVED'
        results[name] = status
        print(f'{name}: {status}', flush=True)
    return 'SURVIVED' in results.values()


def run_perf(exe, cells, rounds):
    failed = False
    for cell in cells:
        output = subprocess.check_output([str(exe), 'perf', str(rounds), cell], text=True, timeout=1800)
        rows = {}
        for line in output.splitlines():
            row = json.loads(line)
            rows.setdefault(row['name'], {})[row['lane']] = row
        for name, lanes in rows.items():
            hand, pruv = lanes['hand'], lanes['pruv']
            match = hand['check'] == pruv['check']
            failed |= not match
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            if name == 'delivery_text' and ratio > 1.5:
                print(f'{cell}: builder ratio > 1.5; see LMAPFN-P1 / LMAPJW-P1/P2')
            print(f"{cell} {name}: hand {hand['per_call_ns']:.2f} ns, Pruv {pruv['per_call_ns']:.2f} ns, "
                  f"ratio {ratio:.3f}, allocs/round {hand['allocs_per_round']}/{pruv['allocs_per_round']}"
                  f"{'' if match else ' CHECK MISMATCH'}")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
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
            failed |= run_mutants(g, work, source, inputs, expected)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
