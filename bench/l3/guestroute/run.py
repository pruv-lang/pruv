"""LMAP-CL / LMAP-XY runner: generated channel cases (boundaries + random) judged by Node on the Lair source at dc75b4738
(src/desktop/guest-events.ts, the whole file, and src/shared/ipc-channels.ts line 397): the judge drives the Lair closure and a rebuilt host fed by the hand Rust
and Pruv routes with fake deps that log their calls, and compares the logs (LMAP-O form). Hand Rust and Pruv on
rs/rust and rs/llvm; the two constant tables via their count / at fns; mutants of root.pruv; a structure check; a perf
smoke cell for guest_event_route (M = 100 channels, L = 100,000 channels) against hand. Entries take `str` and return
usize / `Option<Route>` / bool / `String`, so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
GUEST_EVENTS = 'src/desktop/guest-events.ts'
IPC_CHANNELS = 'src/shared/ipc-channels.ts'
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {GUEST_EVENTS} and {IPC_CHANNELS} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/guestroute.rs'

# guest-events.ts at LAIR_COMMIT, asserted line by line (sha256 prefix of each of the 41 lines) and as a whole, so a
# different file cannot pass. In the judge copy line 3's import specifier gets the `.ts` extension Node ESM needs, and
# one line exporting the two constant sets is appended. Of ipc-channels.ts only line 397 is used (the whole file
# imports modules the judge does not need), asserted by line number and sha256 prefix.
SOURCE_HASH = 'a79399480fa542bb'
LINE_HASHES = (
               '5d25e2 5fcb11 535f1a e3b0c4 5f3666 e3b0c4 67ad41 e3b0c4 4452f6 0b74f8 ba0316 b78e67 9ab074 f1f1ca f2713a '
               '52156f b7f2fa cfdb33 4c28d9 8f2f4c d10b36 e3b0c4 c4fb1c 1a80f6 6bf074 f85b85 b8648d 32cf41 236c42 e05ed9 '
               '1dbf42 6178be ee65c3 02b467 e0e500 28d867 6792b8 373d48 1b28bf 5c0254 d10b36').split()
IPC_LINE, IPC_LINE_HASH = 397, '3d487f767b0ffea9'
SPECIFIER = ("'../shared/ipc-channels'", "'../shared/ipc-channels.ts'")
EXPORT_LINE = 'export { FORWARD_TO_WINDOW, REMOTE_LIBRARY_EVENTS };\n'
N_ARGS = 14  # judge.mjs ARGS


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    s = source_text(GUEST_EVENTS)
    lines = s.split('\n')
    assert lines[-1] == '' and len(lines) - 1 == len(LINE_HASHES), len(lines)
    for k, (line, h) in enumerate(zip(lines, LINE_HASHES)):
        assert hashlib.sha256(line.encode()).hexdigest()[:6] == h, f'line {k + 1} differs'
    assert hashlib.sha256(s.encode()).hexdigest()[:16] == SOURCE_HASH
    assert lines[2].count(SPECIFIER[0]) == 1
    lines[2] = lines[2].replace(*SPECIFIER)
    ipc = source_text(IPC_CHANNELS).split('\n')[IPC_LINE - 1]
    assert hashlib.sha256(ipc.encode()).hexdigest()[:16] == IPC_LINE_HASH, f'{IPC_CHANNELS} line {IPC_LINE} differs'
    for path, text in ((GUEST_EVENTS, '\n'.join(lines) + EXPORT_LINE), (IPC_CHANNELS, ipc + '\n')):
        (dst / path).parent.mkdir(parents=True, exist_ok=True)
        (dst / path).write_text(text)
    print(f'source: {len(LINE_HASHES)} lines of {GUEST_EVENTS} (each line and the whole) and {IPC_CHANNELS} line '
          f'{IPC_LINE} match {LAIR_COMMIT}')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


ROUTED = ['lair:attention', 'remote:attention-count', 'remote:speech-status', 'lair:app-command', 'remote:hello',
          'remote:permission', 'remote:devices-changed', 'remote:restarting', 'lair:browser-downloads-changed',
          'lair:browser-history-changed', 'lair:browser-bookmarks-changed', 'lair:changed', 'lair:error',
          'lair:draft-changed', 'lair:notes-changed', 'lair:boards-changed', 'lair:file-changed',
          'lair:workspace-changed', 'lair:coedit', 'lair:comments-changed', 'remote:theme-changed',
          'lair:browser-detected']
assert len(ROUTED) == 22
# other channels a host or a window uses, prefix-only, empty, odd bytes
OTHERS = ['', 'remote:', 'lair:', 'remote', 'lair', ':', 'lair:remote-event', 'remote:attention', 'lair:attention-count',
          'remote:app-command', 'lair:speech-status', 'lair:hello', 'lair:permission', 'remote:changed',
          'remote:browser-history-changed', 'lair:status', 'lair:browser-downloads', 'remote:app-command-reply',
          'internal:dictation', 'lair:changed\0', '\0', 'lair:파일-changed', '원격:hello', 'lair:changed😀', 'ℒair:changed',
          'remote:theme-read', 'remote:theme-transfer', 'lair:theme-changed', 'remote:browser-detected',
          'lair:browser-detect']
# fixed cases (LMAPWXWY-T1): every routed name with each control character, '"', '\\', U+2028, U+2029 and U+FEFF
# appended and prepended, those characters alone, and the empty channel. A lone surrogate cannot be a Rust str: host-side.
ODD_CHARS = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def near(r, s):
    """one byte changed / dropped / added, a case change, a space"""
    k = r.randint(0, 6)
    if not s:
        return r.choice('ax:')
    i = r.randrange(len(s))
    if k == 0:
        return s[:i] + s[i + 1:]
    if k == 1:
        return s[:i] + r.choice('aez-:') + s[i:]
    if k == 2:
        return s[:i] + chr(ord(s[i]) ^ 1) + s[i + 1:]
    if k == 3:
        return s.upper() if r.random() < 0.5 else s[:i] + s[i].upper() + s[i + 1:]
    if k == 4:
        return s + ' ' if r.random() < 0.5 else ' ' + s
    if k == 5:
        return s[:i]
    return s + r.choice(['s', '-changed', ':x', 'e'])


def gen_cases():
    r = random.Random(args.seed)
    chans = []
    for s in ROUTED + OTHERS:
        for a in range(N_ARGS):
            chans.append((s, a))
    for s in ROUTED:
        for _ in range(6):
            chans.append((near(r, s), r.randrange(N_ARGS)))
    for _ in range(args.random):
        x = r.random()
        if x < 0.4:
            s = r.choice(ROUTED)
        elif x < 0.8:
            s = near(r, r.choice(ROUTED))
        else:
            s = r.choice(OTHERS)
        chans.append((s, r.randrange(N_ARGS)))
    generated = len(chans)
    fixed = [''] + ODD_CHARS + [t for s in ROUTED for ch in ODD_CHARS for t in (s + ch, ch + s)]
    chans += [(s, k % N_ARGS) for k, s in enumerate(fixed)]
    print(f'cases: {generated} generated + {len(chans) - generated} fixed')
    return [(hx(s), a) for s, a in chans]


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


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
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def port_lines(exe, cases):
    (WORK / 'cases.txt').write_text(''.join(h + '\n' for h, _ in cases))
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    return got, None


def judge(cases, ports):
    (WORK / 'cases.json').write_text(json.dumps({'cases': [[h, a] for h, a in cases]}))
    (WORK / 'ports.txt').write_text('\n'.join(ports) + '\n')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(WORK / 'lair'), str(WORK / 'cases.json'),
                        str(WORK / 'ports.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    out = p.stdout.split('\n')[:-1]
    assert len(out) == len(cases) + 1 and out[-1].startswith('T '), len(out)
    return out[:-1], out[-1]


def diffs_of(cases, ports, judged, lanes=('hand', 'pruv')):
    diffs = []
    for (h, a), port, line in zip(cases, ports, judged):
        lair_log, hand_log, pruv_log, perm = line.split('\t')
        hr, hp, pr, pp = port.split(' ')
        got = {'hand': (hand_log, hp), 'pruv': (pruv_log, pp)}
        for lane in lanes:
            if got[lane] != (lair_log, perm):
                diffs.append((lane, h, a, lair_log[:120], perm, got[lane][0][:120], got[lane][1]))
    return diffs


def tables_ok(exe, expect):
    p = subprocess.run([str(exe), 'tables'], capture_output=True, text=True, timeout=60)
    want = expect[2:]
    bad = [line for line in p.stdout.splitlines() if line.split(' ', 1)[1] != want]
    return p.returncode == 0 and not bad


def run_cases(cases):
    lair_copy()
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        ports, err = port_lines(exe, cases)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        judged, tab = judge(cases, ports)
        routes = {}
        for line in ports:
            routes[line.split(' ')[0]] = routes.get(line.split(' ')[0], 0) + 1
        diffs = diffs_of(cases, ports, judged)
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        tok = tables_ok(exe, tab)
        print(f'rs/{backend}: {len(cases)} cases (hand route counts {dict(sorted(routes.items()))}), '
              f'{len(diffs)} unexplained differences {by}; tables (count / at vs the two Sets) '
              f'{"same" if tok else "DIFFER"}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs) or not tok
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('fw_entry', '"lair:coedit", "lair:comments-changed"\n  ];\n  let mut i',
     '"lair:coedit", "lair:comment-changed"\n  ];\n  let mut i'),
    ('fw_skip_last', '  while i < len(table)\n    invariant i <= len(table)\n    decreases len(table) - i\n  {\n    if string_eq(channel, table[i]) {\n      return true;\n    }\n    i = i + 1;\n  }\n  return false;\n}\n\n// REMOTE_LIBRARY_EVENTS.has',
     '  while i < 8 && i < len(table)\n    invariant i <= len(table)\n    decreases len(table) - i\n  {\n    if string_eq(channel, table[i]) {\n      return true;\n    }\n    i = i + 1;\n  }\n  return false;\n}\n\n// REMOTE_LIBRARY_EVENTS.has'),
    ('lib_entry', '"lair:browser-bookmarks-changed",\n    "lair:browser-detected"\n  ];\n  let mut i',
     '"lair:browser-bookmark-changed",\n    "lair:browser-detected"\n  ];\n  let mut i'),
    ('lib_detected_dropped', '"lair:browser-bookmarks-changed",\n    "lair:browser-detected"\n  ];\n  let mut i',
     '"lair:browser-bookmarks-changed",\n    "lair:browser-bookmarks-changed"\n  ];\n  let mut i'),
    ('remote_entry', '"remote:devices-changed", "remote:restarting"\n  ];\n  let mut i',
     '"remote:devices-changed", "remote:restarted"\n  ];\n  let mut i'),
    ('fw_at_entry', '"lair:coedit", "lair:comments-changed"\n  ];\n  return',
     '"lair:coedits", "lair:comments-changed"\n  ];\n  return'),
    ('fw_count', '  ensures result == 9\n{\n  return 9;', '  ensures result == 8\n{\n  return 8;'),
    ('lib_count', '  ensures result == 4\n{\n  return 4;', '  ensures result == 3\n{\n  return 3;'),
    ('route_attention', 'return Some(Route::Attention);', 'return Some(Route::AppCommand);'),
    ('route_count_name', '"remote:attention-count"', '"lair:attention-count"'),
    ('route_speech', 'return Some(Route::SpeechStatus);', 'return None;'),
    ('theme_line_dropped', '  if string_eq(channel, "remote:theme-changed") {\n    return Some(Route::ThemeChanged);\n  }\n', ''),
    ('theme_as_app_command', 'return Some(Route::ThemeChanged);', 'return Some(Route::AppCommand);'),
    ('route_lib_as_fw', '  if is_remote_library_event(channel) {\n    return Some(Route::RemoteLibraryEvent);',
     '  if is_remote_library_event(channel) {\n    return Some(Route::ForwardToWindow);'),
    ('route_remote_as_lib', '  if is_remote_event(channel) {\n    return Some(Route::RemoteEvent);',
     '  if is_remote_event(channel) {\n    return Some(Route::RemoteLibraryEvent);'),
    ('route_drop', '  }\n  return None;\n}', '  }\n  return Some(Route::ForwardToWindow);\n}'),
    ('perm_name', '  return string_eq(channel, "remote:permission");', '  return string_eq(channel, "remote:hello");'),
]


def run_mutants(cases):
    lair_copy()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    # the judged logs come from the Lair closure, the same for every mutant: judge once with the hand lane
    exe, err = build('rust', 'rs_rust')
    if err:
        raise RuntimeError(err)
    ports, _ = port_lines(exe, cases)
    judged, tab = judge(cases, ports)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            mports, rerr = port_lines(exe, cases)
            if rerr:
                status = 'detected (runner failed)'
            else:
                # the pruv lane of a mutant: rebuild the host logs from its routes
                mjudged, _ = judge(cases, mports)
                n = len(diffs_of(cases, mports, mjudged, lanes=('pruv',)))
                if not tables_ok(exe, tab):
                    n += 1
                status = f'detected ({n} cases)' if n else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke only, counted in REMEAS-2)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak B {j['peak_bytes']}/{h['peak_bytes']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?(?:fn|enum|struct) (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} items in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases = gen_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
