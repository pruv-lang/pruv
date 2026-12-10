"""LMAP-DF runner (LMAP-AAF): generated cases (boundaries + random + fixed) judged by Node on the pinned Lair source,
hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; structure check
against the hand; perf cells (M/L) against hand.
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
The Lair checkout is $LAIR_REPO (default ~/Projects/lair)."""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='10000,1000000', help='perf cells: calls per round (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the five src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/threadslot.rs'

# The judged lines of LAIR_COMMIT in lair.ts order: (file, first line, last line, sha256 of the lines joined by '\n').
# lair.ts is cut from the pinned files by number after the hash check, so a different file cannot pass. A str entry is
# glue, not Lair source: the engine-text.ts table around the two `names` lines holds a thousand lines of other texts,
# and wire / wireKo build the screen text; the stubs keep the key and params as given so the judge reads which key
# modeBlockTitle picked and what it passed. Types sit in type positions only and are stripped by Node.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
TEXT = 'src/shared/engine-text.ts'
RECORDS = 'src/logic/records.ts'
NAMES = 'src/backend/engine-names.ts'
RANGES = [
    (CONTRACTS, 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),  # ENGINE_IDS
    (CONTRACTS, 469, 469, '0cc85816e4bbc7ae4454ea5bbb25c3a6b592aed86460c79923eb35df013ad804'),  # RETIRED_ENGINE_IDS
    (CONTRACTS, 472, 472, '37f691db6154961938987fe8bc31ea404a49689639da63e460ae4c28ba355fad'),  # RETIRED_ENGINE_LABELS
    (CONTRACTS, 474, 474, '7b25b2415cab38bec70eef3370b2c058a303eb2e954b02fdb4214fa229ab0af0'),  # ENGINE_LABELS
    (CONTRACTS, 476, 476, 'de83a057ecf455a642a32e50f452e3b5eb83ac0efe4aa2df0944c3b6a5220466'),  # LAIR_ORIGIN
    (ENGINES, 4, 6, '6fdc3be5733cd8d8d3d482db1f70ed9dd6789bf7af481fc46c1649d8c78c8d32'),        # isRetiredEngine
    (TEXT, 54, 58, 'ab124fbaf9700f262112d4bd3afe404ad7841c0fef914976a4e047dfab89c4a9'),         # engineText
    'const MODE_NAMES_KO = {}, MODE_NAMES_EN = {};\nexport const ENGINE_TEXT = { names: {',
    (TEXT, 1368, 1369, '96548e3310901a6d215d4d1f7853b93a87b2d5ac9692a0ed468bb8c259dcc5dc'),     # names.ko / names.en
    '} };\nconst wire = (key, params) => ({ key, params });\nconst wireKo = w => w.key;',
    (RECORDS, 4, 4, '57a863a70333718bd7e0ae6731914eb1ee2124e34445d9ce35dc23ec800b3d25'),        # copiedTurn
    (RECORDS, 7, 9, '6e1a8fd6d8a1f3e239653e5c283b713116485e728a41b1da9574ec308513be25'),        # threadSlot
    (RECORDS, 15, 17, '2662414fdd5864681096d3583eb9ec2f8ecb0bf32bc74ff383e3ae4a3539a13c'),      # summarizesThread
    (NAMES, 10, 40, 'b6e5d190f23c6c2d8adb714fce64251708aa060e27bd3d401423f7400bb17f63'),        # keys .. originLabel
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the judged ranges as of LAIR_COMMIT plus the glue (no spec.ts: the port has no known difference)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, parts, lines_n, pieces = {}, [], 0, 0
    for r in RANGES:
        if isinstance(r, str):
            parts.append(r)
            continue
        path, first, last, want = r
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        block = '\n'.join(texts[path][first - 1:last])
        got = hashlib.sha256(block.encode()).hexdigest()
        assert got == want, (path, first, last, got)
        parts.append(block)
        lines_n += last - first + 1
        pieces += 1
    print(f'source: {lines_n} lines in {pieces} ranges match {LAIR_COMMIT} by number + sha256 '
          f'(+ {len(RANGES) - pieces} glue)')
    (dst / 'lair.ts').write_text('\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']


def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


# turn fields (judge.mjs FIELD): a absent, u undefined, n null, e '', s a text, 0, 1, o an object, f false, t true
FIELDS = ['a', 'u', 'n', 'e', 's', '0', '1', 'o', 'f', 't']
TRUTHY = {'s', '1', 'o', 't'}
# accounts: None (undefined), '', default-style ids, ':' inside, spaces, non-ASCII, a long one
ACCOUNTS = [None, '', 'acc_0b5c1d0c4a557dc4', 'default', 'work', ':', 'a:b', ' ', '0', '계정', 'é', 'x' * 300]
# origin ids: every engine id, 'lair', the RetiredEngineId placeholder 'none', '', near misses, non-ASCII, long
O_IDS = ENGINE_IDS + ['lair', 'none', '', 'Lair', 'LAIR', 'lair ', ' lair', 'lai', 'lairs', 'Codex', 'CLAUDE', 'ag',
                      'agyy', 'codex ', 'cursor-agent', 'claude-code', 'gemini-cli', 'opencod', 'copilot\t', 'kiro\x00',
                      '코덱스', '운영 Lair', 'Antigravity', 'Lair (production)', 'undefined', 'null', '0', 'x' * 9, 'q']
R_NAMES = ['', 'Gemini CLI', 'Codex', '코덱스', 'a b', ' (retired)', '(지원 끝)', 'x' * 200]
ALPHA = 'abcdeilorxyz:_- 가é0'


def r_text(r, n_max=12):
    return ''.join(r.choice(ALPHA) for _ in range(r.randint(0, n_max)))


def t_case(a, b):
    return {'p': 'T', 'copiedFrom': a, 'imported': b}


def s_case(engine, account):
    return {'p': 'S', 'engine': engine, 'account': '~' if account is None else hd(account)}


def m_case(mode, tool, kind):
    return {'p': 'M', 'mode': mode, 'tool': '~' if tool is None else hd(tool), 'kind': kind}


TOOLS = [None, '', 'shell', 'apply_patch', 'mcp__x__y', ' ', '도구', '<b>']


def pins():
    out = [{'p': 'C'}]
    out += [t_case(a, b) for a in FIELDS for b in FIELDS]
    out += [s_case(e, a) for e in range(10) for a in ACCOUNTS]
    out += [{'p': 'Z', 'engine': e} for e in range(10)]
    out += [m_case(md, t, k) for md in (0, 1) for t in TOOLS for k in range(-1, 6)]
    out += [{'p': 'O', 'language': lg, 'id': hd(i)} for lg in (0, 1) for i in O_IDS]
    out += [{'p': 'R', 'language': lg, 'name': hd(nm)} for lg in (0, 1) for nm in R_NAMES]
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = pins()
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append(t_case(r.choice(FIELDS), r.choice(FIELDS)))
        elif k < 0.35:
            cases.append(s_case(r.randrange(10), r.choice(ACCOUNTS + [r_text(r)] * 4)))
        elif k < 0.4:
            cases.append({'p': 'Z', 'engine': r.randrange(10)})
        elif k < 0.6:
            cases.append(m_case(r.randrange(2), r.choice(TOOLS + [r_text(r)] * 2), r.randrange(-1, 6)))
        elif k < 0.9:
            i = r.choice(O_IDS + [r_text(r)] * 6)
            if r.random() < 0.2 and i:
                a = r.randrange(len(i))
                i = i[a:r.randint(a + 1, len(i))]
            cases.append({'p': 'O', 'language': r.randrange(2), 'id': hd(i)})
        else:
            cases.append({'p': 'R', 'language': r.randrange(2), 'name': hd(r.choice(R_NAMES + [r_text(r)] * 3))})
    return cases


# ---------------------------------------------------------------- fixed cases (GAPS LMAPWXWY-T1): inputs the random
# generator does not make. Counted apart from the boundary + random cases above.
def fixed_cases():
    out = []
    for b in range(32):
        ch = chr(b)
        for t in (ch + 'ab', 'a' + ch + 'b', 'ab' + ch):
            out.append(s_case(b % 10, t))
            out.append(m_case(b % 2, t, b % 7 - 1))
            out.append({'p': 'O', 'language': b % 2, 'id': hd(t)})
            out.append({'p': 'R', 'language': b % 2, 'name': hd(t)})
        # one control byte next to a real id
        for t in (ch + 'lair', 'lair' + ch, ch + 'agy', 'agy' + ch):
            out.append({'p': 'O', 'language': b % 2, 'id': hd(t)})
    # Some("") account and tool
    out += [s_case(e, '') for e in range(10)]
    out += [m_case(md, '', k) for md in (0, 1) for k in range(-1, 6)]
    # ids that differ only by case, the placeholder, the empty id, every engine id with a trailing space
    ids = ['Claude', 'LAIR', 'Lair', 'none', ''] + [e + ' ' for e in ENGINE_IDS]
    out += [{'p': 'O', 'language': lg, 'id': hd(i)} for lg in (0, 1) for i in ids]
    out += [{'p': 'R', 'language': lg, 'name': hd(n)} for lg in (0, 1) for n in ('none', '', 'lair')]
    # every mode x every kind (or none) x absent / empty / non-empty tool
    out += [m_case(md, t, k) for md in (0, 1) for k in range(-1, 6) for t in (None, '', 'shell')]
    return out


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'T':
        # the host reads the truthiness of each `unknown` field
        return f"T {int(cs['copiedFrom'] in TRUTHY)} {int(cs['imported'] in TRUTHY)}"
    if p == 'S':
        return f"S {cs['engine']} {cs['account']}"
    if p == 'Z':
        return f"Z {cs['engine']}"
    if p == 'M':
        return f"M {cs['mode']} {cs['tool']} {cs['kind']}"
    if p == 'O':
        return f"O {cs['language']} {cs['id']}"
    if p == 'R':
        return f"R {cs['language']} {cs['name']}"
    raise ValueError(p)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn utf8(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'threadslot', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    base, fixed = gen_cases(), fixed_cases()
    cases = base + fixed
    print(f'cases: {len(base)} boundary + random, {len(fixed)} fixed')
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('id_name', 'Engine::Cursor => { return "cursor"; }', 'Engine::Cursor => { return "cursr"; }'),
    ('label_table', 'Engine::Cursor => { return "Cursor"; }', 'Engine::Cursor => { return "Cursor "; }'),
    ('origin_table', 'if string_eq(id, "cursor") {', 'if string_eq(id, "cursr") {'),
    ('slot_colon', 's = string_push_char(move s, 58);', 's = string_push_char(move s, 59);'),
    ('slot_empty', 'if len(a) > 0 {\n        s = string_push_char', 'if len(a) >= 0 {\n        s = string_push_char'),
    ('claude_code', 'Engine::Claude => { return true; }', 'Engine::Codex => { return true; }'),
    ('copied_or', 'return has_copied_from || has_imported;', 'return has_copied_from && has_imported;'),
    ('keys_per_mode', 'Some(BlockKind::McpTool) => { return ModeBlockKey::PlanMcpTool; }', 'Some(BlockKind::McpTool) => { return ModeBlockKey::ResearchMcpTool; }'),
    ('key_table', '{ return "wireWork.activity.modeBlocked.plan.fileChange"; }', '{ return "wireWork.activity.modeBlocked.plan.commandRun"; }'),
    ('kind_plus_one', 'Some(BlockKind::FileChange) => { return ModeBlockKey::ResearchFileChange; }', 'Some(BlockKind::FileChange) => { return ModeBlockKey::ResearchCommandRun; }'),
    ('tool_empty', 'if len(t) > 0 {\n        picked = None;', 'if len(t) >= 0 {\n        picked = None;'),
    ('lair_literal', 'string_eq(id, "lair")', 'string_eq(id, "Lair")'),
    ('origin_language', 'Language::Ko => { return string_from("운영 Lair"); }\n      Language::En => { return string_from("Lair (production)"); }',
     'Language::En => { return string_from("운영 Lair"); }\n      Language::Ko => { return string_from("Lair (production)"); }'),
    ('origin_en_text', 'return string_from("Lair (production)");', 'return string_from("Lair (Production)");'),
    ('retired_suffix', 's = string_push_str(move s, " (retired)");', 's = string_push_str(move s, " (Retired)");'),
    # LMAP-AAF
    ('engine_of_swap', 'if string_eq(id, "qwen") {\n    return Some(Engine::Qwen);\n  }\n  if string_eq(id, "gemini") {\n    return Some(Engine::Gemini);',
     'if string_eq(id, "qwen") {\n    return Some(Engine::Gemini);\n  }\n  if string_eq(id, "gemini") {\n    return Some(Engine::Qwen);'),
    ('retired_none', 'let mut k: usize = 0;\n  while k < len(names)', 'if string_eq(value, "none") {\n    return Some(usize(0));\n  }\n  let mut k: usize = 0;\n  while k < len(names)'),
    ('tool_present', 'Some(t) => {\n      if len(t) > 0 {\n        picked = None;\n      }\n    },\n    None => {}', 'Some(t) => {\n      picked = None;\n    },\n    None => {}'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for calls in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), calls], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (hand and Pruv alternating, median ns per call over {args.rounds} rounds; '
              f'ratio = Pruv / hand; allocs per round and peak heap bytes are Pruv/hand)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<13} n={n:<8} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak bytes {j['peak_bytes']}/{h['peak_bytes']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the same types (with their variants) and fns in the same order, and per fn the same count of loops, of fresh
    owned texts and of pushes. engine_of is the one language-forced difference: Pruv has no `match` on text
    (SPEC R-6u-8 takes literal arms on integers and bool only), so hand's `match id` is a `string_eq` chain with the
    same ids and variants in the same order."""
    hand, root = HAND.read_text(), ROOT.read_text()
    strip = lambda s: re.sub(r'//.*', '', s)
    hand, root = strip(hand), strip(root)

    def types(src):
        return [(k, n, re.findall(r'\w+', body)) for k, n, body in
                re.findall(r'^(?:pub )?(struct|enum) (\w+)\s*\{(.*?)\}', src, re.M | re.S)]
    ht, rt = types(hand), types(root)
    names = lambda src: re.findall(r'^(?:pub )?fn (\w+)', src, re.M)
    hf, rf = names(hand), names(root)
    diffs = (ht != rt) + (hf != rf)
    print(f'structure: {len(ht)}/{len(rt)} types, {len(hf)}/{len(rf)} fns (hand/root), type / fn diff {diffs}')

    def body(src, name):
        return re.search(r'^(?:pub )?fn ' + name + r'\b.*?^}', src, re.M | re.S).group(0)
    for f in [f for f in hf if f in rf]:
        hb, rb = body(hand, f), body(root, f)
        rb = rb[rb.index('\n{') + 1:]   # contracts are not code
        h = (len(re.findall(r'\b(?:while|for) ', hb)), len(re.findall(r'String::from\(', hb)),
             len(re.findall(r'\.push(?:_str)?\(', hb)))
        r = (len(re.findall(r'\b(?:while|for) ', rb)), len(re.findall(r'\bstring_from\(', rb)),
             len(re.findall(r'\bstring_push_(?:str|char)\(', rb)))
        if h != r:
            print(f'  {f}: hand loops/owned texts/pushes {h}, root {r}')
            diffs += 1
    hm = re.findall(r'"(\w+)" => Some\(Engine::(\w+)\)', body(hand, 'engine_of'))
    rm = re.findall(r'string_eq\(id, "(\w+)"\) \{\s*return Some\(Engine::(\w+)\)', body(root, 'engine_of'))
    diffs += hm != rm or len(hm) != 10
    print(f'language-forced difference: engine_of is a match on text in hand, a string_eq chain in root.pruv '
          f'({len(rm)} arms, same pairs: {hm == rm})')
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


failed = check_structure() if args.only in (None, 'structure') else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
