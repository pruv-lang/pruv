#!/usr/bin/env python3
"""Run the LMAP-TE oracle (Lair dc75b4738), differential checks, mutants and smoke measurements."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
from llvm_lto import bench_link_args

LAIR_COMMIT = 'dc75b4738'
SOURCE = Path('src/remote/ssh-route.ts')
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ("user_65", "if n == 0 || n > 64 || text[0] == 45", "if n == 0 || n > 65 || text[0] == 45"),
    ("device_129", "if n == 0 || n > 128 { return false; }", "if n == 0 || n > 129 { return false; }"),
    ("reject_leading_zero", "if n == 0 || n > 5 { return None; }\n    let mut value", "if n == 0 || n > 5 || text[0] == 48 { return None; }\n    let mut value"),
    ("print_default_port", "if port != 22 {\n        out = string_push_str", "if port >= 22 {\n        out = string_push_str"),
    ("default_port", "let mut port: usize = 22;", "let mut port: usize = 23;"),
    ("omit_dedup", "if !duplicate { out = vec_push", "if route.port > 0 { out = vec_push"),
    ("emit_7_route_slots", "pub const MAX_ROUTES: i64 = 8;", "pub const MAX_ROUTES: i64 = 7;"),
    ("accept_percent_path", "b == 34 || b == 37 || b == 0", "b == 34 || b == 0"),
    ("ignore_tailscale_port", "Some(tailscale) => { return port == tailscale; }", "Some(tailscale) => { return false; }"),
    ("swap_batch_flag", "string_from(\"BatchMode=\"), input.batch_mode", "string_from(\"BatchMode=\"), !input.batch_mode"),
    ("skip_quote_escaping", "if b == 92 && n - i >= 2 && line[i + 1] == 34", "if b == 93 && n - i >= 2 && line[i + 1] == 34"),
    ("ignore_failed_unit", "string_eq(word, \"failed\")", "string_eq(word, \"dead\")"),
    ("drop_socket", "if string_eq(word, \"ssh.socket\")", "if string_eq(word, \"ssh.service\")"),
    ("ignore_launch_113", "if value == 113 { return OsState::Off; }", "if value == 114 { return OsState::Off; }"),
    ("drop_connection_reset", "contains_ci(stderr, \"Connection reset by\")", "contains_ci(stderr, \"Connection reset from\")"),
    ("ignore_rule_error", "if rule_error || unread {", "if unread {"),
    ("units_order", "    if service { units = vec_push::<SshUnit>(move units, SshUnit::Service); }\n    if sshd { units = vec_push::<SshUnit>(move units, SshUnit::Sshd); }\n",
     "    if sshd { units = vec_push::<SshUnit>(move units, SshUnit::Sshd); }\n    if service { units = vec_push::<SshUnit>(move units, SshUnit::Service); }\n"),
    ("blocked_sorted", "    if len(blocked) == 0 { return FirewallJudgement { firewall: Fw::Good",
     "    if len(blocked) == 3 && !rule_error && !unread {\n        let mut sorted: Vec<NetKind> = vec_new::<NetKind>();\n        sorted = vec_push::<NetKind>(move sorted, NetKind::Public);\n        sorted = vec_push::<NetKind>(move sorted, NetKind::Private);\n        sorted = vec_push::<NetKind>(move sorted, NetKind::Domain);\n        return FirewallJudgement { firewall: Fw::Blocked, blocked: move sorted };\n    }\n    if len(blocked) == 0 { return FirewallJudgement { firewall: Fw::Good"),
)

def run(args, env, check=True):
    return subprocess.run(list(map(str, args)), cwd=HERE, env=env, check=check,
                          capture_output=True, text=True, timeout=100)


def source_copy(arg, scratch, env):
    if arg:
        return arg.resolve()
    lair = env.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
    pinned = run(['git', '-C', lair, 'show', f'{LAIR_COMMIT}:{SOURCE}'], env)
    dest = scratch / 'lair' / SOURCE
    dest.parent.mkdir(parents=True)
    dest.write_text(pinned.stdout, encoding='utf8')
    return scratch / 'lair'


def judge(cases, source, scratch, env):
    path = scratch / 'inputs.json'
    path.write_text(json.dumps(cases), encoding='utf8')
    result = run(['node', HERE / 'judge.mjs', source, path], env, check=False)
    if result.returncode:
        raise RuntimeError(result.stderr)
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    assert len(rows) == len(cases)
    for case, (spec, lair, _) in zip(cases, rows):
        if spec != lair:
            assert case[0] in ('user','route','format','link','pairs','authorize','tunnel','command')
            assert any(ord(ch) > 127 for ch in json.dumps(case, ensure_ascii=False)), case[0]
    return rows


KEY = 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5'
ROUTES = ['me@box', 'me@box:22', 'me@box:00022', 'me@BOX', 'bad@a..b',
          'me@box:65535', 'me@box:0', 'Jane Doe@host:7', 'é@box']
OPTIONS = 'restrict,command="exit 0"'
KEY_LINES = [f'{OPTIONS} ssh-ed25519 A= lair-device:a demo', ' # human',
             'ssh-rsa BBB lair-device:b Name two', 'ssh-rsa AAAA human lair-device:a',
             'ecdsa-sha2-nistp256 //++ lair-device:a', 'ssh-rsa AAA= lair-device:a "é 🥝"',
             ' ssh-rsa === lair-device:b ', 'ssh-rsa OK lair-device:?']
MESSAGES = ['Host key verification failed', 'REMOTE HOST IDENTIFICATION HAS CHANGED', 'forwarding failed',
            'Address already in use', 'open failed', 'cannot listen to port', 'Could not request local forwarding',
            'Permission denied', 'Too many authentication failures', 'Connection refused', 'Unable to negotiate',
            'no matching key exchange', 'no matching host key type', 'no matching cipher', 'no matching MAC',
            'kex_exchange_identification', 'Connection closed by', 'Connection reset by', 'timed out', 'timeout', '']
CONNECT = ['me', 'box', r'C:\Users\a b\id', '/one/two', 22, True, False]


def fixed_cases():
    """Hand-picked boundaries, run before the generated cases and counted separately."""
    tunnel = ['me', 'box', '/x', '/y', 22, False, True, 1]
    cases = []
    for port in (0, 1, 22, 65535, 65536, 47881):
        cases += [['port', str(port)], ['format', 'me', 'box', port]]
        cases += [['tunnel', *tunnel, port, tp] for tp in (None, port)]
    cases += [['port', '022'], ['route', 'me@box:022']]
    cases += [['user', 'a' * n] for n in (64, 65)] + [['device', 'a' * n] for n in (128, 129)]
    routes = [f'a@h{i}' for i in range(9)]
    cases += [['link', routes[:n], '22', None, None] for n in (0, 1, 8, 9)]
    cases += [['link', [], None, '22', KEY]]
    cases += [['pairs', [['a', f'h{i}', 22] for i in range(n)], None, None, None] for n in (0, 1, 8, 9)]
    cases += [['authorize', key, 'a', 'n', 22, False] for key in (
        KEY, 'ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYA', 'ssh-rsa AAAAB3NzaC1yc2EA',
        'ssh-dss AAAAB3NzaC1kc3MA')]
    own = 'ssh-rsa AAAA lair-device:a one'
    cases += [['keys', ''], ['removed', '', 'a'], ['removed', own + '\n' + own, 'a'],
              ['keys', own + '\r\n' + own + '\r\n'], ['removed', own + '\r\nkeep\r\n', 'a']]
    cases += [['exit', False], ['exit', True]]
    names = ['ssh.socket', 'ssh.service', 'sshd.service']
    cases += [['units', '\n'.join(names)], ['units', 'other.service'], ['units', '\n'.join(reversed(names))]]
    rule = {'Enabled': 'True', 'Action': 'Allow', 'Profile': 'Private'}
    three = [{'NetworkCategory': name} for name in ('DomainAuthenticated', 'Private', 'Public')]
    firewall = lambda conns, rule, listed, error: ['firewall', {'profiles': conns, 'rule': rule, 'firewall': listed, 'ruleError': error}]
    cases += [firewall(three, None, None, False), firewall(three, None, [], False),
              firewall(three[:1], None, [], False), firewall(three, None, [{'Name': 'x'}], False),
              firewall(three, rule, [], False), firewall(three, None, [], True)]
    return cases


def gen_cases(seed, count):
    rng = random.Random(seed)
    users = ['', 'a', '-a', '.a', 'Jane Doe', 'Jane  Doe', ' a', 'a ', 'a\n', 'a\tb',
             'a'*64, 'a'*65, '최', 'é', '①', '🙂']
    hosts = ['box', 'a..b', '255.0.0.0', '256.0.0.0', 'a'*63, 'a'*64, '-h', 'a-', 'box.local.', '']
    keys = ['', KEY, KEY + ' note', 'ssh-rsa AAAAB3NzaC1yc2EA comment',
            KEY.replace(' ', '\u00a0'), KEY + ' note\u2003more', '\u00a0'+KEY, KEY+'\r\ncomment']
    routes = ROUTES + [f'a@h{i}' for i in range(14)] + [f'u@{host}' for host in hosts]
    cases = [['user', x] for x in users]
    cases += [['device', x] for x in users + ['x'*128, 'x'*129]]
    cases += [['port', x] for x in ('', '0', '00001', '00000', '65535', '65536', '123456', ' 22', '22\n', '1e2', '+2')]
    cases += [['route', x] for x in routes + ['@x', 'x@', 'x@@x', 'x@x:', 'a@x:1:22', 'localhost', 'a@x:22\n']]
    cases += [['format', u, h, p] for u in ['me','-a','é'] for h in ['box','a..b'] for p in (0,1,22,65535,65536)]
    cases += [['link', x, '00022', '65536', key] for x in ([], ROUTES, routes) for key in keys]
    cases += [['pairs', x, key, sp, tp] for x in ([], [['a', f'h{i}', 22+i] for i in range(10)],
              [['é','box',22],['Jane Doe','LOCAL',1],['x','?',22]]) for key in keys + [None, {'line':KEY}] for sp,tp in [(1,65535),(0,65536),(None,None)]]
    cases += [['quote', x] for x in ('', 'a'*1024, 'a'*1025, '🙂'*512, '🙂'*513, '/a b',
              r'C:\a b', r'\\server\share', r'1:\literal', r'foo\bar', '%a', 'a\r', 'a\n', 'a\0', 'a"')]
    cases += [['tunnel', *CONNECT, local, remote, tp] for local,remote,tp in
              ((1,2,None),(0,47881,None),(1,47881,None),(1,2,2),(1,2,3),(1,65536,None),(65535,65535,None))]
    cases += [['tunnel', user,'box','/x','/y',22,False,True,1,2,None] for user in users]
    cases += [['tunnel', 'me','box',path,'/y',22,False,True,1,2,None] for path in ['%', r'C:\a', r'\\host\a']]
    cases += [['command', *CONNECT, cmd] for cmd in ('','exit 0','å')]
    cases += [['command', user,'box','/x','/y',22,False,True,'exit 0'] for user in users]
    cases += [['exit', x] for x in (False, True)]
    cases += [['sanitize', x] for x in ('', '\0\x7f', '\t \u00a0\u2003\ufeff', 'a\0b', '🙂'*65, 'x'*65)]
    cases += [['authorize', key, id_, 'Ü\t🌙', port, win] for key in keys for id_ in ('a','?')
              for port in (0,22,47881) for win in (False,True)]
    cases += [['split', x] for x in ('', 'a b\tc', ' "a b" c ', r'a\" b', r'a\" "b c"', '"a b', 'é 🌙', OPTIONS)]
    cases += [['keys', x] for x in ['', *KEY_LINES, '\r\n'.join(KEY_LINES)+'\r\n']]
    cases += [['removed', x, id_] for x in ('','\n','\r\n'.join(KEY_LINES)+'\n',KEY_LINES[0],
                                           KEY_LINES[0]+'\r\n'+'a\r\n') for id_ in ('a','b','?')]
    cases += [['active', x] for x in ('','active','inactive','failed','activating','deactivating',
                                     'failed\r\n \u2003active\r\n','unknown','ACTIVE','active inactive')]
    cases += [['units', x] for x in ('','sshd.service enabled\nssh.socket static\nssh.service disabled',
                                     '\u00a0ssh.service\u2003enable', 'ssh.service.other', 'sshd.service\nsshd.service')]
    cases += [['launch', x] for x in (None,-1,0,1,113,114)]
    cases += [['failure', x] for x in MESSAGES + [x.upper() for x in MESSAGES] +
              ['Permission denied; forwarding failed; Host key verification failed','timeout; Connection reset by']]
    conns = [{'NetworkCategory':'Private','IPv4Connectivity':'Internet'}, {'NetworkCategory':'Public'},
             {'NetworkCategory':'DomainAuthenticated','IPv6Connectivity':'Internet'}]
    rule = {'Enabled':'TRUE','Action':'Allow','Profile':'pRIVATE,\u00a0domain'}
    profiles = [{'Name':'private','Enabled':False}, {'Name':'domain','Enabled':'FALSE'}]
    cases += [['firewall', {'profiles':cs,'rule':r,'ruleError':error,'firewall':fw}]
              for cs in ([], conns, conns[1], conns[1:2], conns+[conns[0]])
              for r in (None, rule, {**rule,'Profile':'Any'}, {**rule,'Enabled':True})
              for error in (False,True) for fw in (None, [], profiles[:1], profiles)]
    for _ in range(count):
        kind = rng.randrange(13)
        if kind == 0:
            cases.append(['user', ''.join(rng.choices('ab9-_ .\t🙂', k=rng.randrange(75)))])
        elif kind == 1:
            cases.append(['route', f'{rng.choice(users)}@{rng.choice(hosts)}:{rng.randrange(70000):05}'])
        elif kind == 2:
            cases.append(['link', rng.choices(routes, k=rng.randrange(30)), str(rng.randrange(70000)),
                          str(rng.randrange(70000)), rng.choice(keys)])
        elif kind == 3:
            cases.append(['port', str(rng.randrange(-9999,100000))])
        elif kind == 4:
            cases.append(['split', ''.join(rng.choices(' \\"é🌙\ta', k=rng.randrange(100)))])
        elif kind in (5,6):
            value = '\n'.join(rng.choices(KEY_LINES + ['', '\r'], k=rng.randrange(30)))
            cases.append(['keys',value] if kind == 5 else ['removed',value,rng.choice(['a','b','?'])])
        elif kind == 7:
            cases.append(['failure', '; '.join(rng.choices(MESSAGES,k=rng.randrange(8)))])
        elif kind == 8:
            cases.append(['active', '\n'.join(rng.choices(['active','inactive','bad','\u2003failed',''],k=rng.randrange(9)))])
        elif kind == 9:
            cases.append(['tunnel', rng.choice(users), rng.choice(hosts), '/a b', '/n',
                          rng.choice([0,22,65535]), True, False, rng.choice([0,1,65535]),
                          rng.choice([2,47881,65536]), rng.choice([None,2,3])])
        elif kind == 10:
            cases.append(['sanitize', ''.join(rng.choices('abZ\0\x7f🌙\u2003 \n',k=rng.randrange(100)))])
        elif kind == 11:
            cases.append(['units', '\n'.join(rng.choices(['ssh.service disabled',' sshd.service','x',' ssh.socket\tstatic'],k=rng.randrange(20)))])
        else:
            cases.append(['firewall', {'profiles':rng.choices(conns,k=rng.randrange(5)), 'rule':rule,
                                       'firewall':rng.choices(profiles,k=rng.randrange(5)), 'ruleError':rng.choice([True,False])}])
    return cases

def build(backend, scratch, env, root, *, count_allocations=False):
    scratch.mkdir()
    compiler = env.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')
    binding = scratch / 'solution.rs'
    llvm = backend == 'llvm'
    ir = scratch / 'solution.ll'
    args = [compiler, root, '--manifest', root.with_name('pruv.json'), '--backend', backend,
            '--proof-cache', scratch.parent / 'proof', '--module-cache', scratch.parent / 'modules',
            '--emit', 'll' if llvm else 'rs', '-o', ir if llvm else binding]
    if llvm:
        args += ['--rust-bindings', binding]
    result = run(args, env, check=False)
    if result.returncode:
        return None, (result.stdout + result.stderr).strip()
    rustc = env.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    link = []
    if llvm:
        link = ['--cfg', 'llvm', *bench_link_args(env.get('CLANG', 'clang'), ir, REPO / 'pruvc/runtime.c',
                                                 rustc=rustc)]
    main = scratch / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(binding))
                    .replace('@HAND@', str(HERE / 'hand/sshroute.rs')))
    exe = scratch / 'runner'
    linked = run([rustc,'--edition=2021','-O',main,'-o',exe,*link], env, check=False)
    if linked.returncode:
        return None, linked.stderr
    if count_allocations:
        counted = run([rustc, '--edition=2021', '-O', '--cfg', 'count_allocations',
                       main, '-o', scratch / 'alloc_runner', *link], env, check=False)
        if counted.returncode:
            return None, counted.stderr
    return exe, ''


def compare(exe, lane, path, expected, env):
    result = run([exe,'cases',lane,path],env,check=False)
    if result.returncode:
        raise RuntimeError(f'{lane} harness failed ({result.returncode}): {result.stderr}')
    actual = result.stdout.splitlines()
    assert len(actual) == len(expected), (lane,len(actual),len(expected))
    return [(i,a,b) for i,(a,b) in enumerate(zip(expected,actual)) if a != b]


def structure():
    """root.pruv against the hand: the same fns and types (with member names) in file order, and per fn the same count of
    loops, vector reservations and pushes. SshArgs is the one listed language-forced type (LMAPPLAN210-G1)."""
    def read(path):
        return re.sub(r'(?m)^\s*//[^\n]*', '', path.read_text())
    hand, root = read(HERE / 'hand/sshroute.rs'), read(HERE / 'root.pruv')

    def fns(src):
        found = list(re.finditer(r'^(?:pub )?fn (\w+)', src, re.M))
        ends = [m.start() for m in found[1:]] + [len(src)]
        return {m[1]: src[m.start():end] for m, end in zip(found, ends)}

    def types(src):
        return [(kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip()))
                for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S)]

    hf, rf = fns(hand), fns(root)
    ht, rt = types(hand), [t for t in types(root) if t[1] != 'SshArgs']
    diffs = 0
    if list(hf) != list(rf):
        diffs += 1
        print('fns differ:', 'hand only', [f for f in hf if f not in rf], 'Pruv only', [f for f in rf if f not in hf])
    if ht != rt:
        diffs += 1
        print('types differ:', set(ht) ^ set(rt))
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, hf[name])) for p in (r'\bwhile ', r'\bfor \w+ in ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, rf[name])) for p in (r'\bwhile ', r'\bfor \w+ in ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand while/for/reservations/pushes {h}, Pruv {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types; listed: SshArgs, Removed.removed i64)')
    return not diffs


def smoke_inputs():
    long_keys = '\r\n'.join(KEY_LINES[i % len(KEY_LINES)] for i in range(2000))
    return [
        ('parse_ssh_route-S', [['route',x] for x in ROUTES[:4]], 80000),
        ('parse_ssh_link-M', [['link',ROUTES+[f'me@h{i}' for i in range(12)],'22','32',KEY]], 18000),
        ('build_tunnel_args-S', [['tunnel',*CONNECT,10000,10001,None]], 20000),
        ('split_outside_quotes-M', [['split',' '.join([OPTIONS, r'a\" b', 'other']*50)]], 6000),
        ('parse_authorized_key_lines-L', [['keys',long_keys]], 200),
        ('remove_authorized_key_lines-L', [['removed',long_keys,'a']], 200),
        ('classify_ssh_failure-M', [['failure','ordinary diagnostic\n'*50+'Connection reset by peer']], 2500),
        ('parse_systemd_units-M', [['units','other.service masked\n'*80+'ssh.socket enabled\nssh.service disabled']], 6000),
    ]

def smoke(exe, backend, source, scratch, env, rounds):
    for cell, cases, calls in smoke_inputs():
        rows = judge(cases,source,scratch,env)
        path = scratch / 'smoke.txt'
        path.write_text(''.join(row[2]+'\n' for row in rows))
        observations = {'hand': [], 'port': []}
        for lane in observations:
            assert not compare(exe,lane,path,[row[0] for row in rows],env), (backend,cell,lane)
        for index in range(rounds):
            for lane in (('hand','port') if index % 2 == 0 else ('port','hand')):
                linux = sys.platform.startswith('linux')
                command = [exe,"perf",lane,path,calls]
                result = run(["/usr/bin/time","-v",*command] if linux else command,env,check=False)
                if result.returncode:
                    raise RuntimeError(result.stderr)
                if linux:
                    rss = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)",result.stderr)
                    if not rss:
                        raise RuntimeError("peak RSS unavailable: "+result.stderr)
                    observations[lane].append((int(result.stdout),int(rss[1])*1024))
                else:
                    elapsed, rss = map(int,result.stdout.splitlines())
                    observations[lane].append((elapsed,rss))
        hand, port = ([statistics.median(x) for x in zip(*observations[lane])] for lane in ('hand','port'))
        alloc_calls = min(calls, 100)
        # alloc_runner prints .., allocations, peak heap bytes
        (port_allocs, port_heap), (hand_allocs, hand_heap) = [tuple(map(int, run(
            [exe.with_name('alloc_runner'), 'perf', lane, path, alloc_calls], env).stdout.splitlines()[-2:]))
            for lane in ('port','hand')]
        print(f'rs/{backend} {cell} smoke: time {port[0]/hand[0]:.3f}x; RSS {port[1]/hand[1]:.3f}x '
              f'({int(port[0])}/{int(hand[0])} ns, {int(port[1])}/{int(hand[1])} B); '
              f'alloc/realloc calls {port_allocs}/{hand_allocs} over {alloc_calls} calls; '
              f'peak heap {port_heap}/{hand_heap} B', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only',choices=('cases','mutants','structure','perf'))
    parser.add_argument('--lair-copy',type=Path)
    parser.add_argument('--seed',type=int,default=1)
    parser.add_argument('--random',type=int,default=1000)
    parser.add_argument('--rounds',type=int,default=9)
    parser.add_argument('--compiler', type=Path)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('rounds must be positive and random must be nonnegative')
    if args.only == 'structure':
        return int(not structure())
    failed = args.only is None and not structure()
    work = HERE / 'work'
    work.mkdir(exist_ok=True)
    tempfile.tempdir = str(work)
    with tempfile.TemporaryDirectory(dir=work) as directory:
        scratch = Path(directory)
        env = dict(os.environ,TMPDIR=str(scratch))
        if args.compiler:
            env['PRUVC_RS'] = str(args.compiler.resolve())
        elif 'PRUVC_RS' not in env:
            env['PRUVC_RS'] = str(next((path for path in (
                REPO / 'pruvc-rs/target/release/pruvc',
                Path.home() / 'Projects/pruv/pruvc-rs/target/release/pruvc',
            ) if path.is_file()), REPO / 'pruvc-rs/target/release/pruvc'))
        if 'CLANG' not in env:
            for candidate in (Path('/opt/homebrew/opt/llvm/bin/clang'), Path('/usr/local/opt/llvm/bin/clang')):
                if candidate.is_file():
                    env['CLANG'] = str(candidate)
                    break
        source = source_copy(args.lair_copy,scratch,env)
        root = HERE/'root.pruv'
        if args.only != 'perf':
            fixed = fixed_cases()
            cases = fixed + gen_cases(args.seed,args.random)
            rows = judge(cases,source,scratch,env)
            expected = [row[0] for row in rows]
            packets = scratch/'packets.txt'
            packets.write_text(''.join(row[2]+'\n' for row in rows))
            print(f'{len(cases)} cases ({len(fixed)} fixed + {len(cases) - len(fixed)} generated) {dict(Counter(c[0] for c in cases))}; '
                  f'{sum(a != b for a,b,_ in rows)} known differences',flush=True)
        if args.only in (None,'cases','perf'):
            for backend in BACKENDS:
                try:
                    exe, error = build(backend,scratch/backend,env,root,count_allocations=args.only in (None,'perf'))
                    if error:
                        raise RuntimeError(error)
                    if args.only in (None,'cases'):
                        diffs = [(lane,*diff) for lane in ('hand','port') for diff in compare(exe,lane,packets,expected,env)]
                        print(f'rs/{backend} {len(cases)} cases, {len(diffs)} unexplained differences',flush=True)
                        for lane,i,expect,actual in diffs[:8]:
                            print(lane,i,cases[i],repr(expect),repr(actual))
                        failed |= bool(diffs)
                    if args.only in (None,'perf'):
                        smoke(exe,backend,source,scratch,env,args.rounds)
                except (OSError,RuntimeError,subprocess.SubprocessError,AssertionError) as error:
                    print(f'rs/{backend} failed: {error}',flush=True)
                    failed = True
        if args.only in (None,'mutants'):
            baseline, error = build('rust',scratch/'baseline',env,root)
            if error or compare(baseline,'port',packets,expected,env):
                raise RuntimeError(f'mutant baseline failed: {error}')
            original = root.read_text()
            folder = scratch/'mutant'
            folder.mkdir()
            shutil.copyfile(root.with_name('pruv.json'),folder/'pruv.json')
            killed = 0
            for name, old, new in MUTANTS:
                assert original.count(old) == 1, name
                mutant = folder/'root.pruv'
                body = original.replace(old,new)
                mutant.write_text(body)
                exe,error = build('rust',scratch/name,env,mutant)
                if error:
                    diagnostic = error.splitlines()[0]
                    if diagnostic.startswith("{") and json.loads(diagnostic).get("stage") == "verify":
                        status = "proof rejected: " + diagnostic
                        killed += 1
                    else:
                        status = "NOT RUN: " + error
                else:
                    diffs = compare(exe,'port',packets,expected,env)
                    status = f'killed by {len(diffs)} cases' if diffs else 'SURVIVED'
                    killed += bool(diffs)
                print(f'{name}: {status}',flush=True)
            print(f'mutants: {killed}/{len(MUTANTS)} killed')
            failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
