"""LMAP-BV runner (re-pinned LMAP-ADH): generated cases (boundaries + random + fixed) judged by Node on the Lair sources
at dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure against hand; a
smoke perf cell with time and memory against hand (keyscan M = 2 lines, L = 10,000 lines; known_text_has M = 10 lines,
L = 10,000; xprop verdict + fullscreen + atoms M = 1 output, L = 10,000 outputs).
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
ROUTE = 'src/remote/ssh-route.ts'
CONNECT = 'src/desktop/remote-routes/ssh-connect.ts'
X11 = 'src/desktop/x11-window-state.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the three files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sshkeyscan.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). Each range is
# asserted by number and hash, so a different file cannot pass.
RANGES = [
    (ROUTE, 7, 7, '5db826332e8b4f75d47903d319b45980e3f7925d8dd505037c11f274be3419c5'),
    (ROUTE, 12, 12, '2ebdaf26c5341436bfdcac5f5e0aa6aa01c3fff511c2ef2aa7a7705a842f778b'),
    (ROUTE, 15, 15, 'ffe191d75b216dce20c3a2733da36418a2deb76d97fc04fbba88ca765d7fdc87'),
    (ROUTE, 25, 25, '0035c128270386a3fbbaea271564863a756487e9a9d13eb3c649ee57ca216154'),
    (ROUTE, 27, 31, '309ed7e54b99df90f71300acfd15c26c1a04250b8e38b0c85d866162450a1097'),
    (ROUTE, 48, 52, 'de7227a0d9196218070eef63fea1d5fcc02f1bce9f629eb35c090a21dd844743'),
    (ROUTE, 86, 96, '1377e4346046b699663bbf2989c844ae05bd8ea36e1524ecaf30838abff7cf58'),
    (CONNECT, 105, 113, '7f2903c40a0a3691396a5849b5cb6fb2762b8a0bef5fa7666b33b8c08e5b0459'),
    (CONNECT, 125, 129, '95303d6f053b44c80c12b2e60f9fe66a467876350bf94a7e16fb5216ecbc1d50'),
    (CONNECT, 145, 145, '72267ed3ba2b10ef020e2b3a7bef1addbbb10d4aad8cdcf96b281c5f788e8793'),
    (CONNECT, 151, 151, '9855e951ec13a952bf6f7bc6568880b93d2a1dfb0e5be90769febfa52379697c'),
    (CONNECT, 157, 157, '452358afbcbe63bd6f40c00c9ad0f2bcb72846e24f91e42d655cfbba11d0cb31'),
    (CONNECT, 159, 159, 'b56e0ac5cd3c27518299b874abc4d4af1d355b3a7cc2ef75d5eb53c6b9b1370f'),
    (X11, 17, 22, '68a671ec511fbce5edb007af4ed3254560a5781cbb8e32885e975edb4796568e'),
]
# spec.ts, KD-1: JS trim() and \s take Unicode spaces (and U+FEFF); the port reads ASCII \t\n\v\f\r and space
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
TRIM, SPEC_TRIM = '.trim()', f".replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')"
WS, SPEC_WS = '\\s', ASCII_WS


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def glue(r):
    # the judged lines inside fns that bind their free names; readFile, URLSearchParams, parseSshLink and
    # normalizePairCode stay on the host (LMAPBE-G1); `process` is a parameter and `resolve` keeps the result
    known = r[8]
    return ('\n'.join(r[:8]) + '\n'
            'export function knownHas(text: string, route: { host: string; port: number }, key: { type: string; base64: string }) {\n'
            + known + '\n}\n'
            'export function patternOf(route: { host: string; port: number }) {\n' + known.split('\n')[0] + '\n  return pattern;\n}\n'
            + r[9] + '\n'
            'export function pairLink(text: string) {\n' + r[10] + '\n  return null;\n}\n'
            'export function forbidden(info: { externalPort: number; tailscalePort: number | null }) {\n' + r[11] + '\n  return null;\n}\n'
            'export function codeOk(code: string) {\n' + r[12] + '\n  return null;\n}\n'
            'export function xprop(stdout: string, process: { pid: number }) {\n'
            '  let out: any = null;\n  const resolve = (v: any) => { out = v; };\n  (() => {\n' + r[13] + '\n  })();\n  return out;\n}\n'
            'export { UUID };\n')


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    files = {f: source_text(f).split('\n') for f in (ROUTE, CONNECT, X11)}
    parts, count = [], 0
    for f, a, b, h in RANGES:
        w = '\n'.join(files[f][a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of 3 files match {LAIR_COMMIT} (number, hash)')
    s = glue(parts)
    (dst / 'lair.ts').write_text(s)
    assert s.count(TRIM) == 4 and s.count(WS) == 5, (s.count(TRIM), s.count(WS))
    (dst / 'spec.ts').write_text(s.replace(TRIM, SPEC_TRIM).replace(WS, SPEC_WS))
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


ED = 'AAAAC3NzaC1lZDI1NTE5AAAAIHq3m2Vd0b8nE6yqf9Xc3hTzv2YpQ1kLrJ0aBcDeFgHi'
EC = 'AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTY='
RSA = 'AAAAB3NzaC1yc2EAAAADAQAB'
SP = [' ', '\t', '  ', '\r', '\v', '\f', ' ', '　', '﻿', ' ', '\u0085', '​']
KEYSCAN = [
    '', '\n', '#', '# x ssh-ed25519 ' + ED, 'h ssh-ed25519 ' + ED, 'h ssh-ed25519 ' + ED + '\n', 'h ssh-ed25519 ' + ED + '\r\n',
    '\r\nh ssh-ed25519 ' + ED, '# c\nh ssh-ed25519 ' + ED, 'h ssh-ed25519', 'h ssh-ed25519 ', 'ssh-ed25519 ' + ED,
    'h ssh-ed25519 ' + ED + ' comment', 'h ssh-ed25519 ' + ED + '=', 'h ssh-ed25519 ' + ED[:-1], 'h ssh-ed25519 AAAA',
    'h ssh-ed25519 bad\nh ssh-ed25519 ' + ED, 'h ssh-rsa ' + RSA + '\nh ssh-ed25519 ' + ED, 'h ecdsa-sha2-nistp256 ' + EC,
    'h SSH-ED25519 ' + ED, 'h\tssh-ed25519\t' + ED, ' # h ssh-ed25519 ' + ED, '#h ssh-ed25519 ' + ED + '\nh ssh-ed25519 ' + ED,
    'h ssh-ed25519 ' + ED + ' ', 'h ssh-ed25519 ' + ED, '﻿h ssh-ed25519 ' + ED, 'h ssh-ed25519　' + ED,
    'h  ssh-ed25519   ' + ED + '  ', 'h ssh-ed25519 ' + ED + '\0', 'h ssh-ed25519 ' + 'A' * 8000, 'h ssh-ed25519 ' + ED * 120,
    'h ssh-ed25519 ' + ED + '\rx', '# ssh-ed25519 ' + ED, '#h ssh-ed25519 ' + ED, '\n\n\nh ssh-ed25519 ' + ED + '\n\n', 'h ssh-ed255190 ' + ED, 'h ssh-ed2551 ' + ED,
]
HOSTS = ['', 'h', '100.64.0.9', 'box.local', '[x]', 'a,b', '결과', 'h ']
PORTS = [22, 2222, 0, -1, 1, 65535, 65536, 47881, 9007199254740991, -9007199254740991, 21, 23]
KNOWN_LINES = ['{p} {t} {b}', '{p},x {t} {b}', 'x,{p} {t} {b}', 'x, {p} {t} {b}', '{p} {t} {b} comment', ' {p}\t{t}  {b} ',
               '{p} {t}', '{p} {b} {t}', '{p}x {t} {b}', ',{p} {t} {b}', '{p}, {t} {b}', '{p} {t} {b}\r', '#{p} {t} {b}',
               '{p} {t} {b}', '{p} {t}　{b}', '﻿{p} {t} {b}', '{p},,x {t} {b}', '@cert-authority {p} {t} {b}',
               '{p} {t} {b} ', ',{t} {b}', ' {t} {b}']
UUIDS = ['123e4567-e89b-12d3-a456-426614174000', '123E4567-E89B-12D3-A456-426614174000', '123e4567e89b12d3a456426614174000',
         '123e4567-e89b-12d3-a456-42661417400', '123e4567-e89b-12d3-a456-4266141740000', '123e4567-e89b-12d3-a456_426614174000',
         'g23e4567-e89b-12d3-a456-426614174000', '123e4567-e89b-12d3-a456-42661417400\n', '', '-' * 36,
         '00000000-0000-0000-0000-00000000000g', 'ffffffff-ffff-ffff-ffff-ffffffffffff', '123e4567-e89b-12d3-a4560426614174000',
         '１' + '23e4567-e89b-12d3-a456-426614174000'[1:], '123e4567-e89b-12d3-a456-426614174000 ']
LINKS = ['lair://pair?', 'lair://pair?c=AB', 'LAIR://PAIR?x', 'Lair://Pair?', 'lair://pair', 'lair:/pair?', ' lair://pair?',
         'lair://pairs?', 'xlair://pair?', '', 'lair://pair?\n', 'lair://paır?', 'lair://paİr?', 'lair：//pair?',
         'LAIR://PAIR/?', 'lair://PAIR?']
CODES = ['ABCDEFGHJK', '0123456789', 'ZZZZZZZZZZ', 'abcdefghjk', 'ABCDEFGHJ', 'ABCDEFGHJKL', 'ABCDEFGHJ-', '', 'ABCDEFGHJ\n',
         'ＡBCDEFGHJK', 'ABCDE FGHJ', '@ABCDEFGHJ', '[ABCDEFGHJ', '/ABCDEFGHJ', ':ABCDEFGHJ', 'ABCDEFGHJ[']
XPROP = [
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_MAXIMIZED_VERT, _NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN,_NET_WM_STATE_ABOVE\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREENX\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = \n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = ',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) =  _NET_WM_STATE_FULLSCREEN  \r\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = A ,_NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = A, \t_NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = A, _NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN　\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = ﻿_NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE:  not found.\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE: not found.\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE:not found.\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE:\nnot found.',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE: not found.',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE:  not found',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE:  not found.x _NET_WM_STATE: no',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE:  bad _NET_WM_STATE:  not found.',
    '_NET_WM_PID(CARDINAL) = {pid}\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = a\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = x\n_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = b\n',
    '_NET_WM_PID(CARDINAL) = {pid}0\n_NET_WM_STATE(ATOM) = b\n',
    '_NET_WM_PID(CARDINAL) = 0{pid}\n_NET_WM_STATE(ATOM) = b\n',
    '_NET_WM_PID(CARDINAL) = {pid}x\n_NET_WM_STATE(ATOM) = b\n',
    '_NET_WM_PID(CARDINAL) =  {pid}\n_NET_WM_STATE(ATOM) = b\n',
    '_NET_WM_PID(CARDINAL) = ١\n_NET_WM_STATE(ATOM) = b\n',
    '_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN\n_NET_WM_PID(CARDINAL) = {pid}',
    '', '_NET_WM_PID: not found.\n_NET_WM_STATE: not found.\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN,\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = ,_NET_WM_STATE_FULLSCREEN\n',
    '_NET_WM_PID(CARDINAL) = {pid}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN, ,x\n',
]
PIDS = [0, 1, 7, 10, 41234, 4194304, 9007199254740991, -1, -41234]


def gen_cases():
    r = random.Random(args.seed)
    cases = [f'K {hx(s)}' for s in KEYSCAN]
    for s in SP:
        cases += [f'K {hx(f"h{s}ssh-ed25519{s}{ED}")}', f'K {hx(f"{s}h ssh-ed25519 {ED}{s}")}']
    for host in HOSTS:
        for port in PORTS:
            p = host if port == 22 else f'[{host}]:{port}'
            for tpl in KNOWN_LINES:
                if r.random() < 0.5 or host == '100.64.0.9':
                    line = tpl.format(p=p, t='ssh-ed25519', b=ED)
                    text = r.choice(['', '# x\n', 'a b c\r\n', '\n']) + line + r.choice(['', '\n', '\r\n'])
                    cases.append(f'H {hx(host)} {port} {hx("ssh-ed25519")} {hx(ED)} {hx(text)}')
    cases += [f'H {hx("h")} 22 {hx(t)} {hx(b)} {hx(x)}' for t, b, x in [
        ('', '', ''), ('', '', 'h  '), ('ssh-ed25519', '', 'h ssh-ed25519'), ('a', 'b', 'h a b'), ('a', 'b', 'h,h a b\nh a b'),
        ('a', 'b', 'h a\nb'), ('a', 'b', '\r\n\r\nh a b'), ('a', 'b', 'h a b c d'), ('a', 'b', 'h a b')]]
    cases += [f'U {hx(s)}' for s in UUIDS]
    cases += [f'P {hx(s)}' for s in LINKS]
    cases += [f'C {hx(s)}' for s in CODES]
    for port in [47881, 47880, 47882, 22, 0, -1, 2222, 41641]:
        for has, ts in [(0, 0), (1, port), (1, port + 1), (0, port), (1, 47881)]:
            cases.append(f'F {port} {has} {ts}')
    for tpl in XPROP:
        for pid in PIDS:
            if pid == 41234 or r.random() < 0.3:
                cases.append(f'X {hx(tpl.replace("{pid}", str(pid)))} {pid}')
                if pid > 0:
                    cases.append(f'X {hx(tpl.replace("{pid}", str(pid)))} {pid + 1}')
    # a pid whose digits are a proper suffix of the process pid (Number('1234') !== 41234), and the reverse
    for tpl in XPROP[:2]:
        for shown, pid in [(1234, 41234), (41234, 1234), (0, 10), (4, 0)]:
            cases.append(f'X {hx(tpl.replace("{pid}", str(shown)))} {pid}')
    # random: texts from pieces (spaces of both kinds, key types, keys, separators, atoms, digits)
    pieces = [' ', '\t', '\n', '\r', '#', ',', 'h', '[h]:2222', 'ssh-ed25519', 'ssh-rsa', ED, RSA, 'AAAA', '=', ' ',
              '﻿', '　', 'x', '9', '0', '-', 'a', 'F', '_NET_WM_PID(CARDINAL) = ', '_NET_WM_STATE(ATOM) = ',
              '_NET_WM_STATE:', ' not found.', '_NET_WM_STATE_FULLSCREEN', ', ', '41234', 'lair://pair?', 'Z', '결']
    for i in range(args.random):
        t = ''.join(r.choice(pieces) for _ in range(r.randint(0, 10)))
        k = i % 7
        if k == 0:
            cases.append(f'K {hx(t)}')
        elif k == 1:
            port = r.choice(PORTS)
            host = r.choice(HOSTS[:4])
            cases.append(f'H {hx(host)} {port} {hx(r.choice(["ssh-ed25519", "ssh-rsa", ""]))} {hx(r.choice([ED, RSA, "AAAA"]))} {hx(t)}')
        elif k == 2:
            u = ''.join(r.choice('0123456789abcdefABCDEFg-') for _ in range(r.choice([35, 36, 36, 36, 37])))
            if r.random() < 0.6 and len(u) == 36:
                u = u[:8] + '-' + u[9:13] + '-' + u[14:18] + '-' + u[19:23] + '-' + u[24:]
            cases.append(f'U {hx(u)}')
        elif k == 3:
            cases.append(f'P {hx(t if r.random() < 0.5 else r.choice(LINKS) + t)}')
        elif k == 4:
            cs = ''.join(r.choice('0123456789ABCDEFXYZ@[az ') for _ in range(r.choice([9, 10, 10, 11])))
            cases.append(f'C {hx(cs)}')
        elif k == 5:
            port = r.choice([47881, 22, r.randint(-5, 70000)])
            cases.append(f'F {port} {r.randint(0, 1)} {r.choice([port, r.randint(-5, 70000)])}')
        else:
            pid = r.choice([41234, 7, 0])
            cases.append(f'X {hx(t)} {pid}')
    return cases + fixed_cases()


def fixed_cases():
    """inputs random generators rarely make (LMAPWXWY-T1)"""
    line = 'h ssh-ed25519 ' + ED
    k = ['', '#\n# a\n#h ssh-ed25519 ' + ED + '\n', 'h\n', 'h ssh-rsa ' + RSA + '\n' + line + '\n', line,
         'h ecdsa-sha2-nistp256 ' + EC, 'h ssh-rsa ' + RSA, 'h ssh-dss AAAAB3NzaC1kc3M=']
    out = [f'K {hx(t)}' for t in k]

    def known(port, text):
        return f'H {hx("box")} {port} {hx("ssh-ed25519")} {hx(ED)} {hx(text)}'

    out += [known(2222, f'[box]:2222 ssh-ed25519 {ED}\n'), known(2222, f'[other]:2222 ssh-ed25519 {ED}\n'),
            known(22, f'box ssh-ed25519 {ED}\n'), known(22, f'other ssh-ed25519 {ED}\n'), known(22, '')]
    out += [known(port, f'[box]:{port} ssh-ed25519 {ED}') for port in (0, 65535, 65536, -1)]
    state = '_NET_WM_STATE(ATOM) = '
    head = '_NET_WM_PID(CARDINAL) = 41234\n' + state
    x = [('', 41234), ('_NET_WM_PID(CARDINAL) = \n' + state + 'a\n', 41234), (head + 'a\n', 41234), (head + 'a\n', 41235),
         (head + 'a\n', -1), (head + '_NET_WM_STATE_FULLSCREEN, a, b\n', 41234),
         (head + 'a, b, _NET_WM_STATE_FULLSCREEN\n', 41234), (head + 'a, b\n', 41234), (head + '\n', 41234)]
    out += [f'X {hx(t)} {pid}' for t, pid in x]
    for port in (0, 65535, 65536, -1, 47881):
        out += [f'F {port} 0 0', f'F {port} 1 {port}', f'F {port} 1 {port + 1}']
    return out

GLUE_LLVM = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'
GLUE_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'sshkeyscan', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({len(fixed_cases())} fixed) {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('scan_comment', 'output[lo] != 35 {', 'output[lo] != 36 {'),
    ('scan_type', 'same(output, s1, e1, "ssh-ed25519")', 'same(output, s1, e1, "ssh-ed25518")'),
    ('scan_third', 'if s2 < hi && same(output', 'if s2 <= hi && same(output'),
    ('pattern_close', '"]:"', '"]"'),
    ('host_comma', '    if k == hi || t[k] == 44 {', '    if k == hi {'),
    ('known_b64', '&& same(line, s2, e2, b64)', '&& same(line, s2, e2, key_type)'),
    ('fold', '    return b + 32;', '    return b + 31;'),
    ('uuid_hex', '(b >= 97 && b <= 102)', '(b >= 97 && b <= 101)'),
    ('code_z', '(b >= 65 && b <= 90)) {', '(b >= 65 && b <= 89)) {'),
    ('port', '  return 47881;', '  return 47882;'),
    ('pid_digit', 'if v % 10 != i64(t[k - 1]) - 48 {', 'if v % 10 != i64(t[k - 1]) - 47 {'),
    ('pid_zero', '  return v == 0;', '  return true;'),
    ('not_found', '"not found."', '"not found"'),
    ('fs_last', '  return same(t, a, hi, "_NET_WM_STATE_FULLSCREEN");', '  return false;'),
    ('fs_comma', 'if t[k] == 44 {', 'if t[k] == 45 {'),
    ('atoms_trim', '  while hi > lo && is_space(t[hi - 1])\n    invariant lo <= hi && hi <= len(t)', '  while hi > lo && t[hi - 1] == 32\n    invariant lo <= hi && hi <= len(t)'),
    ('verdict_swap', 'digit_end(stdout, d), pid) {\n        return XpropVerdict::Mismatch;', 'digit_end(stdout, d), pid) {\n        return XpropVerdict::Failed;'),
    ('ts_none_zero', 'Some(other) => { return port == other; }\n    None => { return false; }', 'Some(other) => { return port == other; }\n    None => { return port == 0; }'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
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
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<7} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, string reservations, text pushes and number pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b[^\n]*', src, re.M)
        if m.group(0).rstrip().endswith('}'):
            return m.group(0)
        return src[m.start():src.index('\n}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'String::with_capacity\(', r'\.push_str\(', r'write!\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'string_with_capacity\(', r'string_push_str\(', r'string_push_int\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes/number pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


if args.only == 'structure':
    sys.exit(1 if check_structure() else 0)
failed = check_structure() if args.only is None else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
