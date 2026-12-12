// Run with PRUVC pointing at a release pruvc. Generate from the frozen
// Claude root with verification enabled, then link the same string adapter.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';

const cwd = fileURLToPath(new URL('.', import.meta.url));
const run = (command, args) => execFileSync(command, args, { cwd, stdio: 'inherit' });
const root = '../../bench/l3/claude/root.pruv';
mkdirSync(resolve(cwd, 'target'), { recursive: true });
run('rustc', ['--crate-type', 'rlib', '--crate-name', 'pruv_str', '--edition', '2021',
  '../../bench/l3/json/str_adapter/src/lib.rs', '-o', 'target/libpruv_str.rlib']);
run(process.env.PRUVC || 'pruvc', [root, '--manifest', root + '.json', '--backend', 'rust',
  '--emit', 'rs', '--rust-extern', 'pruv_str=target/libpruv_str.rlib', '-o', 'target/claude.rs']);
run('cargo', ['build', '--locked', '--release', '--target-dir', 'target']);
const lib = { darwin: 'libpruv_import.dylib', win32: 'pruv_import.dll', linux: 'libpruv_import.so' }[process.platform];
copyFileSync(resolve(cwd, 'target/release', lib), resolve(cwd, 'target/pruv.node'));
