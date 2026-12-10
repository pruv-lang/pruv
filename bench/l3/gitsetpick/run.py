#!/usr/bin/env python3
"""LMAP-UG runner: generated cases (boundaries + random) judged by Node on the exact Lair 18e452470 lines of
src/backend/git-settings.ts (config .. readPublicKey pieces) plus ENV_TOKEN (src/backend/github.ts), behind a stub preamble;
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; structure check; smoke perf cells with allocs and
peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '18e452470'
GS, GH = 'src/backend/git-settings.ts', 'src/backend/github.ts'

# (file, first line, last line, the first line's start): the exact pieces judged, asserted on every run.
PIECES = [
    (GH, 252, 252, 'export const ENV_TOKEN = /^(?:GH_TOKEN|GITHUB_TOKEN|GH_ENTERPRISE_TOKEN|GITHUB_ENTERPRISE_TOKEN)$/;'),
    (GS, 15, 20, 'const LOCAL_TIME_MS = 5_000;'),
    (GS, 29, 29, 'let remoteCache: { key: string; counts: Map<string, number> } | null = null;'),
    (GS, 32, 73, 'const config = async (cwd: string, args: string[], timeoutMs = LOCAL_TIME_MS)'),
    (GS, 94, 108, "async function readSsh(): Promise<GitSettings['ssh']> {"),
    (GS, 110, 201, "async function readGit(): Promise<GitSettings['git']> {"),
    (GS, 326, 326, 'const KEY_FILE_MAX = 16 * 1024;'),
    (GS, 330, 330, "const isGhHelper = (value: string): boolean => value.includes('auth git-credential');"),
    (GS, 360, 395, "const transportOf = (url: string): GitSettingsCheck['transport'] =>"),
    (GS, 447, 451, 'const PAGE = {'),
    (GS, 465, 496, 'async function linuxGitCommand(): Promise<string | null> {'),
    (GS, 585, 585, 'const sameList = (a: string[], b: string[]): boolean =>'),
    (GS, 645, 679, 'async function agentKeys(): Promise<Set<string>> {'),
]

PREAMBLE = r'''import { posix } from 'node:path';
const W = () => (globalThis as any).__w;
const { join, basename } = posix;
const homedir = () => '/home/u';
const withEngineFolders = (env: any) => env;
const findGit = async () => '/usr/bin/git';
// one stub answer per git argument list; remote reads per folder
const gitRun = async (cwd: string, args: string[], _t?: number) => {
  const w = W();
  const r = (args[1] === '--get-regexp' ? w.folders?.[cwd] : w.runs?.[args.join(' ')]) ?? { code: 1, out: '' };
  if (r.throws) throw new Error('spawn failed');
  return { code: r.code, out: r.out, timedOut: !!r.timedOut };
};
const sshAddPath = () => (W().found ? '/usr/bin/ssh-add' : null);
const execFile = (_file: string, args: string[], _o: any, cb: (e: any, out: string, err: string) => void) => {
  const r = W().exec[args[0]];
  queueMicrotask(() => cb(r.error, r.stdout, ''));
};
const findProgram = async (name: string, _extra: string[]) => (W().programs?.[name] ? '/bin/' + name : null);
const xcodeSelectInstall = async () => ({ kind: 'dialog' });
const readFile = async (_p: string, _e?: string) => { const w = W(); if (w.readFail) throw new Error('ENOENT'); return w.text; };
const lstat = async (_p: string) => ({ isSymbolicLink: () => false });
const realpath = async (p: string) => p;
const stat = async (_p: string) => ({ isFile: () => W().isFile, size: W().size });
'''
EXPORTS = ('\nexport { configValue, helperKind, readHttps, readSsh, readGit, serviceOf, readRemoteHosts, ghHostState, isGhHelper, transportOf, '
           'pickRemote, classifyCheck, linuxGitCommand, installPlan, sameList, agentKeys, readPublicKey };\n')

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help=f'a folder holding {GS} and {GH} at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}'], capture_output=True, text=True, check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    texts = {p: lair_text(p).split('\n') for p in (GS, GH)}
    parts = []
    for path, a, z, head in PIECES:
        lines = texts[path][a - 1:z]
        assert lines[0].startswith(head), (path, a, lines[0][:80])
        parts.append('\n'.join(lines))
    body = '\n\n'.join(parts)
    (dst / 'blocks_ts.ts').write_text(PREAMBLE + body + EXPORTS)
    (dst / 'body.sha').write_text(hashlib.sha256(body.encode()).hexdigest())
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def hl(v):
    return ' '.join([str(len(v)), *map(hx, v)])


# JS white space / line terminators and near misses (U+0085, U+200B and U+180E are not JS white space)
SPACES = ['', ' ', '\t', '\n', '\r', '\u00a0', '\u1680', '\u2000', '\u200a', '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff',
          '\u0085', '\u200b', '\u180e', '\x0b', '\x0c']
HELPERS = ['osxkeychain', 'OSXKEYCHAIN', 'manager', 'manager-core', 'manager-ui', 'Manager-Core', 'libsecret', 'store', 'store --file ~/.x',
           'cache --timeout=1', 'wincred', 'git-credential-wincred.exe', '/usr/lib/git-core/git-credential-libsecret',
           'C:\\Program Files\\Git\\mingw64\\bin\\git-credential-manager.exe', '"C:\\x\\git-credential-manager-core.exe" get',
           "'/opt/git-credential-osxkeychain' x", '!gh auth git-credential', '!f() { echo; }; f', '/usr/bin/gh auth git-credential',
           'git-credential-store', 'git-credential-', 'git-credential-a.exe.exe', 'x/git-credential-cache--daemon', 'GIT-CREDENTIAL-STORE',
           'agit-credential-store', '', ' ', 'store.exe', 'STORE.EXE', 'cache.ex', 'manager\tx', 'osxkeychain\u3000', '\u00a0store',
           'git-credential-store\u2028', 'git-credential-x_y', 'git-credential-a-b-c"q', 'foo/bar', 'a\\b', 'other', 'libsecret.exe --x',
           'git-credential-é', 'git-credential-storé', 'git-credential-cache.exe\'', 'git-credential-cache.exex', 'x\\git-credential-store.EXE',
           'git-credential-store.exe\u0085', 'git-credential-store\u0085', 'wincred.exe.exe', '.exe', 'manager-', '\ufeffcache',
           '!/usr/bin/git-credential-store', '!f() { /x/git-credential-cache get; }; f', '!store']
HFRAG = ['git-credential-', 'store', 'cache', '.exe', '.EXE', '/', '\\', '"', "'", ' ', '\t', '\u00a0', '-', 'x', 'Manager', 'core', '!', 'é',
         '\u2028', 'osxkeychain', 'wincred', '_', 'manager', '\u0085']


def rand_helper(r):
    return ''.join(r.choice(HFRAG) for _ in range(r.choice([1, 2, 3, 4, 6])))


def rand_text(r, frags, k):
    return ''.join(r.choice(frags) for _ in range(k))


HOSTS = ['github.com', 'GitHub.COM', 'ssh.github.com', 'SSH.GitHub.com', '[::1]', '[]', '[fe80::1%en0]', 'gitlab.com', 'host-é.com', 'h', 'C',
         'dev.azure.com', 'ssh.dev.azure.com', 'x.visualstudio.com', 'a.ghe.com', 'ghe.example.org', '', '한국.kr', 'bitbucket.org', 'git.corp.com',
         'GIT.CORP.COM', '[GitHub.com]', 'é', 'ab', 'Bitbucket.Org', 'visualstudio.com', '.ghe.com', 'x.GHE.com', '\U0001f600', '\U0001f600é']
SCHEMES = ['https://', 'http://', 'ssh://', 'git://', 'git+ssh://', 'HTTPS://', 'file://', 'a1+.-://', '1a://', '://', 'h:/', 'Https:/', '']
USERS = ['', '', 'git@', 'u:p@', '@', 'a@b@', 'u s@', 'tok/en@', 'é@']
TAILS = ['', ':22/x', '/o/r.git', '?q', '#f', ' trailing', ':', ':/path', ':o/r.git', '://x', '\t', '/', ':22']
GH_HOSTS = ['git.corp.com', 'ghe.example.org', 'GIT.CORP.COM', 'h', '[::1]', '::1', 'gitlab.com', 'github.com']


def rand_url(r):
    x = r.random()
    if x < 0.55:
        u = r.choice(SCHEMES) + r.choice(USERS) + r.choice(HOSTS) + r.choice(TAILS)
    elif x < 0.9:
        u = r.choice(USERS) + r.choice(HOSTS) + r.choice([':o/r.git', ':', ':/x', '://x', ':\\p', '/x:y', ':22/x', ''])
    else:
        u = rand_text(r, ['git', '@', ':', '/', '//', 'h', 'é', ' ', '[', ']', '#', '?', 'C', '\\', '.'], r.choice([1, 3, 6]))
    return r.choice(['', '', '', ' ', '\u00a0', '\t']) + u + r.choice(['', '', '', ' ', '\r', '\u3000', '\n'])


REMOTE_NAMES = ['origin', 'origin', 'up', 'fork', '-x', 'a.url b', 'o r', 'x.url', 'origin2', 'Origin', 'é', '-', 'a b.url c']


def remote_out(r, host_pool, k):
    lines = []
    for _ in range(k):
        x = r.random()
        if x < 0.75:
            lines.append(f'remote.{r.choice(REMOTE_NAMES)}.url {r.choice(host_pool)}' + r.choice(['', '', '', '\r', '\r\r', ' ']))
        elif x < 0.85:
            lines.append(r.choice(['', 'noSpace', ' leading', 'remote..url x', 'remote.a.url ', 'remote.a.url', 'remote.é\u2028.url https://github.com/x',
                                   'remote.a.url https://github.com/x\u2028', 'remote.a.url https://github.com/x\u2029', ' https://github.com/x', ' git@gitlab.com:x', 'remote.a.url\thttps://github.com/x', 'remote.a.url  https://github.com/x']))
        else:
            lines.append('remote.x.url ' + rand_url(r))
    return '\n'.join(lines) + r.choice(['', '\n', '\n\n'])


def run_rec(r, codes=(0, 0, 0, 1, 128, -1, 'to', 'th'), out=''):
    c = r.choice(codes)
    if c == 'to':
        return {'code': 0, 'out': out, 'timedOut': True}
    if c == 'th':
        return {'code': 0, 'out': out, 'throws': True}
    return {'code': c, 'out': out}


def mapped(rec):
    return -1 if rec.get('throws') or rec.get('timedOut') else rec['code']


TOKENS = ['keyring', 'KEYRING', ' keyring ', 'GH_TOKEN', 'GITHUB_TOKEN', 'GH_ENTERPRISE_TOKEN', 'GITHUB_ENTERPRISE_TOKEN', ' GH_TOKEN', 'gh_token',
          '/home/u/.config/gh/hosts.yml', '', ' ', '\u00a0', 'oauth_token', 'GH_TOKENX', 'keyring\u3000', 'Keyring', 'GH_TOKEN\n', 'KEYRINGS']
CHECK = ['REMOTE HOST IDENTIFICATION HAS CHANGED', 'remote host identification has changed', 'Host key verification failed',
         'No ECDSA host key is known for x', 'No  host key is known', 'no\nx host key is known', 'No host key is known', 'No x\u2028 host key is known',
         'nO rsa HOST KEY IS KNOWN', 'No x\u2029 host key is known', 'Authentication failed', 'could not read Username', 'terminal prompts disabled', 'Permission denied (publickey)',
         'permission denied (PUBLICKEY', 'Permission denied (password)', 'HTTP 403', 'http401', 'HTTP\t\u00a0403x', 'HTTP 4031', 'HTTP 403_', 'HTTP 403-',
         'HTTP 402', 'error: 401', 'ERROR:403', 'error:\n403', 'HTTP\u2028403', 'Could not resolve host', 'nodename nor servname', 'Connection refused',
         'timed out', 'Network is unreachable', 'Repository not found', 'not found', 'NOT FOUND', 'does not appear to be a git repository', 'fatal: x',
         '', 'ſ', 'K', 'not  found', 'timed  out', 'HTTP 4013', 'HTTP 403é']
OS_LINES = ['ID=ubuntu', 'ID="debian"', "ID='arch'", 'ID=Fedora', 'ID= rhel ', 'ID=opensuse-leap', 'ID_LIKE="rhel fedora"', 'ID_LIKE=suse',
            'ID=linuxmint', 'ID_LIKE="ubuntu debian"', 'ID=', 'ID="', 'ID=""', 'ID=\u00a0centos\u00a0', 'ID=SUSE', 'ID=opensuse', 'ID=opensus',
            'ID=centos\r', 'ID=arch linux', 'ID_LIKE=  ', 'NAME=x', ' ID=ubuntu', 'id=ubuntu', 'ID=debian"', 'ID="ubuntu', 'ID=\u3000arch', 'ID=ARCH',
            'ID_LIKE="Debian"', 'ID=ubuntu\u2028debian', 'ID=x\u0085arch', "ID='\"fedora'\"", 'ID=nixos', 'ID_LIKE=arch', 'ID=OpenSUSE-Tumbleweed',
            'ID=\tdebian ubuntu', 'ID_LIKE="centos rhel fedora"', 'ID=é', 'ID==debian', 'ID_LIKE', 'ID=x\u200bubuntu']
KEY_LINES = ['ssh-ed25519 AAAA user@h', '  ssh-rsa  BBB  c ', 'ecdsa AAA', 'onlyone', '', '\t', 'a\u00a0b', 'ssh-ed25519 AAAA other', 'k b\r',
             'The agent has no identities.', 'x\u2028y z', 'k\u0085 b', 'ssh-rsa BBB', '\u3000k\u3000b\u3000', 'k\u200bb c']
PUB_LINES = ['ssh-ed25519 AAAA me', 'ssh-rsa', 'ssh- x', 'ecdsa-sha2 AAA', 'sk-ssh x', 'sk- y', 'ssh-x\u00a0y', 'ssh-x\u2028y', 'rsa x',
             ' ssh-ed25519 A b ', '', '\r', '# comment', 'ssh-ed25519\ty', 'ssh-x\u0085y', 'SSH-rsa x', 'ecdsa-', 'sk-x\u200by', 'ssh-rsa  AAA',
             'ecdsa-sha2-nistp256 AAAA k@h']
PUB_NAMES = ['id_ed25519.pub', 'ID.PUB', 'x.Pub', 'id', 'a/b.pub', 'a\\b.pub', '.pub', 'x.pubx', 'é.pub', 'k.pub ', 'x.pu']


def gen_cases():
    r = random.Random(args.seed)
    cs = []
    # V: configValue
    for _ in range(args.random // 5):
        cs.append({'k': 'V', 'rec': run_rec(r, out=rand_text(r, SPACES + ['a', 'é', 'Lair ', 'x y'], r.choice([0, 1, 2, 4])))})
    # W: helperKind alone; T: readHttps
    for h in HELPERS:
        for sp in ['', ' ', '\u3000']:
            cs.append({'k': 'W', 'value': sp + h + sp})
    for _ in range(args.random):
        cs.append({'k': 'W', 'value': rand_helper(r)})
    for _ in range(args.random // 2):
        lines = [r.choice(HELPERS + ['', '', ' ', '\r', rand_helper(r)]) for _ in range(r.choice([0, 1, 2, 3, 5]))]
        out = '\n'.join(lines) + r.choice(['', '\n', '\r\n', '\n\n', '\r'])
        cs.append({'k': 'T', 'rec': run_rec(r, codes=(0, 0, 0, 0, 1, 'to', 'th'), out=out)})
    # S: readSsh
    for _ in range(args.random // 3):
        out = '\n'.join(r.choice(KEY_LINES) for _ in range(r.choice([0, 1, 2, 4, 7]))) + r.choice(['', '\n', '\r\n'])
        err = r.choice([None, None, None, 1, 2, 127, 'ETIMEDOUT', 'nocode'])
        cs.append({'k': 'S', 'found': r.random() < 0.9, 'err': err, 'stdout': out})
    # R: readGit
    for _ in range(args.random // 5):
        out = r.choice(['git version 2.44.0', 'GIT VERSION\t2.1', 'git version', 'git version ', 'git version2', ' git version 2 \n', 'git  version 2',
                        'git version\u00a0\u3000x y', '2.39.3 (Apple Git-146)', '', '\n', 'git version \u2028 9', 'git version\u0085 9', 'é'])
        cs.append({'k': 'R', 'rec': run_rec(r, codes=(0, 0, 0, 1, 'to', 'th'), out=out)})
    # U: readAuthor project part
    for _ in range(args.random // 3):
        outs = ['', ' ', 'Name', '\u3000', 'a@b', '\n']
        cs.append({'k': 'U', 'name': run_rec(r, out=r.choice(outs)), 'email': run_rec(r, out=r.choice(outs))})
    # H: remoteHost, serviceOf
    for sc in SCHEMES:
        for host in HOSTS:
            cs.append({'k': 'H', 'raw': sc + host + '/x', 'gh': r.sample(GH_HOSTS, r.choice([0, 1, 3]))})
    for host in HOSTS:
        for pre in USERS:
            cs.append({'k': 'H', 'raw': pre + host + ':o/r', 'gh': r.sample(GH_HOSTS, r.choice([0, 2]))})
    for _ in range(args.random * 2):
        cs.append({'k': 'H', 'raw': rand_url(r), 'gh': r.sample(GH_HOSTS, r.choice([0, 1, 2, 4]))})
    # C: readRemoteHosts (refresh); P: pickRemote
    pool = [rand_url(r) for _ in range(40)] + ['https://github.com/a', 'git@github.com:a', 'ssh://git@ssh.github.com:443/a', 'https://GitLab.com/x',
                                               'git@gitlab.com:x', 'https://h/x', 'C:\\x']
    for _ in range(args.random // 2):
        n = r.choice([0, 1, 1, 2, 3, 5, 8, 51, 53]) if r.random() < 0.97 else 55
        fl = []
        for _ in range(n):
            rec = run_rec(r, codes=(0, 0, 0, 0, 1, 'to'), out=remote_out(r, pool, r.choice([0, 1, 2, 3, 6])))
            fl.append(rec)
        cs.append({'k': 'C', 'folders': fl})
    targets = ['github.com', 'gitlab.com', 'h', 'c', 'ssh.github.com', '']
    two = [('remote.up.url https://github.com/a\nremote.origin.url git@github.com:b\n', 'github.com'),
           ('remote.origin.url git@github.com:b\nremote.up.url https://github.com/a\n', 'github.com'),
           ('remote.up.url https://github.com/a\nremote.fork.url git@github.com:b\r\nremote.origin.url https://gitlab.com/x\n', 'github.com'),
           ('remote.-x.url https://github.com/a\nremote.origin.url ssh://git@ssh.github.com:443/a\n', 'github.com'),
           ('remote.up.url https://h/x\nremote.origin.url https://h/y\u2029\nremote.origin.url C:\\x\n', 'h')]
    for out, host in two:
        for lead in (0, 1, 4):
            fl = [{'code': 0, 'out': 'remote.origin.url https://other/x\n'} for _ in range(lead)] + [{'code': 0, 'out': out}]
            cs.append({'k': 'P', 'folders': fl, 'host': host})
    for _ in range(args.random):
        n = r.choice([0, 1, 2, 4, 5, 9, 51]) if r.random() < 0.97 else 54
        fl = [run_rec(r, codes=(0, 0, 0, 0, 1, 'to'), out=remote_out(r, pool, r.choice([0, 1, 2, 4]))) for _ in range(n)]
        cs.append({'k': 'P', 'folders': fl, 'host': r.choice(targets + [str(remote_host_guess(x)) for x in pool[:6]])})
    # A: ghHostState
    for _ in range(args.random // 2):
        kind = r.choice(['ok', 'ok', 'ok', 'missing', 'old', 'error'])
        has, ok = r.random() < 0.8, r.random() < 0.7
        accts = [{'login': r.choice(['octo', 'bot', '', 'é']), 'active': r.random() < 0.5, 'state': 'success', 'tokenSource': r.choice(TOKENS)}
                 for _ in range(r.choice([0, 1, 2, 3]))]
        absent = r.random() < 0.15
        cs.append({'k': 'A', 'kind': kind, 'has': has, 'ok': ok, 'accounts': [] if absent else accts, 'absent': absent})
    # X: isGhHelper, transportOf, sameList
    small = ['a', 'b', '', 'A', 'é']
    for _ in range(args.random // 2):
        a = [r.choice(small) for _ in range(r.choice([0, 1, 2, 3]))]
        bb = list(a) if r.random() < 0.5 else [r.choice(small) for _ in range(r.choice([0, 1, 2, 3]))]
        cs.append({'k': 'X', 'value': r.choice(HELPERS + ['auth git-credential', 'auth  git-credential', 'AUTH GIT-CREDENTIAL', 'xauth git-credentialx', 'auth git-credentia']),
                   'url': r.choice(['https://x', 'HTTP://x', 'http:/x', 'ssh://x', ' https://x', 'httpss://x', 'https:/', 'http://', 'Https://', 'git@x:y', '']),
                   'a': a, 'b': bb})
    # K: classifyCheck
    for t in CHECK:
        cs.append({'k': 'K', 'code': 128, 'err': t, 'timedOut': False, 'overflow': False})
    for _ in range(args.random):
        err = ''.join(r.choice(CHECK) + r.choice(['\n', ' ', '', '\u2028', '\r', ': ']) for _ in range(r.choice([0, 1, 2, 3])))
        cs.append({'k': 'K', 'code': r.choice([0, 0, 1, 128, -1]), 'err': err, 'timedOut': r.random() < 0.15, 'overflow': r.random() < 0.1})
    # L: linuxGitCommand; I: installPlan
    for line in OS_LINES:
        cs.append({'k': 'L', 'text': line + '\n', 'fail': False})
    for _ in range(args.random // 2):
        cs.append({'k': 'L', 'text': '\n'.join(r.choice(OS_LINES) for _ in range(r.choice([0, 1, 2, 3, 5]))) + r.choice(['', '\n']), 'fail': r.random() < 0.05})
    for platform in ('darwin', 'win32', 'linux'):
        for tool in ('git', 'gh'):
            for brew in (False, True):
                for winget in (False, True):
                    for os_text, fail in (('ID=ubuntu\n', False), ('ID=nixos\n', False), ('', True), ('ID_LIKE=arch\n', False)):
                        cs.append({'k': 'I', 'platform': platform, 'tool': tool, 'brew': brew, 'winget': winget, 'text': os_text, 'fail': fail})
    # Y: agentKeys
    for _ in range(args.random // 3):
        cs.append({'k': 'Y', 'stdout': '\n'.join(r.choice(KEY_LINES) for _ in range(r.choice([0, 1, 2, 4, 8]))) + r.choice(['', '\n'])})
    # B: readPublicKey
    for _ in range(args.random // 2):
        lines = [r.choice(PUB_LINES) for _ in range(r.choice([1, 1, 2, 3]))]
        text = ''.join(l + r.choice(['\n', '\r\n', '\n\n', '']) for l in lines)
        cs.append({'k': 'B', 'name': r.choice(PUB_NAMES), 'isFile': r.random() < 0.9, 'size': r.choice([0, 100, 16384, 16385, 99999]), 'text': text})
    return cs


def remote_host_guess(u):
    """A plausible target: the lower-cased text between '//' (or start) and the next '/' or ':' (only to vary the P targets)."""
    t = u.strip().split('//')[-1].split('@')[-1]
    return re.split(r'[/:]', t)[0].lower()


def ssh_world(c):
    err = c['err']
    error = None if err is None else ({} if err == 'nocode' else {'code': err})
    return {'found': c['found'], 'exec': {'-l': {'error': error, 'stdout': c['stdout']}}}


def judge_case(c):
    k = c['k']
    if k == 'V':
        return {'k': k, 'world': {'runs': {'config --get x.y': c['rec']}}}
    if k == 'W':
        return {'k': k, 'value': c['value']}
    if k == 'T':
        return {'k': k, 'world': {'runs': {'config --get-all credential.helper': c['rec']}}}
    if k == 'S':
        return {'k': k, 'world': ssh_world(c)}
    if k == 'R':
        return {'k': k, 'world': {'runs': {'--version': c['rec']}}}
    if k == 'U':
        return {'k': k, 'world': {'runs': {'config --local --get user.name': c['name'], 'config --local --get user.email': c['email']}}}
    if k == 'H':
        return {'k': k, 'raw': c['raw'], 'gh': c['gh']}
    if k in ('C', 'P'):
        out = {'k': k, 'n': len(c['folders']), 'world': {'folders': {f'/p{i}': rec for i, rec in enumerate(c['folders'])}}}
        if k == 'P':
            out['host'] = c['host']
        return out
    if k == 'A':
        if c['kind'] != 'ok':
            auth = {'kind': c['kind']}
        else:
            hosts = {}
            if c['has']:
                entry = {'state': 'success' if c['ok'] else 'failure', 'login': 'x', 'tokenSource': 'keyring'}
                if not c['absent']:
                    entry['accounts'] = c['accounts']
                hosts['github.com'] = entry
            auth = {'kind': 'ok', 'hosts': hosts}
        return {'k': k, 'auth': auth, 'host': 'github.com'}
    if k == 'X':
        return {'k': k, 'value': c['value'], 'url': c['url'], 'a': c['a'], 'b': c['b']}
    if k == 'K':
        return {'k': k, 'code': c['code'], 'err': c['err'], 'timedOut': c['timedOut'], 'overflow': c['overflow']}
    if k == 'L':
        return {'k': k, 'world': {'text': c['text'], 'readFail': c['fail']}}
    if k == 'I':
        return {'k': k, 'platform': c['platform'], 'tool': c['tool'],
                'world': {'programs': {'brew': c['brew'], 'winget': c['winget']}, 'text': c['text'], 'readFail': c['fail']}}
    if k == 'Y':
        return {'k': k, 'world': {'programs': {'ssh-add': True}, 'exec': {'-L': {'error': None, 'stdout': c['stdout']}}}}
    if k == 'B':
        return {'k': k, 'name': c['name'], 'world': {'isFile': c['isFile'], 'size': c['size'], 'text': c['text']}}
    raise ValueError(k)


def folder_words(fl):
    return [str(len(fl)), *[t for rec in fl for t in (b(mapped(rec) == 0), hx(rec['out']))]]


def harness_line(c):
    k = c['k']
    if k == 'V':
        return f"V {mapped(c['rec'])} {hx(c['rec']['out'])}"
    if k == 'W':
        return f"W {hx(c['value'])}"
    if k == 'T':
        return f"T {mapped(c['rec'])} {hx(c['rec']['out'])}"
    if k == 'S':
        err = c['err']
        code = err if isinstance(err, int) else -9
        return f"S {b(c['found'])} {b(err is None)} {code} {hx(c['stdout'])}"
    if k == 'R':
        rec = c['rec']    # readGit reads ran.code itself (no time-out mapping); a throw gives no version
        return f"R {-1 if rec.get('throws') else rec['code']} {hx(rec['out'])}"
    if k == 'U':
        return f"U {mapped(c['name'])} {hx(c['name']['out'])} {mapped(c['email'])} {hx(c['email']['out'])}"
    if k == 'H':
        return ' '.join(['H', hx(c['raw']), hl(c['gh'])])
    if k == 'C':
        return ' '.join(['C', *folder_words(c['folders'])])
    if k == 'P':
        return ' '.join(['P', *folder_words(c['folders']), hx(c['host'])])
    if k == 'A':
        kind = {'ok': 'f', 'missing': 'm', 'old': 'o', 'error': 'e'}[c['kind']]
        accts = [t for a in c['accounts'] for t in (hx(a['login']), b(a['active']), hx(a['tokenSource']))]
        return ' '.join(['A', kind, b(c['has']), b(c['ok']), str(len(c['accounts'])), *accts])
    if k == 'X':
        return ' '.join(['X', hx(c['value']), hx(c['url']), hl(c['a']), hl(c['b'])])
    if k == 'K':
        return f"K {c['code']} {hx(c['err'])} {b(c['timedOut'])} {b(c['overflow'])}"
    if k == 'L':
        return f"L {hx('' if c['fail'] else c['text'])}"
    if k == 'I':
        return ' '.join(['I', c['platform'][0], 'g' if c['tool'] == 'git' else 'h', b(c['brew']), b(c['winget']), hx('' if c['fail'] else c['text'])])
    if k == 'Y':
        return f"Y {hx(c['stdout'])}"
    if k == 'B':
        return f"B {hx(c['name'])} {b(c['isFile'])} {c['size']} {hx(c['text'])}"
    raise ValueError(k)


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/gitsetpick.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    lair = lair_copy()
    (WORK / 'cases.json').write_text(json.dumps([judge_case(c) for c in cases]))
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    for cs, e in zip(cases, expect):
        assert not e.startswith('ERR'), (cs, e)
        cs['line'] = harness_line(cs)
        cs['want'] = e
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:90], r[0][:90]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'space_nbsp': ('if c == 194 && k + 1 < end && t[k + 1] == 160 { return 2; }', 'if false { return 2; }'),
    'space_feff': ('(c == 239 && d == 187 && e == 191)', '(c == 239 && d == 187 && e == 190)'),
    'space_before_3000': ('(a == 227 && d == 128 && c == 128)', '(a == 227 && d == 128 && c == 129)'),
    'line_end_2029': ('(t[k + 2] == 168 || t[k + 2] == 169)', '(t[k + 2] == 168)'),
    'config_untrimmed': ('if code == 0 && len(t) > 0 { return Some(string_from(t)); }', 'if code == 0 && len(t) > 0 { return Some(string_from(out)); }'),
    'helper_bang_kept': ('if len(first) > 0 && first[0] == 33 { return Helper::Other; }', ''),
    'helper_no_backslash': ('if p == 0 || t[p - 1] == 92 || t[p - 1] == 47 {', 'if p == 0 || t[p - 1] == 47 {'),
    'helper_greedy_exe': ('if eq_ci(t, e, ".exe") && name_end_ok(t, e + 4) { return Some(Span { a: a, b: e }); }', ''),
    'helper_end_quote': ('return t[k] == 34 || t[k] == 39 || space_at(t, k) > 0;', 'return t[k] == 34 || space_at(t, k) > 0;'),
    'helper_word_exe': ('if w >= 4 && eq_ci(first, w - 4, ".exe") { return helper_of(range(first, 0, w - 4)); }', ''),
    'helper_manager_ui': ('|| same_ci(named, "manager-ui")', ''),
    'helper_case': ('if same_ci(named, "store") { return Helper::Store; }', 'if string_eq(named, "store") { return Helper::Store; }'),
    'https_no_reset': ('        helper = None;\n        have = false;\n        plaintext = false;', '        helper = None;\n        have = false;'),
    'https_last_helper': ('        if !have {\n          helper = Some(h);', '        if true {\n          helper = Some(h);'),
    'https_keep_last_lf': ('    if end > 0 && out[end - 1] == 10 {\n      end = end - 1;', '    if false {\n      end = end - 1;'),
    'ssh_code_swap': ('if code == 2 { return SshOut { agent: Agent::NoAgent', 'if code == 3 { return SshOut { agent: Agent::NoAgent'),
    'ssh_blank_counted': ('      if s.b > s.a && keys < 1099511627776 { keys = keys + 1; }', '      if hi > lo && keys < 1099511627776 { keys = keys + 1; }'),
    'git_ws_optional': ('    if k > 11 { from = k; }', '    from = k;'),
    'author_128_one': ('if name_code == 128 || email_code == 128 ||', 'if name_code == 128 ||'),
    'author_both_timeout': ('(name_code == -1 && email_code == -1)', '(name_code == -1 || email_code == -1)'),
    'url_userinfo_slash': ('while j < len(u) && u[j] != 64 && u[j] != 47 && space_at(u, j) == 0\n    invariant p <= j', 'while j < len(u) && u[j] != 64 && space_at(u, j) == 0\n    invariant p <= j'),
    'url_bracket': ('    if k < len(u) && k > p + 1 { return Some(Span { a: p, b: k + 1 }); }', ''),
    'url_scheme_digit': ('(alpha(i64(u[i])) || (u[i] >= 48 && u[i] <= 57) || u[i] == 43', '(alpha(i64(u[i])) || u[i] == 43'),
    'scp_drive_len': ('return b - a > w || w == 4;', 'return b - a > w;'),
    'scp_no_lookahead': ('&& !(k + 2 < len(u) && u[k + 1] == 47 && u[k + 2] == 47)', ''),
    'host_ssh_github': ('if string_eq(host, "ssh.github.com")', 'if string_eq(host, "ssh.github.co")'),
    'host_bracket_strip': ('  if b > a && url[b - 1] == 93 { b = b - 1; }', ''),
    'service_ghe_suffix': ('if ends_with(host, ".ghe.com") { return Service::GithubEnterprise; }', ''),
    'service_azure_ssh': ('|| string_eq(host, "ssh.dev.azure.com")', ''),
    'counts_cap': ('fn remote_projects() -> usize { return 50; }', 'fn remote_projects() -> usize { return 51; }'),
    'counts_twice_per_folder': ('      Some(lf) => { fresh = lf != fo; },', '      Some(lf) => { fresh = true; },'),
    'counts_bad_folder': ('    if vec_get::<bool>(ok, f) {\n      let out: ref str = vec_get::<String>(outs, f);\n      let mut lo: usize = 0;\n      while lo <= len(out)\n        decreases len(out) + 1 - i64(lo)\n      {\n        let mut hi: usize = lo;\n        while hi < len(out) && out[hi] != 10\n          invariant lo <= hi && hi <= len(out)\n          decreases len(out) - i64(hi)\n        {\n          hi = hi + 1;\n        }\n        let mut s: usize = lo;',
                          '    if true {\n      let out: ref str = vec_get::<String>(outs, f);\n      let mut lo: usize = 0;\n      while lo <= len(out)\n        decreases len(out) + 1 - i64(lo)\n      {\n        let mut hi: usize = lo;\n        while hi < len(out) && out[hi] != 10\n          invariant lo <= hi && hi <= len(out)\n          decreases len(out) - i64(hi)\n        {\n          hi = hi + 1;\n        }\n        let mut s: usize = lo;'),
    'counts_space_first': ('        if s < hi && s > lo {', '        if s < hi {'),
    'gh_old_error': ('AuthKind::Old => { return GhHost { state: GhState::Absent', 'AuthKind::Old => { return GhHost { state: GhState::Error'),
    'gh_env_trim': ('let env: bool = env_token(a.token_source);', 'let env: bool = env_token(js_trimmed(a.token_source));'),
    'gh_keyring_case': ('!same_ci(src, "keyring")', '!string_eq(src, "keyring")'),
    'gh_enterprise_token': ('|| string_eq(s, "GH_ENTERPRISE_TOKEN")', ''),
    'gh_entry_state': ('if entry_ok { state = GhState::Fine; }', 'state = GhState::Fine;'),
    'transport_http': ('if eq_ci(url, 0, "http://") || ', 'if '),
    'pick_dash_kept': ('if out[nm.a] != 45 {', 'if true {'),
    'pick_first_not_origin': ('if string_eq(range(out, nm.a, nm.b), "origin") {', 'if false {'),
    'pick_cr_kept': ('        if end > lo && out[end - 1] == 13 { end = end - 1; }\n        match remote_line', '        match remote_line'),
    'pick_lazy_name': ('    if starts(t, e, ".url ") { return Some(Span { a: lo + 7, b: e }); }\n    e = e - 1;', '    if starts(t, e, ".url ") { return Some(Span { a: lo + 7, b: e }); }\n    if e > lo + 8 && starts(t, e - 1, ".url ") { e = e - 1; }\n    e = e - 1;'),
    'pick_line_end_ok': ('    if line_end_at(t, k) > 0 { return None; }', ''),
    'check_overflow': ('if overflow || (!timed_out && code == 0)', 'if (!timed_out && code == 0)'),
    'check_hostkey_line': ('        if line_end_at(t, k) > 0 { break; }\n        k = k + 1;\n      }\n    }\n    i = i + 1;\n  }\n  return false;\n}\n\n// /<head>', '        k = k + 1;\n      }\n    }\n    i = i + 1;\n  }\n  return false;\n}\n\n// /<head>'),
    'check_word_end': ('(k + 3 == len(t) || !is_word(i64(t[k + 3])))', 'true'),
    'check_403_only': ('(t[k + 2] == 49 || t[k + 2] == 51)', '(t[k + 2] == 51)'),
    'check_order': ('if has_ci(err, "remote host identification has changed") { return Check::HostkeyChanged; }', ''),
    'check_not_found': ('|| has_ci(err, "not found")', ''),
    'linux_first_line': ('      return Some(Span { a: a, b: b });\n    }\n    lo = hi + 1;', '    }\n    lo = hi + 1;'),
    'linux_quote_end': ('if b > a && (t[b - 1] == 34 || t[b - 1] == 39) { b = b - 1; }', ''),
    'linux_case': ('word = push_lower(move word, t, s, k);', 'word = push_s(move word, range(t, s, k));'),
    'linux_opensuse_prefix': ('starts(w, 0, "opensuse")', 'string_eq(w, "opensuse")'),
    'linux_like_first': ('  match os_value(os_release, "ID=") {', '  match os_value(os_release, "ID_LIKE=") {'),
    'install_brew_ignored': ('if brew { return InstallPlan', 'if true { return InstallPlan'),
    'install_gh_linux': ('if !git { return InstallPlan { kind: PlanKind::Page, text: string_from("https://github.com/cli/cli/blob/trunk/docs/install_linux.md") }; }', ''),
    'install_winget_text': ('" -e --source winget"', '" -e --source  winget"'),
    'same_prefix': ('if len(a) != len(b) { return false; }', 'if len(a) > len(b) { return false; }'),
    'agent_no_dedupe': ('    if fresh { out = push_text(move out, vec_get::<String>(all, i)); }', '    out = push_text(move out, vec_get::<String>(all, i));'),
    'agent_kind_only': ('if ke > s.a && k > bs && k - s.a < 1000000000 {', 'if ke > s.a && k - s.a < 1000000000 {'),
    'pub_backslash': ('if name[k] == 47 || name[k] == 92 { return false; }', 'if name[k] == 47 { return false; }'),
    'pub_size_cap': ('if !is_file || size > key_file_max() { return None; }', 'if !is_file || size >= key_file_max() { return None; }'),
    'pub_two_lines': ('      if have { return None; }', ''),
    'pub_no_space_ok': ('    return None;\n    },\n    None => { return None; },\n  }\n}', '    return Some(own_range(text, s.a, s.b));\n    },\n    None => { return None; },\n  }\n}'),
    'pub_sk_prefix': ('else if starts(text, s.a, "sk-") { p = 3; }', ''),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    killed = 0
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            killed += 1
            continue
        try:
            hits = len(diffs(exe, 'pruv', cases))
            how = 'detected (%d cases)' % hits if hits else 'SURVIVED'
        except RuntimeError as err:    # a contract panic in the runner is a kill too
            hits = 1
            how = 'detected (runner panic: %s)' % re.sub(r'\s+', ' ', err.args[0].split('panicked at')[-1])[:110]
        print(f'mutant {name}: {how}', flush=True)
        killed += hits > 0
        failed |= hits == 0
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    print(f'mutants: {killed}/{len(MUTANTS)} killed')
    return failed


def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return fns, sorted(types)
    h, p = shapes('hand/gitsetpick.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
        print('  counts', len(h[0]), len(p[0]), len(h[1]), len(p[1]))
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    cells = [('https_M', 'QH 2000', 300), ('https_L', 'QH 20000', 30), ('counts_M', 'QC 50 40', 100), ('counts_L', 'QC 50 400', 10),
             ('service_M', 'QS 2000', 2000), ('service_L', 'QS 20000', 200), ('pick_M', 'QP', 100), ('classify_M', 'QK 30', 300),
             ('agent_keys_M', 'QY 2000', 100), ('linux_tiny', 'QL', 200000), ('install_tiny', 'QI', 200000), ('pubkey_tiny', 'QB', 200000),
             ('gh_tiny', 'QA', 200000)]
    return [(name, {'line': line}, n) for name, line, n in cells]


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, cs, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [cs['line']], n)[0]
                    samples[lane].append((ans, list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:6], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(1 if main() else 0)
