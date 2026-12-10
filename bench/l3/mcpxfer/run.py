"""LMAP-EZ runner: generated cases (boundaries + random) judged by Node on Lair 67a8cfa4 src/backend/transfer/mcp.ts (+ the
i18n.ts copyTitle and shared/mcp-engines.ts MCP_ENGINE_IDS it imports), hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv; the structure check against hand; three smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--n N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '67a8cfa4'
SRC = 'src/backend/transfer/mcp.ts'
I18N = 'src/backend/transfer/i18n.ts'
ENGINES_SRC = 'src/shared/mcp-engines.ts'
CONTRACTS = 'src/shared/contracts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--n', type=int, default=100000, help='perf L size (arg lists, pairs); labels are n / 100 (M)')
ap.add_argument('--lair-copy', help='a folder holding the four Lair files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'


# ---------------------------------------------------------------- lair copy
def show(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def one(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


def lair_copy():
    """mcp.ts: the file at LAIR_COMMIT with its import lines replaced (README.md "Judge copy"); spec.ts: the same with the
    KD-1..4 rules (README.md "Intent / bug / accident")."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    s = show(SRC)
    eng = show(ENGINES_SRC)
    acp = show(CONTRACTS)
    i18n = show(I18N)
    assert "export const MCP_ENGINE_IDS: readonly (keyof McpEngineSet)[] = ['claude', 'codex', 'grok', ...ACP_ENGINE_IDS];" in eng
    m = re.search(r"^export const ACP_ENGINE_IDS: readonly AcpEngineId\[\] = (\[[^\]]*\]);$", acp, re.M)
    title = re.search(r"^(export function copyTitle\(.*?\n\}\n)", i18n, re.M | re.S).group(1)
    s = '\n'.join(x for x in s.split('\n') if not x.startswith('import type '))
    s = one(s, "import { MCP_ENGINE_IDS } from '../../shared/mcp-engines';",
            f"const MCP_ENGINE_IDS = ['claude', 'codex', 'grok', ...{m.group(1)}];")
    s = one(s, "import { projectOfScope, readMcpServers } from '../mcp-registry';",
            "const readMcpServers = (rows: unknown) => rows as McpServerConfig[];\n"
            "function projectOfScope(scope: McpScope): string | undefined { return scope.kind === 'project' ? scope.projectId : undefined; }")
    s = one(s, "import { copyTitle } from './i18n';", title.replace('export function', 'function'))
    s += '\nexport { hasSecretArg, sameKey, definitionOf, MCP_ENGINE_IDS, copyTitle };\n'
    (dst / 'mcp.ts').write_text(s)
    # KD-1 ASCII trim, KD-2 ASCII \s / \S after Bearer, KD-3 ASCII lower case, KD-4 the plain win32 join rule
    t = one(s, "[...text].slice(0, max).join('').trim()", "[...text].slice(0, max).join('').replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')")
    t = one(t, r"\b[Bb]earer\s+\S{4,}/", r"\b[Bb]earer[\t\n\v\f\r ]+[^\t\n\v\f\r ]{4,}/")
    t = one(t, ".map(ext => ext.toLowerCase())", ".map(ext => asciiLower(ext))")
    t = one(t, "path.toLowerCase().endsWith(ext)", "asciiLower(path).endsWith(ext)")
    t = one(t, "api.join(folder, command)", "joinSpec(api, folder, command)")
    t += r"""
function asciiLower(x: string): string { return x.replace(/[A-Z]/g, ch => ch.toLowerCase()); }
// KD-4: a UNC / device folder (two separators then a non-separator) joins as a one-separator root; a relative result
// whose first segment holds ':' gets no '.\' prefix (Node's CVE-2024-36139 guard). Everything else is win32.join.
function joinSpec(api: typeof posix, folder: string, command: string): string {
  if (api === posix) return posix.join(folder, command);
  const f = /^[\\/]{2}[^\\/]/.test(folder) ? '\\' + folder.slice(2) : folder;
  const r = win32.join(f, command);
  return /^\.\\[^\\]*:/.test(r) ? r.slice(2) : r;
}
"""
    (dst / 'spec.ts').write_text(t)
    return dst


# ---------------------------------------------------------------- cases
SP = [' ', '\t', '\u00a0', '\u3000', '\u2028', '\n']
TEXTS = ['', 'a', 'Server', 'my server', ' pad ', '\u00a0x\u00a0', '\u3000y', '한글 서버', '😀' * 3, 'x' * 40, 'y' * 41,
         'é' * 20, 'ab ' * 14, ' ' * 5, 'a\u2028', 'tab\t', '\t']
COMPUTERS = ['', 'mac', 'mac-mini', 'My Long Computer Name', '  ', ' pc ', '맥미니', '😀😀😀😀😀😀😀😀😀😀😀😀😀', '\u00a0',
             'abcdefghijk ', 'abcdefghijkl', 'abcdefghijklm', 'x\u3000']
ARGS = ['', '-', '--', '-y', '--token', '--api-key', '--auth=x', '--auth=', 'API_KEY=abc', 'KEY=', '=x', 'x=y', 'value',
        '-value', 'sk-abcdefgh', 'sk-abcdefg', 'xsk-abcdefgh', '.sk-abcdefgh', 'ghp_abcdefgh', 'ghx_abcdefgh', 'gho_1234567',
        'github_pat_abcdefgh', 'github_pat_abc', 'xoxb-12345678', 'xoxz-12345678', 'Bearer abcd', 'bearer abc',
        'Bearer\u00a0abcd', 'Bearer \u00a0abc', 'BEARER abcd', 'Authorization: Bearer abcd', 'Bearer  😀😀', 'Bearer 😀a',
        '--PassWord', '--passwd', '--passord', '--Credentials', 'monkey', 'KEY', '--secret', 'tok', 'é--token', '_sk-abcdefgh',
        'Bearer \t abcd', 'Bearer\u2028abcd', 'Bearer\u3000abcd', '--user', 'author', 'a=--token']
CMDS = ['node', 'npx', 'python3', '/usr/bin/node', './run.sh', 'bin/x', 'x\\y', 'C:\\tools\\x.exe', 'c:/x', 'C:x', '\\x',
        '/x', 'tool.EXE', 'tool.cmd', 'TOOL', 'a:b', '..', '.', 'é.exe', 'tool.ẞ', 'D:\\a\\..\\b.BAT', '\\\\srv\\share\\x']
PATHS = ['', '/usr/bin', '/usr/bin:/bin', ':/bin:', '"/opt/x":/y', '"', '""', 'rel/dir', 'a/../..', '../x', '/a/./b/../c',
         'C:\\Tools;D:\\bin', '"C:\\Program Files\\x";;C:\\y', 'C:', 'C:\\', '\\\\srv\\share', '\\\\srv', '//srv/share/x',
         '\\\\.\\dev', '\\\\?\\C:\\x', 'a:b;c', 'x:y\\z', '..;.', 'C:..\\x', '/', '//', '\\\\\\x', 'CON;nul', 'é;dir']
PATHEXTS = ['.COM;.EXE;.BAT;.CMD', '', ';;', '.exe', '.EXE;.exe', '.ẞ', ';.CMD;', 'x', '.İ', '.Exe;.bAt']
ENGINE_KEYS = ['claude', 'codex', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor', 'other', 'Claude', '']


def r_text(r, pool=TEXTS):
    if r.random() < 0.3:
        return ''.join(r.choice(['a', ' ', 'é', '😀', '\u00a0', '\t', 'Z', '-', '=']) for _ in range(r.randrange(0, 50)))
    return r.choice(pool)


def r_engines(r):
    return {k: r.choice([True, True, False, 'true', 1, None]) for k in r.sample(ENGINE_KEYS, r.randrange(0, 6))}


def r_server(r, i, names, local=False):
    http = r.random() < 0.3
    s = {'label': r.choice(['a', 'b', 'c', 'Server', '서버', 'x' * 40]), 'slug': r.choice(['a', 'b', 'c', 's']),
         'http': http, 'target': r.choice(['https://x', 'https://y']) if http else r.choice(['npx', 'node', '/bin/x', 'zz']),
         'args': [] if http else [r.choice(ARGS[:14]) for _ in range(r.randrange(0, 3))], 'engines': r_engines(r),
         'policy': r.choice(['ask', 'allow']), 'env': [r.choice(['A', 'B', 'K']) for _ in range(r.randrange(0, 3))],
         'head': [r.choice(['H', 'A']) for _ in range(r.randrange(0, 2))]}
    if r.random() < 0.7:
        s['cw'] = r.choice([True, False])
    if local:
        s['id'] = f'id{i}'
        if r.random() < 0.4:
            s['project'] = r.choice(['p1', 'p2', 'p9'])
    elif r.random() < 0.5:
        s['projectName'] = r.choice(names + ['', 'none'])
    return s


def r_preview(r):
    projects = [{'id': 'p1', 'name': 'one'}, {'id': 'p2', 'name': 'two'}][:r.randrange(0, 3)]
    names = [p['name'] for p in projects]
    local = [r_server(r, i, names, True) for i in range(r.randrange(0, 4))]
    man = []
    for i in range(r.randrange(0, 4)):
        if local and r.random() < 0.5:  # a copy of a local row (identical unless one field moves)
            l = dict(r.choice(local))
            l.pop('id')
            p = l.pop('project', None)
            name = next((x['name'] for x in projects if x['id'] == p), None) if p else None
            if name:
                l['projectName'] = name
            if r.random() < 0.3:
                l['env'] = list(reversed(l['env']))
            if r.random() < 0.2:
                l['policy'] = 'other'
            man.append(l)
        else:
            man.append(r_server(r, i, names))
    return {'p': 'X', 'local': local, 'manifest': man, 'projects': projects, 'computer': r.choice(COMPUTERS),
            'en': r.random() < 0.5, 'win': r.random() < 0.3, 'pathext': r.choice(PATHEXTS),
            'path': r.choice(['/usr/bin', '', 'C:\\bin']), 'exists': r.sample(['/usr/bin/npx', '/bin/x', 'C:\\bin\\npx.exe', '/usr/bin/node'], r.randrange(0, 3))}


def r_cmd(r):
    win = r.random() < 0.5
    cmd = r.choice(CMDS)
    path = ';'.join(r.choice(PATHS) for _ in range(r.randrange(1, 3))) if win else ':'.join(r.choice(PATHS) for _ in range(r.randrange(1, 3)))
    return {'p': 'M', 'command': cmd, 'win': win, 'pathext': r.choice(PATHEXTS), 'path': path, 'exists': []}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C', 'title': t, 'computer': m, 'en': en} for t in TEXTS[:5] for m in COMPUTERS[:4] for en in (False, True)]
    cases += [{'p': 'T', 'label': t, 'computer': m, 'en': en, 'taken': []} for t in TEXTS for m in COMPUTERS for en in (False, True)]
    # the numbered tries up to the 99 cap: taken = the label's own first k tries (resolve_tries)
    for k in (1, 2, 5, 97, 98, 99, 100):
        for label in ('Server', 'x' * 40):
            cases += [{'p': 'T', 'label': label, 'computer': 'mac', 'en': en, 'taken': ['TRIES', k]} for en in (False, True)]
    cases += [{'p': 'H', 'args': [a]} for a in ARGS]
    cases += [{'p': 'H', 'args': [a, b]} for a in ARGS[:16] for b in ['', 'v', '-v', '--x', 'value']]
    cases += [{'p': 'H', 'args': []}]
    for cmd in CMDS:
        for win in (False, True):
            for path in PATHS:
                cases.append({'p': 'M', 'command': cmd, 'win': win, 'pathext': PATHEXTS[0], 'path': path, 'exists': []})
            for ext in PATHEXTS:
                cases.append({'p': 'M', 'command': cmd, 'win': win, 'pathext': ext, 'path': 'C:\\b' if win else '/b', 'exists': []})
    cases += [{'p': 'D', 'engines': {k: v}} for k in ENGINE_KEYS for v in (True, False, 'true', 1)]
    cases += [{'p': 'D', 'engines': {k: True for k in ENGINE_KEYS}}, {'p': 'D', 'engines': {}}]
    cases += [{'p': 'V', 'labels': l, 'slugs': s} for l, s in [([], []), (['a'], ['a']), (['a', 'a'], ['x', 'y']),
              (['a', 'b'], ['x', 'x']), (['a', 'b'], ['b', 'a']), (['a', 'b', 'a'], ['1', '2', '3']), (['', ''], ['1', '2'])]]
    # a same-name copy whose first copy label is another manifest row's label (the manifest labels are taken too)
    for en, comp in ((False, 'mac'), (True, 'mac'), (False, ' pc ')):
        base = {'slug': 'a', 'http': True, 'target': 'https://x', 'args': [], 'engines': {}, 'policy': 'ask', 'env': [], 'head': []}
        loc = dict(base, id='id0', label='a')
        title = f"a (from {comp.strip()})" if en else f"a ({comp.strip()}에서)"
        cases.append({'p': 'X', 'local': [loc], 'manifest': [dict(base, label='a', target='https://y'), dict(base, label=title, slug='b')],
                      'projects': [], 'computer': comp, 'en': en, 'win': False, 'pathext': '', 'path': '', 'exists': []})
    for _ in range(args.random):
        p = r.choice('TTHHMMDPPVKKXXA')
        if p == 'T':
            k = r.randrange(0, 4)
            cases.append({'p': 'T', 'label': r_text(r), 'computer': r_text(r, COMPUTERS), 'en': r.random() < 0.5,
                          'taken': ['TRIES', k] if r.random() < 0.5 else []})
        elif p == 'H':
            cases.append({'p': 'H', 'args': [r.choice(ARGS) if r.random() < 0.8 else r_text(r) for _ in range(r.randrange(0, 4))]})
        elif p == 'M':
            cs = r_cmd(r)
            cases.append(cs)
        elif p == 'D':
            cases.append({'p': 'D', 'engines': r_engines(r)})
        elif p == 'P':
            names = ['one', 'two']
            ss = [r_server(r, i, names, True) for i in range(r.randrange(1, 5))]
            for s in ss:
                if not s['http'] and r.random() < 0.3:
                    s['args'] = s['args'] + [r.choice(ARGS)]
            ids = [s['id'] for s in ss]
            cases.append({'p': 'P', 'servers': ss, 'projects': [{'id': 'p1', 'name': 'one'}],
                          'sel': [r.choice(ids + ['nope']) if r.random() < 0.9 else r.choice(ids) for _ in range(r.randrange(0, 5))]})
        elif p == 'V':
            n = r.randrange(0, 5)
            cases.append({'p': 'V', 'labels': [r.choice('abc') for _ in range(n)], 'slugs': [r.choice('xyz') for _ in range(n)]})
        elif p == 'K':
            names = ['one']
            a = r_server(r, 0, names)
            b = dict(a) if r.random() < 0.6 else r_server(r, 1, names)
            if r.random() < 0.5:
                b = dict(b)
                key = r.choice(['env', 'head', 'args', 'policy', 'engines', 'cw', 'target'])
                if key in ('env', 'head', 'args'):
                    b[key] = list(reversed(b[key])) if r.random() < 0.5 else b[key] + ['A']
                elif key == 'engines':
                    b[key] = dict(b[key], **{r.choice(ENGINE_KEYS): r.choice([True, 'true', False])})
                elif key == 'cw':
                    b['cw'] = r.choice([True, False, None])
                    if b['cw'] is None:
                        b.pop('cw')
                else:
                    b[key] = b[key] + 'x'
            sa = r.choice(['all', 'project:one', 'project:', 'project:two'])
            cases.append({'p': 'K', 'a': a, 'b': b, 'sa': sa, 'sb': sa if r.random() < 0.7 else r.choice(['all', 'project:one'])})
        elif p == 'X':
            cases.append(r_preview(r))
        else:
            n = r.randrange(0, 6)
            cases.append({'p': 'A', 'sel': [r.randrange(0, 7) for _ in range(n)], 'def': [r.randrange(1, 7) for _ in range(n)],
                          'fail': [int(r.random() < 0.3) for _ in range(n)]})
    return cases


def js(v):
    return json.dumps(v, separators=(',', ':'), ensure_ascii=False)


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs, sep=','):
    return sep.join(xs) if xs else '_'


def b(v):
    return '1' if v else '0'


def srv(s, scope_pair):
    proj, scope = scope_pair
    keys = [k for k, v in s['engines'].items() if v is True]
    return '/'.join([hx(s['label']), hx(s['slug']), b(s['http']), hx(s['target']), lst([hx(a) for a in s['args']], '.'),
                     lst([hx(k) for k in keys], '.'), hx(s['policy']), b(s.get('cw') is True), b(proj), hx(scope),
                     lst([hx(a) for a in s['env']], '.'), lst([hx(a) for a in s['head']], '.')])


def scope_of(text):
    return (True, text[8:]) if text.startswith('project:') else (False, '')


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return f"C {hx(cs['title'])} {hx(cs['computer'])} {b(cs['en'])}"
    if p == 'T':
        return f"T {hx(cs['label'])} {hx(cs['computer'])} {b(cs['en'])} {lst([hx(t) for t in cs['taken']])}"
    if p == 'H':
        return f"H {lst([hx(a) for a in cs['args']])}"
    if p == 'M':
        return f"M {hx(cs['command'])} {b(cs['win'])} {hx(cs['pathext'])} {hx(cs['path'])} {lst([hx(e) for e in cs['exists']])}"
    if p == 'D':
        return f"D {lst([hx(k) for k, v in cs['engines'].items() if v is True])}"
    if p == 'P':
        names = {x['id']: x['name'] for x in cs['projects']}
        return f"P {lst([hx(x) for x in cs['sel']])} {lst([hx(s['id']) for s in cs['servers']])} " \
               f"{lst([srv(s, (False, '')) for s in cs['servers']])}"
    if p == 'V':
        return f"V {lst([hx(x) for x in cs['labels']])} {lst([hx(x) for x in cs['slugs']])}"
    if p == 'K':
        return f"K {srv(cs['a'], scope_of(cs['sa']))} {srv(cs['b'], scope_of(cs['sb']))}"
    if p == 'X':
        names = {x['id']: x['name'] for x in cs['projects']}
        local = [srv(s, (True, names.get(s['project'], '')) if 'project' in s else (False, '')) for s in cs['local']]
        man = [srv(s, (False, s.get('projectName') or '')) for s in cs['manifest']]
        return ' '.join(['X', lst(local), lst(man), lst([hx(x['name']) for x in cs['projects']]), hx(cs['computer']),
                         b(cs['en']), b(cs['win']), hx(cs['pathext']), hx(cs['path']), lst([hx(e) for e in cs['exists']])])
    return f"A {lst([str(x) for x in cs['sel']])} {lst([str(x) for x in cs['def']])} {lst([str(x) for x in cs['fail']])}"


def resolve_tries(cases):
    """T cases with taken ['TRIES', k]: k = None -> 99 tries (the cap), else k; the taken names are the TS copyServerLabel
    tries of that label, made by Node so the hand and Pruv lanes get the same set."""
    need = [cs for cs in cases if cs['p'] == 'T' and cs['taken'][:1] == ['TRIES']]
    if not need:
        return
    script = r"""
import { readFileSync } from 'node:fs'; import { pathToFileURL } from 'node:url';
const m = await import(pathToFileURL(process.argv[2]).href);
const cs = JSON.parse(readFileSync(process.argv[3], 'utf8'));
process.stdout.write(JSON.stringify(cs.map(c => { const t = new Set(); const out = [];
  for (let i = 0; i < c.k; i++) { const n = m.copyServerLabel(c.label, c.computer, c.en ? 'en' : 'ko', t); out.push(n); t.add(n); }
  return out; })));
"""
    (WORK / 'tries.mjs').write_text(script)
    req = [{'label': cs['label'], 'computer': cs['computer'], 'en': cs['en'], 'k': cs['taken'][1]}
           for cs in need]
    (WORK / 'tries.json').write_text(json.dumps(req, ensure_ascii=False))
    p = subprocess.run(['node', str(WORK / 'tries.mjs'), str(WORK / 'lair/mcp.ts'), str(WORK / 'tries.json')],
                       capture_output=True, text=True, check=True)
    for cs, t in zip(need, json.loads(p.stdout)):
        cs['taken'] = t


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if root != ROOT:
        shutil.copy(HERE / 'pruv.json', Path(root).parent / 'pruv.json')
    sol = g.compile_pruv('rs', str(root), str(out), backend, [])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'mcpxfer', str(out))
        if err:
            raise RuntimeError(err)
    outimpl = 'impl Text for sol::pruv_owned::PruvText { fn utf8(&self) -> &[u8] { self.as_slice() } }' if sol['ll'] else ''
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/mcpxfer.rs')).replace('@OUTIMPL@', outimpl))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    lair = lair_copy()
    resolve_tries(cases)
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True,
                       env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    tally = {
        'H secret': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'H' and e[1] == '1'),
        'M found': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'M' and e[1].endswith('|1')),
        'P errors': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'P' and e[1].startswith('e')),
        'P excluded': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'P' and e[1].count('|') == 2 and e[1].split('|')[1] != '_'),
        'X same-name': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'X' and ':' in e[1] and any(x.startswith('2:') for x in e[1].split(','))),
        'X identical': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'X' and any(x.startswith('1:') for x in e[1].split(','))),
        'X warning': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'X' and any(x.endswith(':1') for x in e[1].split(','))),
        'T numbered': sum(1 for cs in cases if cs['p'] == 'T' and cs['taken']),
        'K same': sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'K' and e[1] == '1'),
    }
    print(f'judged: {len(cases)} cases {kinds}; {tally}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1], ensure_ascii=False)[:1500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('title_extra_7', '    return 8;\n  }\n  return 5;', '    return 7;\n  }\n  return 5;'),
    ('tries_cap_99', '  while n < 100 && taken_has(taken, name)', '  while n < 99 && taken_has(taken, name)'),
    ('tries_width', 'room - digits(n) - 1, n,', 'room - digits(n), n,'),
    ('space_no_vt', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 9 && c <= 12);'),
    ('bearer_3_units', '  return units >= 4;\n}', '  return units >= 3;\n}'),
    ('gh_kind_no_r', 'return c == 112 || c == 111 || c == 117 || c == 115 || c == 114;', 'return c == 112 || c == 111 || c == 117 || c == 115;'),
    ('fold_no_upper_arg', '(x >= 65 && x <= 90 && x + 32 == y) ||', ''),
    ('eq_value_empty', '      return len(a) > end + 1;', '      return len(a) >= end + 1;'),
    ('flag_next_dash', 'has_next && len(next) > 0 && next[0] != 45;', 'has_next && len(next) > 0;'),
    ('win_abs_no_drive', '(n > 2 && is_letter(command[0]) && command[1] == 58 && is_sep(command[2], true))', '(n > 2 && is_letter(command[0]) && command[1] == 58)'),
    ('sep_no_backslash', '    if command[k] == 47 || command[k] == 92 {\n      return 1;', '    if command[k] == 47 {\n      return 1;'),
    ('pick_dup_kept', '        dup = true;', '        dup = false;'),
    ('pick_none_kept', '  if kept == 0 {\n    return fail_code(2);', '  if kept < 0 {\n    return fail_code(2);'),
    ('same_scope_skip', '  if a_proj && !string_eq(a_scope, b_scope) {', '  if a_proj && a_http && !string_eq(a_scope, b_scope) {'),
    ('same_args_http', '  if !a_http && !same_list(a_args, b_args) {', '  if a_http && !same_list(a_args, b_args) {'),
    ('warn_identical', '  return stdio && state != 1 && !found;', '  return stdio && !found;'),
    ('apply_overwrite_saves', '  } else if choice == 2 {\n    return 2;\n  }\n  return 3;', '  } else if choice == 2 {\n    return 2;\n  } else if choice == 4 {\n    return 1;\n  }\n  return 3;'),
    ('join_no_dotdot', '        if above && allow_above {', '        if above && allow_above && false {'),
    ('preview_no_manifest_taken', '    let _f: bool = set_insert::<String>(inout taken, own(vec_get::<String>(m_labels, i)));\n    i = i + 1;', '    i = i + 1;'),
    ('preview_copy_not_taken', '      let _f: bool = set_insert::<String>(inout taken, own(copy));\n', ''),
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
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / alloc spots)
HELPERS = ('own', 'push_text')


def run_structure():
    """the same fns in the same order (root's `own` / `push_text` are hand's to_owned / push_str) and the same count of
    loops, set inserts and output pushes per fn."""
    hand = (HERE / 'hand/mcpxfer.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', root, re.M) if m not in HELPERS]
    diffs = 0 if hf == rf else 1
    if diffs:
        print(f'fns hand {hf}\nfns root {rf}')
    print(f'fns: hand {len(hf)}, root {len(rf)}, order diff {diffs}')

    def body(src, name):
        i = re.search(rf'^(?:pub )?fn {name}\(', src, re.M).start()
        nxt = re.search(r'^(?:pub )?fn \w+\(', src[i + 1:], re.M)
        return src[i:i + 1 + nxt.start()] if nxt else src[i:]
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        h = (hb.count('while '), hb.count('.insert('))
        r = (rb.count('while '), rb.count('set_insert'))
        if h != r:
            print(f'  {f}: hand loops/inserts {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        p = subprocess.run([str(exe), 'perf', str(args.rounds), str(args.n)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[j['lane']] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for lane in ('secret', 'label', 'same'):
            j, h = rows[lane + '_pruv'], rows[lane + '_hand']
            print(f"  {lane:<7} n={j['n']:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                  f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
