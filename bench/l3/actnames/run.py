"""LMAP-EB runner: generated cases (boundaries + random action names, args of every JS type and probe answers) judged
by Node on the Lair source at 38275d93, hand Rust and Pruv compared through the same host (harness.rs `host!`) on
rs/rust; rs/llvm refuses the root (bench/l3/lib/ordset keeps native String maps / sets in record fields: LMAPVALF-L1;
String map values themselves run on llvm since LG-MAP-L3), recorded as expected and kept off the gate; mutants of root.pruv; a smoke perf cell (target_names M/L, board_names L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '38275d93'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=30000, help='random cases')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/actnames.rs'

# The exact source lines judged, each piece asserted once against the file at LAIR_COMMIT: contracts.ts lines 478-480
# (RETIRED_ENGINE_LABELS, ENGINE_LABELS) and app-action-names.ts lines 6-89. The file's two import lines (1-4) are
# replaced by PRELUDE: `noteTitle` of ./store calls the judge's stub, ENGINE_LABELS is the copied line itself.
CONTRACTS = 'src/shared/contracts.ts'
NAMES = 'src/backend/app-action-names.ts'
PRELUDE = "const noteTitle = (body: string): string => (globalThis as any).__noteTitle(body);\ntype EngineId = string;\n"
CONTRACT_LINES = r'''export const RETIRED_ENGINE_LABELS: Record<RetiredEngineId, string> = { none: '' };
/** 은퇴 엔진 라벨도 들어 있어 은퇴 대화를 engineIdOf 로 읽은 값으로 찾아도 제품 이름이 나온다. */
export const ENGINE_LABELS: Record<EngineId, string> = { codex: 'Codex', claude: 'Claude', grok: 'Grok', agy: 'Antigravity', opencode: 'OpenCode', kiro: 'Kiro', qwen: 'Qwen Code', gemini: 'Gemini CLI', copilot: 'GitHub Copilot', cursor: 'Cursor', ...RETIRED_ENGINE_LABELS } as Record<EngineId, string>;'''
IMPORTS = r'''import { ENGINE_LABELS, type EngineId } from '../shared/contracts';
import { noteTitle } from './store';'''
# spec.ts: the port's rules. KD-1: ASCII trim. KD-2: only own keys of ENGINE_LABELS are labels.
ASCII_TRIM = "function asciiTrim(s: string): string { return s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, ''); }"
SPEC_EDITS = [('item.trim()', 'asciiTrim(item)', 1),
              ('ENGINE_LABELS[args.to as EngineId] ?? args.to',
               '(Object.hasOwn(ENGINE_LABELS, args.to) ? ENGINE_LABELS[args.to as EngineId] : args.to)', 1)]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (PRELUDE + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS + asciiTrim)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    contracts = source_text(CONTRACTS)
    names = source_text(NAMES)
    lines = names.split('\n')
    body = '\n'.join(lines[5:89])  # lines 6-89
    assert lines[2:4] == IMPORTS.split('\n'), 'imports moved'
    assert lines[5].startswith('export interface AppActionNameProbes') and lines[88] == '}' and not ''.join(lines[89:]).strip()
    for text, w in ((contracts, CONTRACT_LINES), (names, body)):
        assert text.count(w) == 1, w[:60]
    print(f'source: {CONTRACT_LINES.count(chr(10)) + 1} contracts.ts lines + {body.count(chr(10)) + 1} '
          f'app-action-names.ts lines match {LAIR_COMMIT} once each')
    s = PRELUDE + CONTRACT_LINES + '\n\n' + body + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + ASCII_TRIM + '\n')
    return dst


# ---------------------------------------------------------------- cases
ACTIONS = ['notes.note-save', 'notes.note-delete', 'request.schedule-link', 'request.set-session-project',
           'request.migrate-work-run', 'request.migrate-undo-run', 'request.import-summary-start',
           'request.import-summary-decide', 'request.mcp-login', 'request.secret-store', 'request.mcp-save',
           'request.transfer-pane-sets-inspect', 'request.transfer-pane-sets', 'boards.board-save-text',
           'boards.board-attach', 'boards.board-move', 'boards.', 'app.board-capture-screen', 'app.board-record',
           'app.board-add-image']
ODD_NAMES = ['', 'boards', 'boardsXmove', 'boards-x', 'Boards.board-attach', 'notes.note-save ', 'app.board-records',
             'request.mcp', 'request.transfer-pane-sets-inspectx', 'boards.board-save-textx', '보드.x', 'notes.note',
             'request.import-summary', 'app.board-add']
IDS = ['n1', 'n2', 'b1', 'b2', 'b3', '', ' ', 'x/y', '/lead', 'srv//z', 'paneSet:', 'paneSet:p1', 'paneset:p2',
       '__proto__', 'toString', '한글', 'id 7']
VALUES = ['Title', ' Title ', '', '   ', '\tTab\n', 'Title', '메모', '\u00a0nbsp\u00a0', 'A\u3000', 'x\u000by', '\v\f',
          'Board A', 'dup', 'dup ', ' dup', 'Codex', '\u2028z', 'a — b', 'a ', ' b\t', 'a']
ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor', 'none',
           'Codex', 'nope', '', 'codex ', 'ab', 'opencodex']
PROTO = ['toString', 'constructor', '__proto__', 'hasOwnProperty', 'valueOf']
KEYS = ['srv/a/b', '/x', 'srv', '', 'a//b', 'paneSet:x', '/', 'n1/', 'b1/x', '한글/키']
UNDEF = {'$undef': 1}


def any_value(r, pool, p_str=0.75):
    k = r.random()
    if k < p_str:
        return r.choice(pool)
    return r.choice([None, 5, 0, True, False, [], {}, ['n1'], {'id': 'n1'}])


def put(r, a, key, pool, p_absent=0.3, p_str=0.8):
    if r.random() >= p_absent:
        a[key] = any_value(r, pool, p_str)


def gen_list(r, n, pool):
    out = []
    for _ in range(n):
        k = r.random()
        out.append(r.choice(pool) if k < 0.8 else UNDEF if k < 0.85 else r.choice([None, 3, {}, []]))
    return out


def gen_args(r, name):
    a = {}
    put(r, a, 'id', IDS)
    if name == 'notes.note-save' and r.random() < 0.3:
        a['id'] = None
    put(r, a, 'body', VALUES)
    put(r, a, 'projectId', IDS, p_str=0.7)
    if r.random() < 0.7:
        rows = []
        for _ in range(r.choice([0, 1, 2, 3, 5, 12])):
            k = r.random()
            rows.append({'rowId': any_value(r, IDS)} if k < 0.75 else {} if k < 0.8 else r.choice([None, 'r1', 4, UNDEF]))
        a['rows'] = rows if r.random() < 0.9 else 'rows'
    put(r, a, 'runId', IDS)
    put(r, a, 'sessionId', IDS)
    if r.random() < 0.8:
        a['to'] = r.choice(PROTO) if r.random() < 0.04 else any_value(r, ENGINES, 0.9)
    put(r, a, 'key', KEYS)
    if r.random() < 0.7:
        k = r.random()
        a['server'] = {'id': any_value(r, IDS)} if k < 0.7 else r.choice([None, 'srv', [], {}, ['n1'], 7])
    if r.random() < 0.35:
        a['ids'] = gen_list(r, r.choice([0, 1, 2, 3, 19, 20, 21, 25]), IDS) if r.random() < 0.9 else 'ids'
    if r.random() < 0.6:
        ch = []
        for _ in range(r.choice([0, 1, 2, 3, 19, 20, 21, 25])):
            k = r.random()
            ch.append({'key': any_value(r, IDS + ['paneSet:' + x for x in IDS])} if k < 0.85 else r.choice([None, 'paneSet:z', UNDEF]))
        a['choices'] = ch if r.random() < 0.9 else 'choices'
    put(r, a, 'packageId', IDS)
    if r.random() < 0.8:
        a['direction'] = r.choice(['send', 'send', 'import', 'import', 'other', '', None, 1])
    for key in ('boardId', 'fromBoardId', 'toBoardId', 'cardId'):
        put(r, a, key, IDS, p_absent=0.4)
    if r.random() < 0.5:
        a['cardIds'] = gen_list(r, r.choice([0, 1, 2, 3, 19, 20, 21, 25]), IDS) if r.random() < 0.9 else 'cards'
    return a


def gen_map(r, pool=None):
    m = {}
    for k in IDS:
        if r.random() < 0.6:
            m[k] = r.choice(pool or VALUES)
    return m


def gen_ans(r):
    return {'note': gen_map(r), 'storeTitle': r.choice(VALUES), 'sched': gen_map(r),
            'proj': {k: {'name': r.choice(VALUES), 'path': r.choice(VALUES + ['/home/a/p', ''])} for k in IDS if r.random() < 0.6},
            'work': [r.choice(VALUES + ['/w/a', '/w/b']) for _ in range(r.choice([0, 1, 3, 9, 10, 11, 13]))],
            'undo': [r.choice(VALUES + ['u1', 'u2']) for _ in range(r.choice([0, 1, 3, 9, 10, 11, 13]))],
            'sess': gen_map(r), 'mcp': gen_map(r), 'pane': gen_map(r),
            'pkg': [r.choice(VALUES + ['set 1', 'set 2']) for _ in range(r.choice([0, 1, 3, 19, 20, 21, 23]))],
            'cards': [r.choice(IDS) for _ in range(r.choice([0, 0, 1, 2, 5]))], 'boards': gen_map(r)}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # boundaries: every name with a full, all-string args record and answers for every id
    full_ans = {'note': {k: 'note ' + k for k in IDS}, 'storeTitle': 'stored', 'sched': {k: ' sched ' for k in IDS},
                'proj': {k: {'name': 'P', 'path': '/p'} for k in IDS}, 'work': [f'/w/{i}' for i in range(11)],
                'undo': [f'u{i}' for i in range(11)], 'sess': {k: 'S' for k in IDS}, 'mcp': {k: '' for k in IDS},
                'pane': {k: 'pane ' + k for k in IDS}, 'pkg': [f'set {i}' for i in range(21)], 'cards': ['b3', 'b1', ''],
                'boards': {k: 'board ' + k for k in IDS}}
    for name in ACTIONS + ODD_NAMES:
        for direction in ('send', 'import', None):
            a = {'id': 'n1', 'body': 'b', 'projectId': '', 'rows': [{'rowId': 'r1'}, None, {'rowId': 3}], 'runId': 'r',
                 'sessionId': 's', 'to': 'none', 'key': 'srv/x', 'server': {'id': 'b2'}, 'packageId': 'pk',
                 'boardId': 'b1', 'fromBoardId': 'b1', 'toBoardId': 'b2', 'cardId': 'c1',
                 'cardIds': [f'c{i}' for i in range(21)], 'choices': [{'key': 'paneSet:'}, {'key': 'paneSet:p1'}]}
            if direction:
                a['direction'] = direction
            cases.append({'name': name, 'args': a, 'ans': full_ans})
            b = dict(a, id=None, choices=[], key='/srv', to='opencode', server=[])
            cases.append({'name': name, 'args': b, 'ans': full_ans})
    # KD-2: prototype keys as `to`
    for t in PROTO:
        cases.append({'name': 'request.import-summary-start', 'args': {'to': t}, 'ans': full_ans})
    for _ in range(args.random):
        name = r.choice(ACTIONS) if r.random() < 0.85 else r.choice(ODD_NAMES)
        cases.append({'name': name, 'args': gen_args(r, name), 'ans': gen_ans(r)})
    return cases


# ---------------------------------------------------------------- harness encoding: the host's read of `args`
def hx(s):
    return s.encode('utf-8').hex() or '-'


def texts(v):
    return ','.join(hx(x) for x in v) if v else '_'


def b(v):
    return '1' if v else '0'


def st(v):
    """text(..) input: the string, or "" for any non-string"""
    return v if isinstance(v, str) else ''


def is_obj(v):
    """`v !== null && typeof v === 'object'` (an array is an object; UNDEF is not)"""
    return isinstance(v, list) or (isinstance(v, dict) and v != UNDEF)


def field(v, key):
    """`(v as {key?: unknown} | null)?.key` as text"""
    return st(v.get(key)) if isinstance(v, dict) and v != UNDEF else ''


def mp(m):
    return f'{texts(list(m))} {texts(list(m.values()))}'


def harness_line(cs):
    a, s = cs['args'], cs['ans']
    idv = a.get('id', UNDEF)
    rows, ids, choices, card_ids = a.get('rows'), a.get('ids'), a.get('choices'), a.get('cardIds')
    d = a.get('direction')
    server = a.get('server')
    return ' '.join(str(x) for x in [
        hx(cs['name']), 1 if isinstance(idv, str) else 2 if idv is None else 0, hx(st(idv)),
        b(isinstance(a.get('body'), str)), hx(st(a.get('body'))),
        b(isinstance(a.get('projectId'), str)), hx(st(a.get('projectId'))),
        b(isinstance(rows, list)), texts([field(x, 'rowId') for x in rows] if isinstance(rows, list) else []),
        hx(st(a.get('runId'))), hx(st(a.get('sessionId'))), hx(st(a.get('to'))), hx(st(a.get('key'))),
        b(is_obj(server)), hx(field(server, 'id')),
        b(isinstance(ids, list)), texts([st(x) for x in ids] if isinstance(ids, list) else []),
        b(isinstance(choices, list)), texts([field(x, 'key') for x in choices] if isinstance(choices, list) else []),
        hx(st(a.get('packageId'))), 1 if d == 'send' else 2 if d == 'import' else 0,
        hx(st(a.get('boardId'))), hx(st(a.get('fromBoardId'))), hx(st(a.get('toBoardId'))), hx(st(a.get('cardId'))),
        b(isinstance(card_ids, list)), texts([st(x) for x in card_ids] if isinstance(card_ids, list) else []),
        mp(s['note']), hx(s['storeTitle']), mp(s['sched']),
        texts(list(s['proj'])), texts([p['name'] for p in s['proj'].values()]), texts([p['path'] for p in s['proj'].values()]),
        texts(s['work']), texts(s['undo']), mp(s['sess']), mp(s['mcp']), mp(s['pane']), texts(s['pkg']),
        texts(s['cards']), mp(s['boards'])])


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'actnames', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_of(ts, want):
    return 'KD-2' if ts == 'THROW' else 'KD-1'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            k = kd_of(ts, want)
            kd[k] = kd.get(k, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def kind_of(name):
    return name if name in ACTIONS else 'other'


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            if backend == 'llvm' and code == 'unsupported_type' and 'OrdSet has owned collection fields' in str(err):
                print(f'rs/llvm: refused as expected (codegen/{code}: {err[0]["message"]}, {err[0].get("file")}:'
                      f'{err[0].get("line")}); String map / set record fields (bench/l3/lib/ordset): LMAPVALF-L1 row, cells off the gate')
                continue
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for lane, cs, _, _ in diffs:
            k = f"{lane}:{kind_of(cs['name'])}"
            by[k] = by.get(k, 0) + 1
        hit = sum(1 for e in expect if e.split('\t')[0].split('|')[0] != '_')
        print(f'rs/{backend}: {len(cases)} cases ({hit} with names), {len(diffs)} unexplained differences {by}; '
              f'judged by spec (KD-1 Unicode trim, KD-2 prototype key as engine): {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:700], '\n    want', want[:300], '\n    got ', got[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('work_10', 'ensures result == 10\n{\n  return 10;', 'ensures result == 10\n{\n  return 9;'),
    ('card_20', 'ensures result == 20\n{\n  return 20;', 'ensures result == 20\n{\n  return 21;'),
    ('text_ge', 'return len(t) > 0;', 'return len(t) >= 0;'),
    ('boards_len', 'let mut boards: bool = len(name) >= 7;', 'let mut boards: bool = len(name) >= 8;'),
    ('boards_prefix6', 'while boards && i < 7', 'while boards && i < 6'),
    ('pane_byte4', 'if i == 4 { return b == 83; }', 'if i == 4 { return b == 115; }'),
    ('engine_none', 'if string_eq(raw, "none") { return 10; }', 'if string_eq(raw, "none") { return -1; }'),
    ('engine_fallback', 'return string_from(raw);', 'return string_new();'),
    ('project_dash', 'out = string_push_str(move out, " — ");', 'out = string_push_str(move out, " - ");'),
    ('board_from', 'if text(from) { let b: bool = add_id(inout s, from); }', 'if text(from) { let b: bool = add_id(inout s, to); }'),
    ('board_none', 'None => { out = vec_push::<String>(move out, string_new()); }', 'None => { }'),
    # `hi > lo + 1` is equivalent (item[lo] is not a space after the first loop), so the end trim is switched off instead
    ('trim_end_off', 'while hi > lo && is_space(item[hi - 1])', 'while hi > lo && is_space(item[hi - 1]) && hi > len(item)'),
    ('keep_empty', 'if hi > lo && is_char_boundary(item, lo)', 'if hi >= lo && is_char_boundary(item, lo)'),
    ('always_empty', 'let added: bool = add_trimmed(inout s, vec_get::<String>(names, i));', 'let added: bool = false;'),
]

VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: no perf cell (root refused: {str(err)[:160]})')
            failed |= backend != 'llvm'
            continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<13} {n:<2} calls {j['calls']:<7} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
                failed |= j['check'] != h['check']
    return failed


def check_structure():
    """the pub fn names of root.pruv and the hand, in file order (same entries, same order)"""
    pat = re.compile(r'^pub fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} pub fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
