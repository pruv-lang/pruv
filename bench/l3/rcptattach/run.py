#!/usr/bin/env python3
"""Run receipt attachment cases, mutants, and perf smoke cells."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '85998d42'
SOURCE = 'src/backend/receipt-dispatch.ts'

# Exact lines at the pinned commit. Only these functions enter the judge module.
LAIR_LINES = """export function receiptHasLegacyNullAttachmentSha(receipt: StoredReceipt): boolean {
  try {
    const payload = JSON.parse(receipt.canonicalPayload) as { attachments?: Array<{ sha256?: unknown }> };
    const attachments = Array.isArray(payload.attachments) ? payload.attachments : [];
    return attachments.some(entry => entry.sha256 === null);
  } catch { return false; }
}

export function findDispatchAttachment(session: Session, spec: { attachments: Attachment[]; fromQueue?: QueuedRequest[] }, id: string): Attachment | undefined {
  const fromBatch = spec.fromQueue?.flatMap(item => item.attachments ?? []).find(file => file.id === id);
  if (fromBatch) return fromBatch;
  const fromSpec = spec.attachments.find(file => file.id === id);
  if (fromSpec) return fromSpec;
  return session.pendingAttachments?.find(file => file.id === id);
}

export function dispatchAttachmentSource(session: Session, spec: { attachments: Attachment[]; fromQueue?: QueuedRequest[] }): Attachment[] {
  if (spec.fromQueue) {
    return [...new Map(spec.fromQueue.flatMap(item => item.attachments ?? []).map(file => [file.id, file])).values()];
  }
  return spec.attachments.length ? spec.attachments : (session.pendingAttachments ?? []);
}
"""

MUTANTS = [
    ('ignore_throw', 'if entry_kind[i] == 2 { return false; }',
     'if entry_kind[i] == 2 { return true; }'),
    ('skip_first_id', 'if string_eq(vec_get::<String>(ids, i), id) { return i; }',
     'if i > 0 && string_eq(vec_get::<String>(ids, i), id) { return i; }'),
    ('wrong_find_source', 'return pick(0, batch);', 'return pick(1, batch);'),
    ('empty_batch_falls_through', 'if !has_batch {', 'if !has_batch || len(batch_ids) == 0 {'),
    ('keep_first_value', 'let old_index: i64 = replace(inout order[slot + 1], i);',
     'let old_index: i64 = replace(inout order[slot + 1], 0);'),
    ('overwrite_first_slot', 'replace(inout order[slot + 1], i)',
     'replace(inout order[1], i)'),
]


def checked_lair_copy(directory):
    if directory is not None:
        original = (directory / SOURCE).read_text(encoding='utf-8')
    else:
        original = subprocess.check_output(
            ['git', '-C', str(LAIR), 'show', f'{COMMIT}:{SOURCE}'], encoding='utf-8',
        )
    actual = original.splitlines()
    for line_number, want in enumerate(LAIR_LINES.splitlines(), 5):
        if line_number > len(actual) or actual[line_number - 1] != want:
            raise ValueError(f'{SOURCE}:{line_number} differs from Lair {COMMIT}: expected {want!r}')
    (WORK / 'lair.mts').write_text(LAIR_LINES, encoding='utf-8')


def fixtures(seed, count):
    rng = random.Random(seed)
    values = [None, {}, {'sha256': None}, {'sha256': ''}, {'sha256': False},
              {'sha256': 0}, {'sha256': []}, {'sha256': 'null'}, 0, '', False, []]
    payloads = ['', '{', '{"attachments":[{"sha256":null}]} trailing', 'null',
                'false', '0', '"text"', '[]', '{}', '{"attachments":null}',
                '{"attachments":{"0":{"sha256":null},"length":1}}', '{"attachments":"text"}']
    payloads.extend(json.dumps({'attachments': entries}) for entries in
                    [[], *[[v] for v in values], *[[a, b] for a in values for b in values]])
    cases = [{'op': 'L', 'payload': p} for p in payloads]
    names = ['', 'a', 'A', 'a b', 'a\nb', 'é', 'e\u0301', '한글', '😀', 'x\0y', '__proto__', 'constructor']

    def add_attachments(queue, spec, pending, probes):
        base = {'queue': queue, 'spec': spec, 'pending': pending}
        cases.append(dict(base, op='S'))
        cases.extend(dict(base, op='F', id=id) for id in probes)

    for queue in [None, [], [None, False, []], [['a']], [['A', 'a', 'A'], [], ['a', 'A']],
                  [names, None, False, list(reversed(names))]]:
        for spec in [[], ['a', 'a', 'A']]:
            for pending in [None, [], ['a', 'a', 'A', '😀']]:
                add_attachments(queue, spec, pending, ['', 'a', 'A', '😀', 'miss'])

    def sample():
        return rng.choices(names, k=rng.randrange(9))

    for _ in range(count):
        if rng.randrange(3) == 0:
            payload = json.dumps({'attachments': rng.choices(values, k=rng.randrange(16))})
            cases.append({'op': 'L', 'payload': payload})
        else:
            queue = None if rng.randrange(4) == 0 else [
                rng.choice([None, False, sample(), sample()]) for _ in range(rng.randrange(6))]
            add_attachments(queue, sample(), rng.choice([None, sample()]), [rng.choice(names + ['miss'])])
    return cases


def judge(args):
    checked_lair_copy(args.lair_copy)
    cases = fixtures(args.seed, args.random)
    path = WORK / 'cases.json'
    path.write_text(json.dumps(cases), encoding='utf-8')
    rows = subprocess.check_output(['node', HERE / 'judge.mjs', path], text=True, timeout=120).splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node returned {len(rows)} rows for {len(cases)} fixtures')
    encoded, expected = zip(*(row.split('|') for row in rows))
    return '\n'.join(encoded) + '\n', expected


def build_harness(rustc, out, sol='', flags=()):
    out.mkdir(parents=True, exist_ok=True)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol)
                       .replace('@HAND@', str(HERE / 'hand' / 'receipt_dispatch.rs')))
    exe = out / 'runner'
    subprocess.run([rustc, '-O', '--edition', '2021', harness, '-o', exe, *flags],
                   check=True, timeout=120)
    return exe


def build(tools, backend, root, out):
    out.mkdir(parents=True, exist_ok=True)
    result = tools.compile_pruv('rs', str(root), str(out), backend,
                                ['--manifest', str(root.with_name('pruv.json'))])
    if result['rc']:
        return None, result
    flags = []
    if backend == 'llvm':
        flags, error = tools.build_llvm_objects(result['ll'], 'rcptattach', str(out))
        if error:
            raise RuntimeError(error)
    return build_harness(tools.RUSTC, out, result['rs'], flags), result


def compare(exe, payload, expected):
    got = subprocess.check_output([exe, 'cases'], input=payload, text=True, timeout=120).splitlines()
    rows = [row.split('|') for row in got]
    if len(rows) != len(expected) or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'invalid harness output ({len(rows)} rows for {len(expected)} fixtures)')
    return [[(i, want, row[lane]) for i, (want, row) in enumerate(zip(expected, rows))
             if want != row[lane]] for lane in range(2)]


def mutants(tools, payload, expected):
    original = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise ValueError(f'mutant {name}: expected one edit site')
        directory = WORK / 'mutants' / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / 'root.pruv'
        root.write_text(original.replace(old, new))
        shutil.copyfile(HERE / 'pruv.json', directory / 'pruv.json')
        exe, result = build(tools, 'rust', root, directory)
        if exe is None:
            errors = [e for e in result['errors'] if 'stage' in e]
            if not errors or any(e['stage'] != 'verify' for e in errors):
                raise RuntimeError(f'mutant {name} failed outside verification: {result}')
            status = 'killed by verifier'
        else:
            hand_bad, pruv_bad = compare(exe, payload, expected)
            if hand_bad:
                raise RuntimeError(f'mutant {name}: hand disagreed with Node: {hand_bad[:3]}')
            status = 'killed by judge' if pruv_bad else 'SURVIVED'
        killed += status != 'SURVIVED'
        print(f'{name}: {status}')
    print(f'{killed}/{len(MUTANTS)} mutants killed')
    return killed == len(MUTANTS)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=['judge', 'cases', 'mutants', 'perf', 'hand'])
    cli.add_argument('--lair-copy', type=Path, help=f'source tree containing {SOURCE} at {COMMIT}')
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=3000)
    cli.add_argument('--rounds', type=int, default=5)
    args = cli.parse_args()
    if args.rounds < 1 or args.random < 0:
        cli.error('rounds must be positive and random must be nonnegative')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    if args.only != 'perf':
        payload, expected = judge(args)
        print(f'Node judged {len(expected)} cases', flush=True)
    if args.only == 'judge':
        return 0
    if args.only == 'hand':
        rustc = shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
        exe = build_harness(rustc, WORK / 'hand', flags=['--cfg', 'hand_only'])
        hand_bad, _ = compare(exe, payload, expected)
        print(f'Hand Rust: {len(hand_bad)} differences from Node', hand_bad[:5])
        return int(bool(hand_bad))

    spec = importlib.util.spec_from_file_location('supervisor_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    tools, _ = common.configure(WORK)
    ok = True
    for _, backend in common.PAIRS:
        try:
            exe, result = build(tools, backend, HERE / 'root.pruv', WORK / backend)
            if exe is None:
                raise RuntimeError(f'compile/verify failed: {result}')
            print(f'rs/{backend}: verified and built', flush=True)
            if args.only in (None, 'cases', 'mutants'):
                hand_bad, pruv_bad = compare(exe, payload, expected)
                print(f'rs/{backend}: {len(hand_bad)} hand / {len(pruv_bad)} Pruv differences from Node', flush=True)
                for lane, bad in [('hand', hand_bad), ('Pruv', pruv_bad)]:
                    for i, want, actual in bad[:5]:
                        print(f'  {lane} fixture {i}: expected {want!r}, got {actual!r}')
                ok &= not (hand_bad or pruv_bad)
            if args.only in (None, 'perf'):
                subprocess.run([exe, 'perf', str(args.rounds)], check=True, timeout=120)
        except (RuntimeError, OSError, subprocess.SubprocessError) as exc:
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
            ok = False
    if ok and args.only in (None, 'mutants'):
        ok = mutants(tools, payload, expected)
    return int(not ok)


if __name__ == '__main__':
    sys.exit(main())
