"""Judge the LMAP-TJ port, run mutants, check function inventory, or measure smoke."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / '_wk' / 'run'
PIN = '03f76602a'
BACKENDS = ('rust', 'llvm')


def command(args, *, data=None, timeout=600):
    run = subprocess.run(list(map(str, args)), input=data, text=True,
                         capture_output=True, timeout=timeout)
    if run.returncode:
        raise RuntimeError(f'{args[0]} exited {run.returncode}\n{run.stdout}{run.stderr}')
    return run


def configure():
    spec = importlib.util.spec_from_file_location('bench_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(WORK)[0]


def build(g, backend, root=HERE / 'root.pruv', tag=None, count_allocs=False):
    out = WORK / (tag or backend)
    out.mkdir(parents=True, exist_ok=True)
    result = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(root.with_name('pruv.json'))])
    if result['rc']:
        raise ValueError(result['errors'] or result['stderr'])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs'])
                    .replace('@HAND@', str(HERE / 'hand/docomit.rs')))
    exe = out / 'runner'
    flags = []
    if backend == 'llvm':
        flags = ['--cfg', 'llvm', *g.llvm_lto.bench_link_args(
            g.CLANG, result['ll'], ROOT / 'pruvc/runtime.c', 'docomit', g.RUSTC)]
    if count_allocs:
        flags.extend(["--cfg", "count_allocs"])
    command([g.RUSTC, '-O', '--edition', '2021', main, '-o', exe, *flags])
    return exe


def hexstr(value):
    return value.encode().hex() or '_'


def wire(case):
    op, *args = case
    if op == 'number':
        fields = args[0]
    elif op in ('omit', 'cells'):
        heads, kept = args
        fields = [len(heads)]
        for row in heads:
            loc = row['loc']
            kind = loc['kind']
            fields.extend([row['n'], kind])
            if kind == 'page':
                fields.append(loc['page'])
            elif kind in ('block', 'lines'):
                fields.extend([loc['from'], loc['to']])
            elif kind == 'cells':
                fields.extend([hexstr(loc['sheet']), hexstr(loc['range'])])
        fields.extend(kept)
    elif op == 'range':
        pairs, sep = args
        fields = [hexstr(sep), len(pairs), *(n for pair in pairs for n in pair)]
    elif op == 'extent':
        fields = [*args[:-1], int(args[-1])]
    elif op == "label":
        loc = args[0]
        kind = loc["kind"]
        fields = [kind]
        if kind == "page":
            fields.append(loc["page"])
        elif kind in ("block", "lines"):
            fields.extend([loc["from"], loc["to"]])
        elif kind == "cells":
            fields.extend([hexstr(loc["sheet"]), hexstr(loc["range"])])
    elif op == "source":
        name, kind, origin, mode, sv, v, included, total, *ids = args
        fields = [hexstr(name), kind, origin, mode, hexstr(sv), hexstr(v), included, total, *map(int, ids)]
    elif op == "skipped":
        fields = [len(args[0]), *(v for name, reason, origin in args[0] for v in (hexstr(name), hexstr(reason), origin))]
    elif op == "trim":
        fields = [*args[:4], *map(int, args[4:])]
    elif op == "budget":
        chars, known, note = args
        fields = [chars, int(known) if type(known) is bool else None, int(isinstance(note, str))]
    elif op == "evidence":
        sources, items, cited, items_dropped, cited_dropped, *extra = args
        unknown = extra[0] if extra else []
        fields = [len(sources), *(value for n, ok in sources for value in (n, int(ok)))]
        for rows in (items, cited):
            fields += [len(rows), *(value for s, c, ok, scope in rows for value in (s, c, int(ok), scope))]
        fields += [len(unknown), *(hexstr(s) if isinstance(s, str) else '_' for s in unknown),
                   items_dropped, cited_dropped]
    elif op == "loc":
        loc = args[0]
        kind = loc.get("kind", "unknown")
        if kind == "page":
            numbers = [loc.get("page"), None, None, None]
        elif kind == "cells":
            numbers = [loc.get(k) for k in ("row1", "row2", "col1", "col2")]
        else:
            numbers = [loc.get("from"), loc.get("to"), None, None]
        fields = [kind, *numbers, int(isinstance(loc.get("sheet"), str)),
                  int(bool(loc.get("range", "").replace(chr(0), "")))]
    elif op == "strings":
        values, max, each = args
        slots = [(i, hexstr(value)) for i, value in enumerate(values) if isinstance(value, str)]
        fields = [max, each, len(slots), *(value for slot in slots for value in slot)]
    elif op == "split-surrogate":
        return wire(["text", *args])
    elif op == "text":
        fields = [hexstr(args[0]), args[1]]
    elif op == 'hex':
        fields = [hexstr(args[0])]
    else:
        fields = args
    return ' '.join([op, *('_' if x is None else str(x) for x in fields)]) + '\n'


def head(n, kind, **fields):
    return {'n': n, 'loc': {'kind': kind, **fields}}


def random_heads(rng, size):
    result = []
    for n in range(size):
        kind = rng.choice(['page', 'block', 'lines', 'cells', 'image'])
        start = rng.randrange(1, size + 2)
        if kind == 'page':
            row = head(n, kind, page=start // 2 + 1)
        elif kind in ('block', 'lines'):
            row = head(n, kind, **{'from': start, 'to': start + rng.randrange(10)})
        elif kind == 'cells':
            row = head(n, kind, sheet='시트', range=f'A{start}')
        else:
            row = head(n, kind)
        result.append(row)
    return result


def fixtures(seed, count):
    rng = random.Random(seed)
    heads = [head(1, 'page', page=7), head(2, 'page', page=7), head(3, 'page', page=2),
             head(4, 'page', page=9), head(5, 'page', page=9),
             head(6, 'block', **{'from': 1, 'to': 9}),
             head(7, 'block', **{'from': 3, 'to': 4}),
             head(8, 'block', **{'from': 10, 'to': 12}),
             head(9, 'lines', **{'from': 5, 'to': 7})]
    cases = [
        ['number', []], ['number', [7, 3, 2, 3, 8, 1]], ['number', [-1, -2, 0]],
        ['number', [9007199254740991, 9007199254740990]],
        ['omit', heads, [1, 4, 5]], ['omit', [], []],
        ['cells', [head(i, 'cells', sheet='시트', range=f'A{i}') for i in range(9)], [1, 3]],
        ['range', [[2, 4], [7, 7]], '~'], ['range', [[-5, -3], [0, 0]], '-'],
        ['extent', 2, 3, 4, 5, True], ['extent', 0, 3, 4, 5, True],
        ['extent', None, None, -4, 5, True], ['extent', None, None, None, 5, True],
        ['extent', None, None, None, 0, True], ['extent', 0, 0, 0, 0, False],
        ['int', None, 0], ['int', 0, 1], ['int', 1, 1], ['int', 9007199254740991, 0],
        ['int', 9007199254740992, 0], ['text', '\0한\0글', 1], ['text', '😀a', 2],
        ['text', 'abc', 0], ['hex', 'ab09' * 16], ['hex', 'a' * 63 + 'G'],
        ['hex', '0' * 63], ['hex', 'a' * 65],
    ]
    cases.extend([
        ["loc", {"kind": "lines", "from": 2, "to": 2}],
        ["loc", {"kind": "block", "from": 3, "to": 2}],
        ["loc", {"kind": "page", "page": 0}],
        ["loc", {"kind": "page", "page": 9007199254740992}],
        ["loc", {"kind": "image"}],
        ["loc", {"kind": "cells", "sheet": "", "range": "B2", "row1": 2, "row2": 2, "col1": 2, "col2": 2}],
        ["loc", {"kind": "cells", "sheet": "", "range": chr(0), "row1": 2, "row2": 2, "col1": 2, "col2": 2}],
        ["excerpt", "word " * 350, "word", {"kind": "lines", "from": 5, "to": 90}],
        ["excerpt", ("skip " * 200) + "\n주제 내용 내용", "주제 내용", {"kind": "image"}],
        ["excerpt", ("skip " * 200) + "\nfox jumps", "FOX jumps", {"kind": "lines", "from": 1, "to": 2}],
    ])
    cases.extend([
        ["evidence", [(1, False), (1, True), (1, True), (2, True)],
         [(1, 2, True, "current"), (1, 2, True, "current"), (3, 2, True, "current")],
         [(1, 3, True, "current"), (1, 2, True, "current"), (9, 1, True, "prior"),
          (9, 2, True, "invalid"), (9, 1, True, "prior")], 0, 0,
         ["S1-3", "S1-2", "S9-1", "S7-8", "S7-8", None, "S0-0", "S01-02", "S1-2\n", "S1234567-1", "S9-１"]],
        ["evidence", [(i, True) for i in range(1, 68)],
         [(1, i, True, "current") for i in range(1, 410)],
         [(1, i, True, "current") for i in range(1, 40)], 0, 0,
         ["S1-39", *(f"S8-{i}" for i in range(1, 35))]],
        ["evidence", [(1, True)], [], [(1, 1, True, "current")], 1, 2],
    ])
    cases.extend([
        ["strings", ["", None, "가", chr(0), "abc", "later"], 3, 2],
        ["strings", ["hi"] * 22, 20, 1], ["strings", ["hi"], 0, 2],
        ["split-surrogate", "ab😀", 3],
    ])
    cases.extend([
        ["skipped", [["name", "why", "request"], ["name", "", "project"], [chr(0), "why", "project"],
                      ["name", "why", "unknown"], *[["name", "why", "project"]] * 20]],
        ["skipped", []],
        ["budget", 0, False, ""], ["budget", 1, None, "note"], ["budget", 1, True, None],
        ["budget", -1, True, "note"], ["budget", 9007199254740992, False, "note"],
        ["trim", 65536, 9, 9, 9, False, False, False, False],
        ["trim", 65537, 9, 9, 9, False, False, False, False],
        ["trim", 65537, 3, 9, 9, False, False, False, False],
        ["trim", 65537, 0, 9, 9, False, False, False, False],
        ["trim", 65537, 0, 9, 9, True, False, False, False],
        ["trim", 65537, 0, 0, 9, True, False, False, False],
        ["trim", 65537, 0, 0, 9, True, True, False, False],
        ["trim", 65537, 0, 0, 9, True, True, True, False],
        ["trim", 65537, 0, 0, 9, True, True, True, True],
        ["trim", 65537, 0, 0, 0, True, True, True, True],
    ])
    cases.extend(["label", h["loc"]] for h in heads)
    cases.extend([["label", {"kind": "image"}], ["label", {"kind": "cells", "sheet": "시트", "range": "A1:B4"}]])
    for kind in ("pdf", "docx", "xlsx", "csv", "text", "image", "unknown", "BAD"):
        cases.append(["source", "이름", kind, "request", "search", "a" * 64, "0" * 64, 8, 2, True, False, False])
    cases.extend([
        ["source", "name", "pdf", "project", "full", "a" * 64, "1" * 64, 8, 9, False, True, True],
        ["source", "name", "pdf", "project", "full", "a" * 64, "1" * 64, 8, 9, False, True, False],
        ["source", chr(0), "pdf", "request", "full", "a" * 64, "1" * 64, 8, 9, True, False, False],
        ["source", "name", "pdf", "request", "full", "A" * 64, "1" * 64, 8, 9, True, False, False],
        ["source", "name", "pdf", "request", "bad", "a" * 64, "1" * 64, 8, 9, True, False, False],
        ["source", "name", "pdf", "request", "full", "a" * 64, "1" * 64, None, 9, True, False, False],
    ])
    for _ in range(count):
        vals = [rng.randrange(-20, 50) for _ in range(rng.randrange(40))]
        cases.append(['number', vals])
        hs = random_heads(rng, rng.randrange(45))
        kept = [h['n'] for h in hs if rng.randrange(2)]
        cases.extend([['omit', hs, kept], ['cells', hs, kept]])
        pairs = [(min(a, b), max(a, b)) for a, b in zip(vals[::2], vals[1::2])]
        cases.append(['range', pairs, rng.choice(['-', '~', '한', ''])])
        dims = [rng.choice([None, 0, -1, rng.randrange(1, 9)]) for _ in range(3)]
        cases.append(['extent', *dims, rng.randrange(3), bool(rng.randrange(2))])
        cases.append(['int', rng.choice([None, rng.randrange(-10, 10), 9007199254740992]), rng.randrange(-5, 5)])
        text = ''.join(rng.choices('ab\0한글é', k=rng.randrange(40)))
        cases.append(['text', text, rng.randrange(40)])
        cases.append(['hex', ''.join(rng.choices('ab09G', k=rng.choice([63, 64, 65])))])
        a, b = rng.sample(range(-2, 15), 2)
        cases.append(["loc", {"kind": rng.choice(["lines", "block", "unknown"]), "from": a, "to": b}])
        if len(cases) % 5 == 0:
            paragraph = " ".join(rng.choices(["fox", "점수", "9", "run", "effort", "\n"], k=280))
            cases.append(["excerpt", paragraph, rng.choice(["fox fox", "점수 run", "absent", "9"]), {"kind": "image"}])

    return cases


def oracle(cases, copy):
    infile = WORK / 'cases.jsonl'
    infile.write_text(''.join(json.dumps(case, ensure_ascii=False) + '\n' for case in cases))
    args = ["node", HERE / "judge.mjs", copy.resolve() if copy else "-", infile, PIN]
    expected = command(args).stdout.splitlines()
    packets = command([*args, "--pack"]).stdout.splitlines()
    if len(expected) != len(cases) or len(packets) != len(cases):
        raise RuntimeError("Node output count differs from fixture count")
    payload = "".join(packet + "\n" if case[0] == "excerpt" else wire(case)
                      for case, packet in zip(cases, packets))
    return expected, payload


def compare(exe, lane, payload, expected):
    actual = command([exe, lane], data=payload).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f'{lane}: expected {len(expected)} outputs, got {len(actual)}')
    return [(i, want, got) for i, (want, got) in enumerate(zip(expected, actual)) if want != got]


MUTANTS = {
    'no_adjacency': ('from == last.to + 1', 'from < last.to + 1'),
    'shrink_overlap': ('if last.to > to { last.to } else { to }', 'if last.to < to { last.to } else { to }'),
    'lose_partial': ('else if set_contains::<i64>(miss, page)', 'else if !set_contains::<i64>(miss, page)'),
    'drop_kept_page': ('if keep { let _seen:', 'if !keep { let _seen:'),
    'ignore_separator': ('string_push_str(move out, sep)', 'string_push_str(move out, "_")'),
    'zero_pages': ('return Extent::Pages(n);', 'return Extent::Pages(0);'),
    'keep_nul': ('if byte != 0 {', 'if true {'),
}


def structure():
    def entries(path, allocations):
        src = path.read_text()
        starts = list(re.finditer(r"^(pub )?fn (\w+)\(", src, re.M))
        result = {}
        for i, fn in enumerate(starts):
            end = starts[i + 1].start() if i + 1 < len(starts) else len(src)
            body = src[fn.end():end]
            result[fn[2]] = (bool(fn[1]), len(re.findall(r"\b(?:for|while) [^\n]+", body)),
                             len(re.findall(allocations, body)))
        return result

    hand = entries(HERE / "hand/docomit.rs", r"\b(?:Vec::(?:new|with_capacity)|String::new|HashSet::new|format!|vec!)")
    port = entries(HERE / "root.pruv", r"\b(?:vec_new|set_new|string_new)\b")
    differences = [name for name in dict.fromkeys([*hand, *port]) if hand.get(name) != port.get(name)]
    if list(hand) != list(port):
        differences.append("order")
    print(f"structure: {len(port)} functions, diff {len(differences)} (visibility, loops, allocation sites)")
    for name in differences:
        print(name, hand.get(name), port.get(name))
    return bool(differences)


def measured(exe, lane, calls, payload):
    with (tempfile.TemporaryFile(dir=WORK) as inp,
          tempfile.TemporaryFile(dir=WORK) as out,
          tempfile.TemporaryFile(dir=WORK) as err):
        inp.write(payload.encode())
        inp.seek(0)
        child = subprocess.Popen([exe, lane, str(calls)], stdin=inp, stdout=out, stderr=err)
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            err.seek(0)
            raise RuntimeError(err.read().decode())
        out.seek(0)
        elapsed, result = out.read().decode().splitlines()
        rss_bytes = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
        return int(elapsed), rss_bytes, result


def perf(g, rounds):
    rng = random.Random(109)
    heads = random_heads(rng, 2000)
    values = list(range(0, 20000, 2))
    rng.shuffle(values)
    cells = [
        ('omitted_parts/M', ['omit', heads, list(range(0, 2000, 2))], 120),
        ('number_ranges/M', ['number', values], 80),
        ('range_text/M', ['range', [(i, i + 1) for i in values[:2000]], '~'], 130),
        ("extent_of/tiny", ["extent", None, None, None, 5, True], 300000),
        ("normalize_loc/tiny", ["loc", {"kind": "lines", "from": 1, "to": 12}], 300000),
    ]
    for backend in BACKENDS:
        exe = build(g, backend)
        counter = build(g, backend, tag=backend + "_alloc", count_allocs=True)
        for name, case, calls in cells:
            stats = {'hand': [], 'port': []}
            for index in range(rounds):
                lanes = ('hand', 'port') if index % 2 == 0 else ('port', 'hand')
                results = {}
                for lane in lanes:
                    elapsed, rss, results[lane] = measured(exe, lane, calls, wire(case))
                    stats[lane].append((elapsed, rss))
                if results['hand'] != results['port']:
                    raise RuntimeError(f'{backend} {name}: different output')
            h, p = (list(map(statistics.median, zip(*stats[lane]))) for lane in ('hand', 'port'))
            counts = []
            for lane in ("hand", "port"):
                count, result = command([counter, lane, 1], data=wire(case)).stdout.splitlines()
                if result != results[lane]:
                    raise RuntimeError(f"{backend} {name}: allocation runner output differs")
                counts.append(int(count))
            print(f"rs/{backend} {name} time {p[0] / h[0]:.6f}x ({p[0]}/{h[0]} ns) "
                  f"RSS {p[1] / h[1]:.6f}x ({p[1]}/{h[1]} B) alloc {counts[1]}/{counts[0]}", flush=True)



def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=('cases', 'mutants', 'structure', 'perf'))
    ap.add_argument('--seed', type=int, default=42)
    ap.add_argument('--random', type=int, default=250)
    ap.add_argument('--rounds', type=int, default=9)
    ap.add_argument('--lair-copy', type=Path)
    args = ap.parse_args()
    failed = structure() if args.only in (None, 'structure') else 0
    if args.only == 'structure':
        return failed
    g = configure()
    if args.only in (None, 'cases', 'mutants'):
        cases = fixtures(args.seed, args.random)
        expected, payload = oracle(cases, args.lair_copy)
        if args.only in (None, 'cases'):
            for backend in BACKENDS:
                try:
                    exe = build(g, backend)
                    for lane in ('hand', 'port'):
                        diff = compare(exe, lane, payload, expected)
                        print(f'rs/{backend} {lane}: {len(cases)} cases, {len(diff)} unexplained differences', flush=True)
                        for sample in diff[:4]:
                            print(sample)
                        failed |= bool(diff)
                except (ValueError, RuntimeError) as exc:
                    print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
                    failed = 1
        if args.only in (None, 'mutants'):
            original = (HERE / 'root.pruv').read_text()
            killed = 0
            for name, (old, new) in MUTANTS.items():
                if original.count(old) != 1:
                    raise RuntimeError(f'mutant {name}: expected a unique edit')
                folder = WORK / "mutants" / name
                folder.mkdir(parents=True, exist_ok=True)
                path = folder / "root.pruv"
                path.write_text(original.replace(old, new))
                path.with_name("pruv.json").write_text((HERE / "pruv.json").read_text())
                try:
                    diff = compare(build(g, 'rust', path, name), 'port', payload, expected)
                except ValueError as exc:
                    print(f'{name}: rejected ({exc})')
                    continue
                print(f'{name}: {len(diff)} differences')
                killed += bool(diff)
            print(f'{killed}/{len(MUTANTS)} mutants killed by output differences')
            failed |= killed < 5
    if args.only in (None, 'perf'):
        perf(g, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())
