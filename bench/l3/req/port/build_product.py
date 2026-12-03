"""Build the synchronous product or an isolated single-site mutant."""
import os
import shutil
from pathlib import Path

PORT = Path(__file__).resolve().parent
WORK = PORT.parent / 'work/port'


def dependencies(run, rustc):
    cache = WORK / 'scenario/deps'
    cargo = shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
    run([cargo, 'build', '--offline', '--locked', '--release', '--manifest-path',
         PORT.parent / 'host/Cargo.toml', '--target-dir', cache])
    libdir = cache / 'release/deps'
    entry = libdir / 'libentry_effect.rlib'
    run([rustc, '-O', '--edition=2021', '--crate-type=rlib', '--crate-name=entry_effect',
         '--cfg', 'shared_ctx', PORT.parents[1]/'lib/hand/entry_root.rs', '-o', entry])
    return ['--extern', f'entry_effect={entry}', '-L', f'dependency={libdir}', '--extern', f'serde_json={next(libdir.glob("libserde_json-*.rlib"))}']


def build(g, run, deps, out, exe, root=PORT/'port.pruv', host=PORT/'scenario.rs'):
    out.mkdir(parents=True, exist_ok=True)
    os.environ['REQ_SCENARIO_DIR'] = str(PORT.parent)
    lib = out / 'libreqport_host.rlib'
    ext = f'reqport_host={lib}'
    run([g.RUSTC, '-O', '--edition=2021', '--crate-type=rlib', '--crate-name=reqport_host',
         host, *deps, '-o', lib])
    result = g.compile_pruv('rs', str(root), str(out), 'rust',
                            ['--rust-extern', ext, '--manifest', str(root.with_name('pruv.json'))])
    if result['rc']:
        raise RuntimeError(str(result['errors'] or result['stderr']))
    main = out / 'main.rs'
    main.write_text((PORT/'product.rs').read_text().replace('@SOL@', result['rs']))
    run([g.RUSTC, '-O', '--edition=2021', main, '--extern', ext, *deps, '-o', exe])


def llvm_blocker(g, root=PORT/'port.pruv'):
    """Compile the port for LLVM. Returns the compiler's rejection text when every error is a backend gap
    (`codegen/unsupported_type`, a language row in RESHAPE.md §3 REQ-LLVM-1), None when it compiles; raises on any
    other error. The LLVM product link is not wired until the port compiles (REQ-LLVM-2)."""
    out = WORK / 'llvm'
    out.mkdir(parents=True, exist_ok=True)
    result = g.compile_pruv('rs', str(root), str(out), 'llvm',
                            ['--rust-extern', f'reqport_host={out / "libreqport_host.rlib"}',
                             '--manifest', str(root.with_name('pruv.json'))])
    if not result['rc']:
        return None
    errors = result['errors']
    if errors and all(e.get('code') == 'unsupported_type' for e in errors):
        return '; '.join(f"{e.get('file', root.name)}:{e.get('line')}: {e.get('message')}" for e in errors)
    raise RuntimeError(str(errors or result['stderr']))
