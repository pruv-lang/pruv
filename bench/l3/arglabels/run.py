"""LMAP-CV runner: generated cases (every table name, near misses, inherited Object keys, every engine x tool, host
suffix and copy-key boundaries, random) judged by Node on the Lair source at fc7754176 (src/backend/app-action-arg-labels.ts,
src/backend/app-tool-names.ts and src/desktop/targets/storage-copy-keys.ts, whole), hand Rust and Pruv compared on
rs/rust and rs/llvm (every case runs on both); mutants of root.pruv; a structure check; a perf smoke against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
from statistics import median
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'fc7754176'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells: M (10,000 lookups, 32-byte keys), L (1,000,000, 4,096-byte)')
ap.add_argument('--lair-copy', help='a folder holding the three source files at LAIR_COMMIT, same relative paths '
                '(lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()
if args.rounds < 1 or any(cell not in {'M', 'L'} for cell in args.cells.split(',')):
    ap.error('use positive rounds and perf cells M,L')

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/arglabels.rs'

# ---------------------------------------------------------------- the lair copy
AL, TN, SC = 'src/backend/app-action-arg-labels.ts', 'src/backend/app-tool-names.ts', 'src/desktop/targets/storage-copy-keys.ts'
# Whole files: line count and SHA-256 including the final newline.
WHOLE = [
    (AL, 60, '8f3dd466d81904d1a57250e23bd1d62fc3b610a923fa70c951b773cc31626833'),
    (TN, 16, '16842b52d39b1b2715878aef4f783a0e9565b228011c19730465b2a2c424e163'),
    (SC, 23, '53328dfb8f4a35af9c73d02a8639182381b5c1f95b8c39f3831cefa30cdebe4a'),
]
# appended to the arg-labels copy only: its tables are module-private
AL_EXPORT = 'export { LABEL, ARG, REUSED, OWN, ARG_LABEL_KEYS };\n'


def source_bytes(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_bytes()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    for path, n, sha in WHOLE:
        source = source_bytes(path)
        count = source.count(b'\n')
        digest = hashlib.sha256(source).hexdigest()
        if count != n or not source.endswith(b'\n') or digest != sha:
            raise ValueError(f'{path}: expected {n} lines and {sha}, got {count} lines and {digest}')
        (dst / Path(path).name).write_bytes(source + (AL_EXPORT.encode() if path == AL else b''))
    print(f'source: {LAIR_COMMIT} ' + '; '.join(f'{p} {n} lines (sha256 {s})' for p, n, s in WHOLE))
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def tables():
    """the label names read back from the hand (REUSED, then OWN); the judge checks every Lair key is among them"""
    t = HAND.read_text()
    blocks = re.findall(r'let (?:reused|own): \[&str; \d+\] = \[(.*?)\];', t, re.S)
    reused, own = (re.findall(r'"([^"]*)"', b) for b in blocks)
    assert (len(reused), len(own)) == (11, 326)
    return reused, own


def near(s, r):
    """one byte off: each position flipped / dropped; added at the ends; case flips; prefixes"""
    out = []
    for i in range(len(s)):
        out.append(s[:i] + chr(ord(s[i]) ^ 1) + s[i + 1:])
        out.append(s[:i] + s[i + 1:])
    out += [s + 'x', 'x' + s, s + ' ', ' ' + s, s + '\0', s.upper(), s.lower(), s[:1].upper() + s[1:], s + 'é', s + 's']
    out += [s[:k] for k in range(1, len(s))]
    i = r.randrange(len(s) + 1)
    out.append(s[:i] + r.choice('-:.az') + s[i:])
    return out


INHERITED = ['toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
             'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupGetter__', 'length', 'prototype']
ODD = ['', ' ', 'wireWork.appActionCard.arg.', 'wireWork.appActionCard.label.conversation', 'conversation', 'turn',
       '😀', 'é', '한글', 'sessionId\0', 'x' * 21, 'a' * 64]
FIXED_LABELS = ('watch', 'sampleId', 'templateId', 'eventKey', 'schedule')
DEVICE = ['lair-next.read-aloud.v1', 'lair-next.dictation-anywhere.v1']
HOSTS = ['', 'h', 'h1', 'abc', 'host-1', 'h7f3c2a9e', 'é', '한글호스트', '😀', '@', '@@', 'a@b', ' ', 'x' * 40]


def key_cases(r, host):
    """keys around host: exact suffix, one byte off in host / '@', key == suffix, key == host, shorter, device keys"""
    suf = '@' + host
    ks = [suf, host, '', '@', 'k' + suf, 'lair-next.x' + suf, 'k@' + host + 'x', 'k' + host, 'k#' + host,
          'k' + suf + suf, suf[1:] if host else 'k', suf[:-1] if host else 'k@', *DEVICE, DEVICE[0] + suf,
          DEVICE[0][:-1], DEVICE[1] + 'x', 'x' + DEVICE[0]]
    if host:
        i = r.randrange(len(host))
        ks.append('k@' + host[:i] + chr(ord(host[i]) ^ 1) + host[i + 1:])
        ks.append('k@' + host[1:])
    return ks


def gen_cases():
    r = random.Random(args.seed)
    reused, own = tables()
    names = reused + own + INHERITED + ODD
    for s in reused + own:
        names += near(s, r)
    cases = [{'p': 'C'}]
    cases += [{'p': 'A', 'name': hx(name), 'repin': name} for name in FIXED_LABELS]
    cases += [{'p': 'A', 'name': hx(n)} for n in names]
    cases += [{'p': 'T', 'engine': e, 'tool': t} for e in range(-1, 10) for t in range(3)]
    cases += [{'p': 'S', 'name': hx(h)} for h in HOSTS]
    for h in HOSTS:
        cases += [{'p': 'K', 'key': hx(k), 'name': hx(h)} for k in key_cases(r, h)]
    fixed_count = len(cases)
    alpha = 'abcdefghijklmnopqrstuvwxyz-.@_0' + 'AZé😀'
    pool = reused + own + INHERITED
    for _ in range(args.random):
        k = r.random()
        if k < 0.35:
            n = r.choice(pool)
            if r.random() < 0.6:
                n = r.choice(near(n, r))
            cases.append({'p': 'A', 'name': hx(n)})
        elif k < 0.45:
            n = ''.join(r.choice(alpha) for _ in range(r.randint(0, 24)))
            cases.append({'p': 'A' if r.random() < 0.5 else 'S', 'name': hx(n)})
        elif k < 0.5:
            cases.append({'p': 'T', 'engine': r.randint(-1, 9), 'tool': r.randint(0, 2)})
        else:
            h = r.choice(HOSTS) if r.random() < 0.3 else ''.join(r.choice(alpha) for _ in range(r.randint(0, 12)))
            if r.random() < 0.5:
                key = ''.join(r.choice(alpha) for _ in range(r.randint(0, 30))) + r.choice(['@', '', '@@', '.']) + h
            else:
                key = r.choice(key_cases(r, h))
                if r.random() < 0.3 and key:
                    i = r.randrange(len(key))
                    key = key[:i] + r.choice(alpha) + key[i + 1:]
            cases.append({'p': 'K', 'key': hx(key), 'name': hx(h)})
    for cs in cases[:fixed_count]:
        cs['fixed'] = True
    return cases


def harness_line(cs):
    p = cs['p']
    return {'C': lambda: 'C', 'A': lambda: f"A {cs['name']}", 'T': lambda: f"T {cs['engine']} {cs['tool']}",
            'S': lambda: f"S {cs['name']}", 'K': lambda: f"K {cs['key']} {cs['name']}"}[p]()


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'arglabels', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = p.stdout.split('\n')[:-1]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    by_p, fixed, hits = {}, {}, {}
    for cs, row in zip(cases, rows):
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
        if cs.get('fixed'):
            fixed[cs['p']] = fixed.get(cs['p'], 0) + 1
        if cs['p'] in 'AK':
            key = cs['p'] + (row[0] if cs['p'] == 'A' else row)
            hits[key] = hits.get(key, 0) + 1
    print(f'judge: {len(cases)} cases {by_p}; results {dict(sorted(hits.items()))}')
    print(f'fixed: {sum(fixed.values())} {fixed}; explicit re-pin A cases: {", ".join(FIXED_LABELS)}')
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row:
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, harness_line(cs)[:100], 'want', row[:100], 'got', got[:100])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('label_text', 'string_from("wireWork.appActionCard.label.")', 'string_from("wireWork.appActionCard.labels")'),
    ('own_325', 'ensures result == 326\n{\n  return 326;', 'ensures result == 325\n{\n  return 325;'),
    ('restore_watch', 'let own: [str; 326] = [', 'let own: [str; 327] = ["watch",'),
    ('reused_to_entry', '"version", "version", "noteId"', '"version", "versionId", "noteId"'),
    ('own_first', 'if string_eq(name, reused[i]) {', 'if string_eq(name, reused[i]) && false {'),
    ('own_skip_last', 'while j < len(own)\n', 'while j < usize(len(own)) - 1\n'),
    ('own_prefix', 'out = string_push_str(move out, "wireWork.appActionCard.arg.");',
     'out = string_push_str(move out, "wireWork.appActionCard.args");'),
    ('grok_prefix', 'Some(EngineId::Grok) => "lair_app__",', 'Some(EngineId::Grok) => "lair_app_",'),
    ('engine_codex', 'Some(EngineId::Claude) => "mcp__lair_app__",', 'Some(EngineId::Codex) => "mcp__lair_app__",'),
    ('tail_no_at', '    if k[at] == 64 {', '    if k[at] == 64 || true {'),
    ('tail_short', 'while i < len(h) && k[at + 1 + i]', 'while i < usize(len(h)) - 1 && k[at + 1 + i]'),
    ('device_skip', 'while j < len(table)\n', 'while j < usize(len(table)) - 1\n'),
    ('suffix_char', 'out = string_push_char(move out, u8(64));', 'out = string_push_char(move out, u8(35));'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            diagnostics = err if isinstance(err, list) else []
            if name == 'restore_watch' or not any(
                d.get('stage') == 'verify' and d.get('code') == 'ensures'
                for d in diagnostics if isinstance(d, dict)
            ):
                raise RuntimeError(f'{name}: uncounted compiler failure: {err}')
            status = 'rejected (ensures)'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            if rerr:
                raise RuntimeError(f'{name}: uncounted runner failure: {rerr}')
            status = f'detected ({len(res)} cases)' if res else 'SURVIVED'
            if name == 'restore_watch':
                if not any(cs.get('repin') == 'watch' and want == 'N' and got.startswith('S')
                           for _, cs, want, got in res):
                    raise RuntimeError('restore_watch did not fail the fixed watch miss')
                if any(cs['p'] == 'C' for _, cs, _, _ in res):
                    raise RuntimeError('restore_watch changed the reported count')
                status += ' (fixed watch miss, C unchanged)'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def memory(exe, cell, names, lane):
    """One lookup round in an isolated child; peak RSS includes input preparation."""
    with subprocess.Popen([str(exe), 'perf', '1', cell, str(names), lane],
                          stdout=subprocess.PIPE, text=True) as p:
        out = p.stdout.read()
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
        if p.returncode:
            raise RuntimeError(f'memory check failed: {cell} {lane}, exit {p.returncode}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    reused, own = tables()
    names = WORK / 'names.txt'
    names.write_text('\n'.join(hx(n) for n in reused + own) + '\n')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            raise RuntimeError(f'rs/{backend}: compile/verify failed: {err}')
        for cell in args.cells.split(','):
            command = [str(exe), 'perf', str(args.rounds), cell, str(names)]
            p = subprocess.run(command, capture_output=True, text=True, check=True, timeout=1800)
            rows = {row['lane']: row for row in map(json.loads, p.stdout.splitlines())}
            for name in ('label', 'copy'):
                hand, pruv = (rows[f'{name}_{lane}'] for lane in ('hand', 'pruv'))
                samples = {'hand': [], 'pruv': []}
                checks = {hand['check'], pruv['check']}
                for r in range(args.rounds):
                    for lane in (('hand', 'pruv') if r % 2 == 0 else ('pruv', 'hand')):
                        sample = memory(exe, cell, names, f'{name}_{lane}')
                        checks.add(sample['check'])
                        samples[lane].append(sample)
                if len(checks) != 1:
                    raise RuntimeError(f'checksum mismatch: rs/{backend} {name} {cell}')
                hm, pm = ({key: median(row[key] for row in samples[lane])
                           for key in ('allocs', 'peak_heap', 'rss_kb')} for lane in ('hand', 'pruv'))
                ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
                print(f"rs/{backend} {name} {cell}: {args.rounds} alternating rounds; "
                      f"time {pruv['median_ns']}/{hand['median_ns']} ns ({ratio:.4f}x), "
                      f"allocs {pm['allocs']}/{hm['allocs']}, peak {pm['peak_heap']}/{hm['peak_heap']} B, "
                      f"max RSS {pm['rss_kb']}/{hm['rss_kb']} KiB (Pruv/hand)", flush=True)


def check_structure():
    """Check the function inventory. See README for the body comparison."""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'function inventory: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {[(a, b) for a, b in zip(pv, hd) if a != b][:5]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if not failed and args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
