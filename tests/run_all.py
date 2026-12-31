"""Run all regression tests.
python tests/run_all.py [--only must_reject|examples|runtime|g3_proof|g6_frontend|g6_proof|g9_frontend|g9_proof|g4_frontend|g4b_frontend|g4b_proof|g4_proof|g5_frontend|g5_reject|g5_proof|g10_frontend|g10_proof|g10_proc_frontend|g10_proc_proof|g10_async_frontend|g10_async_proof|g10_net_frontend|g10_net_proof|g7_frontend|g7_proof|s5_frontend|s5_proof|g8_frontend|g8_proof|l3_frontend|l3_proof|l3_abi|spec_trace|vacuity|check_generated|shim_edges]
                        [--backend rust|llvm|both]

group l3_abi (backend null rows): tests/l3/abi/check_raw_entries.py WORK --rs PATH checks manifest
raw_entries ("crate" / "unsafe"): text facts, rustc visibility / unsafe / privacy errors, panic poisoning of
pruv_raw::PruvStore. The l3_p09_* roots are ordinary must_reject rows. Row l3_abi/c_handle:
tests/l3/abi/check_c_handle.py WORK --rs PATH checks raw_entries "c" (pruv_c text against its golden, C probe c_probe.c).
Row l3_abi/proven_entries compares --proven-entries output and runs optimized Rust host probes.

group spec_trace (one backend null row): tests/spec_trace.py --only-py|--only-rs --py|--rs PATH checks that
every SPEC.md rule ID has passing accept/reject tests under tests/spec and every diagnostic code is in the SPEC.md table.

group vacuity (one backend null row): tests/vacuity/run.py checks reachability and old() with the selected compiler.

group check_generated (one backend null row): tests/check_generated.py fails when a generated shared-table file
(pruvc-rs/crates/pruv-core/src/shared_tables.rs, from pruvc/data/*.json by tools/gen_shared.py) is stale.

group shim_edges (one backend null row): tests/shim_edges.py --only-py|--only-rs --py|--rs PATH links, per edge, the
LLVM IR and Rust bindings of tests/shim_edges/*.pruv (the 7 G6 shim helper edges) with rustc -C link-dead-code.

group s5_proof: tests/s5/proof/*.pruv verifies in default, trust-callers and infer modes
with byte-identical Rust, LLVM IR and bindings erasure checks (one row checks both backends).

group g7_frontend / g7_proof: Rust rows generate and compile (run if main exists);
LLVM and dual-emission rows produce IR and Rust bindings after successful verification.

group l3_frontend (backend null rows): tests/l3/frontend/*.pruv (user predicates expanded in contracts) runs
like g10_frontend: both backends generate code in default, no-verify, trust-callers and infer modes.

group l3_proof (backend null rows): tests/l3/proof/*.pruv (header facts kept by constructors and mutators,
automatic result == expansion at code calls) must verify completely in default and infer modes; then both backends
generate code. The l3_hf_* roots are ordinary must_reject rows.

group g10_frontend (G10; backend null rows): tests/g10/frontend/*.pruv runs on both backends in
default, no-verify, trust-callers and infer modes. File programs exit 0 on both backends.
No inventory is needed for these flat roots.

group g10_proof (G10; backend null rows): tests/g10/proof/*.pruv runs on both backends in
default and infer modes, expecting both backends to generate code after a complete proof.
The g10_v_* roots are ordinary must_reject rows in default mode.

group g10_proc_frontend (G10 proc; backend null rows): tests/g10_proc/frontend/*.pruv runs on both backends in
default, no-verify, trust-callers and foreign-checks-off modes. The Rust backend generates every program
(exit 0) and the generated Rust must compile (rustc --emit=metadata); the LLVM backend
generates every program too (exit 0) in every mode. The g10p_* roots are ordinary must_reject rows in default mode.

group g10_proc_proof (G10 proc; backend null rows): tests/g10_proc/proof/*.pruv runs on both backends in default and
no-verify modes. Every program must verify completely (default mode); then the Rust backend generates (and the Rust must
compile) and the LLVM backend generates it too. The g10p_v_* roots are ordinary must_reject rows
(verify stage).

group g10_net_frontend (G10 net; backend null rows): tests/g10_net/frontend/*.pruv runs on both backends in
default, no-verify, trust-callers and foreign-checks-off modes. Every root type-checks (and, in default mode, verifies);
the Rust backend generates it (exit 0; the generated Rust must compile, rustc --emit=metadata) and
the LLVM backend generates it too (exit 0) in every mode. The g10n_* roots are ordinary must_reject rows
in default mode.

group g10_net_proof (G10 net; backend null rows): tests/g10_net/proof/*.pruv runs on both backends in default and
no-verify modes. Every program must verify completely (default mode); then the Rust backend generates (and the Rust must
compile) and the LLVM backend generates it too. The g10n_v_* roots are ordinary must_reject rows
(verify stage).

group runtime, G10 proc: tests/runtime/g10p_r*.pruv (+ .rs driver, .json; both backends, except
g10p_r17_requires_catch, whose catch_unwind driver stays "backends": ["rust"]; every exit-0 spec sets g6_drop_balance). The runner compiles the
fixture child tests/g10_proc/child.rs once into the work directory and passes its absolute path to the drivers in the
environment variable PRUV_PROC_CHILD; a g10p_ driver runs in a fresh temporary directory (like g10_). The spec field
"proc_hook" (string) sets the compile-time PRUV_PROC_TEST_HOOK (setup, setup_late, read1, read2, close, wait, kill: test-only fault
lines of the generated Process runtime; without it the generated code contains none). That the Python and Rust
compilers generate identical Rust is covered by tests/diff_compilers.py --only runtime, which compares the generated
bytes of every tests/runtime row with each compiler, the g10p rows included.

group runtime, G10 net: tests/runtime/g10n_r*.pruv (+ .rs driver, .json; both backends, except
g10n_r16_requires_catch, whose catch_unwind driver stays "backends": ["rust"]). The .rs driver starts its own loopback
peers (std::net, loopback addresses only) in threads and passes the port to the Pruv `pub fn`; there is no fixture program. The
spec field "net_hook" (string) sets the compile-time PRUV_NET_TEST_HOOK (accept, read, write, shutdown, connect_list: test-only fault
lines of the generated Socket / Listener runtime; without it the generated code contains none). A g10n_ driver runs in
the plain runtime environment.

groups g5_frontend / g5_reject (G5, inventory tests/g5/fixtures.json; rows have backend null): g5_frontend runs the roots of
tests/g5/frontend (flat files and <name>/root.pruv projects, copied to a new directory first) in modes no-verify and default.
Every fixture ("guard" and the G5-free compatibility fixture "ok") passes when pruvc exits 0 on the
Rust backend and then also on the llvm backend (in default mode the program must also verify). The G5 rejection roots tests/must_reject/g5_*.pruv
(sibling .json = stage/code) and tests/must_reject/g5_*/root.pruv are ordinary must_reject rows (default mode); group
g5_reject repeats every G5 rejection with --no-verify and --trust-callers (exclusivity is static in all modes).

group g5_proof (G5; backend null rows): the "proof" roots of tests/g5/fixtures.json (tests/g5/proof/*.pruv and
<name>/root.pruv projects, copied first) in default mode, and with --infer where the entry says "infer": true; a row passes
when verification succeeds completely and pruvc then generates the Rust source and the llvm IR (exit 0, no verify diagnostic). The verification rejections tests/must_reject/g5p_*.pruv ("proof_reject", sibling .json = stage/code)
are ordinary must_reject rows (default mode); g5_proof adds a --infer row for each one marked "infer": true.

group g4_proof (G4): tests/g4/proof/*/root.pruv from tests/g4/fixtures.json (default mode, backend null rows, each project
copied to a new directory first). A row passes when pruvc exits 0 (verification and Rust generation).

group g4_frontend (G4): tests/g4/frontend/*/root.pruv from tests/g4/fixtures.json (mode no-verify, backend null rows,
each project copied to a new directory first). A row passes when pruvc exits 0. The
tests/must_reject/g4_*/root.pruv projects are rows of the must_reject group (sample = the project's root.pruv; expected
stage/code in the sibling root.json).

G4 projects: tests/runtime/g4_*/ (listed in tests/g4/fixtures.json group "runtime") are runtime rows of project form:
root.pruv + companion modules, main.rs (the host driver, appended after `mod sol;` like tests/runtime/X.rs) and spec.json
(the fields of tests/runtime/X.json plus the optional "gen_absent": [strings] that must NOT occur in the generated Rust,
rust backend only). A runtime spec may list "extra_editions": [Rust editions] on which the host driver must also
type-check (it is built and run on 2021), and "gen_include": true writes the driver without `mod sol;`, with
"@GEN@" replaced by the path of the generated Rust (for a driver that include!s it at its crate root). The project is copied to a new work directory before it is compiled; the row sample is its root.pruv.
examples/g4_*/root.pruv (+ companions) are examples rows (default / no-verify / trust-callers). G4: their llvm rows run
for real; every G4 llvm row also checks the exported symbols of the .ll: the defined external symbols
must be exactly the host-entry `pruv_abi_*` symbols (runtime projects: spec.json "llvm_exports"; project examples: the
root `pub fn` names). The Rust compiler also exports a typed variant for each of these entries.
                        [--sample-prefix PATH] [--compiler py|rs] [--compiler-path PATH] [--ir-tool PATH]
                        [--list-rows [FILE]] [--compare-rows FILE]

groups g9_frontend / g9_proof (G9): tests/g9/frontend/*.pruv (mode no-verify, --no-verify) and tests/g9/proof/*.pruv
(mode default); rows have backend null. A g9_frontend row passes when pruvc
exits 0; g9_proof rows expect verification to pass and then exit 0.

group g3_proof (G3): tests/g3/proof/*.pruv must verify (mode "verify_only"). Rust compiles them normally;
Python runs tests/g3/verify_only.py because its code generator rejects generics. Adds reject twins
(tests/g3/reject/*.pruv + .json, mode "verify_reject") so a verifier that accepts too much fails the group.
Rows have group "g3_proof" and backend null.

--skip GROUP,...: leave these groups out (CI runs the runtime group in its own jobs); --compare-rows leaves them out too.

--list-rows [FILE]: build the job list (both backends by default), run nothing, and write one JSON row per line
  (sort_keys, sorted) to FILE (stdout if omitted); exit code 0. A row is {"sample", "backend", "flags", "mode", "group", "compiler"[, "name"][, "dup"]};
the row key is json.dumps(row, sort_keys=True). "group" is must_reject|examples|runtime (the --only value).
"mode" is default/no-verify/trust-callers/bad for examples rows, "spec_error" for a runtime row whose json
spec could not be read (flags null), and null otherwise (runtime rows are told apart by "flags" alone).
must_reject rows have "backend" null (the work does not depend on the backend). "name" is added only to rows
whose key would otherwise collide (and "dup" if even that collides).
--compare-rows FILE: run everything as usual, then compare FILE (a --list-rows output) with this run, using only
the saved rows whose (group, backend) pair occurs among this run's rows. Prints MISSING/EXTRA/FAIL row lines and
`rows: N saved (K outside this run's scope), M run, missing X, extra Y, failed Z`; exit code 1 if any
row is missing, extra or failed. If the saved compiler differs from this run's, the "compiler" field is ignored.
--list-rows and --compare-rows together: prints USAGE, exit code 2.
--cache-dir DIR: every pruvc() call also gets `--proof-cache DIR/proofs --module-cache DIR/modules`.
--verdicts FILE: after the run, write one sorted JSON line per pruvc() call key [source, backend, flags] with the list
of its verdicts [kind, sorted (stage, code, file, line, col) of its JSON diagnostics]; tests/pcache_check.py compares them.

--compiler/--compiler-path pick the compiler under test (tests/compiler_driver.py; default rs).
--ir-tool PATH: make .ll objects with `PATH obj IN.ll -o OUT.o -mcpu=native` and the runtime object with
`PATH runtime -o OUT.o --variant rust [--count-allocs]` instead of clang (default: clang as before).

Every test case is an independent job (name, ok, detail) run in a thread pool
(os.cpu_count() workers, or PRUV_TEST_JOBS); results are printed in the fixed original order as soon
as each one and all earlier ones are finished. runtime.c is compiled once per
variant and reused; every job uses its own work file names.

Optional runtime json field "contract_budget": N appends
["--contract-budget", str(N)] to the pruvc flags of every matrix row (labels unchanged).
G10 runtime fixtures run with a fresh temporary working directory per row, for relative file paths.
Optional runtime json field "ll_contains": [strings] (llvm backend only) must each occur in
the WHOLE generated .ll text (not just __pruv_body functions); "ll_absent" [strings] (G5) must each be absent from it.
G4 spec.json fields (llvm backend only unless stated): "llvm_exports" [symbols] (required for every G4 project, expanded
with typed variants for the Rust compiler), "bindings_contains" / "bindings_absent" [strings] (the generated Rust bindings),
"abi_manifest_contains" [strings] (the --abi-manifest JSON of the llvm row), "sig_equal": true (
A: every `pub fn` line of the llvm bindings equals the one the rust backend emits for the same flags), "llvm"
{fields} (overrides top-level fields of the llvm rows), "lto_symbols_absent" [exact symbol names] (under the
ThinLTO host link only, `nm` of the binary must not list them, i.e. the entries were inlined), and an optional main_llvm.rs next to main.rs (the llvm host driver; flat samples: T_llvm.rs next to T.rs).
tests/llvm_pending.txt (one repo-relative sample path per line, # comments): the llvm rows of the listed examples and
runtime samples expect pruvc exit 1 with a codegen/unsupported_type diagnostic (nothing is linked or run).
Optional runtime json field "alloc_adopted": N (with "alloc_balance", llvm rows): N runtime buffers move to the Rust
host and are freed by Rust, so the balance check expects allocs == frees + N. "alloc_taken": N: N
buffers the Rust host allocated are taken by a `take [u8]` entry and freed by the runtime (allocs + N == frees).
Optional runtime json field "bindings_rlib": true (llvm rows): the generated bindings are a separate rlib crate
`sol` (16 codegen units, so items land in separate archive members) linked with --extern, and without LTO the LLVM
object is linked from a static archive too: every link layout must resolve the host-view shims. "hv_strip_strong": true
(llvm rows): the bindings lose their strong `#[unsafe(no_mangle)]` host-view shims, so the module's weak forwarders call the
shims through the binding's shim table (a link that leaves the strong symbols out)."""
import concurrent.futures, glob, json, os, platform, re, shutil, signal, subprocess, sys, tempfile, threading, time

CPU_FLAG = "-mcpu=native" if platform.machine().lower() in ("arm64", "aarch64") else "-march=native"
BODY_DEF = re.compile(r"^define internal [^\n]*@([A-Za-z0-9_.$]+?)__pruv_body\(", re.M)


WORK_PREFIX = "pruvtests_"
STALE_NO_OWNER_SEC = 12 * 3600


def _pid_alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except OSError:
        return True
    return True


def sweep_stale_work():
    """Remove pruvtests_* work dirs left by runs that were killed before their finally ran (SIGKILL, timeouts).
    A dir is removed only when its .owner pid is gone; a dir without .owner (older runs) only when nothing at its
    top level changed for 12 hours. A reused pid keeps the dir (safe side)."""
    for d in glob.glob(os.path.join(tempfile.gettempdir(), WORK_PREFIX + "*")):
        if not os.path.isdir(d) or os.path.islink(d):
            continue
        try:
            with open(os.path.join(d, ".owner")) as f:
                pid = int(f.read().split()[0])
        except (OSError, ValueError, IndexError):
            try:
                newest = max([os.path.getmtime(d)] + [os.path.getmtime(os.path.join(d, e)) for e in os.listdir(d)])
            except OSError:
                continue
            if time.time() - newest >= STALE_NO_OWNER_SEC:
                shutil.rmtree(d, ignore_errors=True)
            continue
        if pid != os.getpid() and not _pid_alive(pid):
            shutil.rmtree(d, ignore_errors=True)


def _terminate(signum, frame):
    # turn SIGTERM/SIGHUP into the Ctrl+C path so the finally below removes WORK
    raise KeyboardInterrupt


def body_functions(text):
    """{mangled name: text of the `@name__pruv_body(` definition} from an .ll text."""
    out = {}
    for m in BODY_DEF.finditer(text):
        end = text.find("\n}", m.start())
        out[m.group(1)] = text[m.start(): end + 2 if end >= 0 else len(text)]
    return out


# G4 (docs/G4_SPEC.md 7, 13): defined symbols with external linkage of an .ll text (function definitions and global
# definitions without internal/private linkage; declarations and llvm.* metadata globals are not definitions).
EXT_FN_DEF = re.compile(r"^define (?!internal\b|private\b)[^\n@]*@([A-Za-z0-9_.$]+)\(", re.M)
EXT_GLOBAL_DEF = re.compile(r"^@([A-Za-z0-9_.$]+) = (?!internal\b|private\b|external\b|appending\b)", re.M)


def exported_symbols(text):
    """sorted names of the symbols an .ll text defines with external linkage"""
    names = set(EXT_FN_DEF.findall(text)) | set(EXT_GLOBAL_DEF.findall(text))
    return sorted(n for n in names if not n.startswith("llvm."))


def exports_problems(text, expected):
    """problems of the exported-symbol check: the defined external symbols must be exactly `expected` (a list of names,
    all `pruv_abi_*`: the host entries and their typed variants). Checked for every G4 llvm row (explicit expectations,
    not only compiler parity)."""
    got = exported_symbols(text)
    out = []
    stray = [n for n in got if not n.startswith("pruv_abi_")]
    if stray:
        out.append("non-entry external symbols %s" % stray)
    if got != sorted(expected):
        out.append("exported symbols %s != expected %s" % (got, sorted(expected)))
    return out


ROOT_PUB_FN = re.compile(r"^pub\s+fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*(<)?", re.M)


def llvm_entry_exports(names):
    """Add the typed variant of every raw entry for the Rust compiler."""
    if _driver().kind != "rs":
        return names
    return sorted(set(names) | {name + "__typed" for name in names if not name.endswith("__typed")})


def root_entry_exports(root_text, got):
    """Expected exports of the non-generic public functions in the project root."""
    names = ["pruv_abi_" + m.group(1) for m in ROOT_PUB_FN.finditer(root_text) if not m.group(2)]
    if _driver().kind == "rs":
        return llvm_entry_exports(names)
    return names + [g for g in got if g.endswith("__typed") and g[:-len("__typed")] in names]

# The harness already distributes cases across processes.
os.environ.setdefault("PRUV_JOBS", "1")

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.append(HERE)
import compiler_driver as CD  # noqa: E402
import llvm_lto  # noqa: E402

RUSTC = shutil.which("rustc") or os.path.expanduser("~/.cargo/bin/rustc")
CLANG = shutil.which("clang") or "/usr/bin/clang"
RUNTIME_C = os.path.join(ROOT, "pruvc/runtime.c")

DRIVER = None    # compiler_driver.Driver, set in main() (--compiler/--compiler-path)
IR_TOOL = None   # --ir-tool PATH: pruvc-ir-tool for .ll -> object and runtime object (None: clang)
WORK = None  # temp dir, set in main()
_rt_cache = {}  # (count_allocs, lto) -> (object path or None, error or None)
_rt_lock = threading.Lock()


def _driver():
    global DRIVER
    if DRIVER is None:
        DRIVER = CD.default_driver()
    return DRIVER


def _rs_tool_args(py_path_flag="--py"):
    """Compiler arguments for the tools that are Rust-only (pruvc/ is frozen).
    rs driver: --rs PATH. py driver (opt-in, never CI): --rs <default Rust binary> --vs-py [<py_path_flag> PATH],
    i.e. the tool's frozen py-vs-rs comparison."""
    d = _driver()
    if d.kind == "rs":
        return ["--rs", d.path]
    out = ["--rs", CD.make_driver("rs", None).path, "--vs-py"]
    return out + ([py_path_flag, d.path] if py_path_flag else [])


CACHE_FLAGS = []  # --cache-dir DIR: --proof-cache DIR/proofs --module-cache DIR/modules on every pruvc() call
VERDICTS = None  # --verdicts FILE: {call key: [verdict, ...]} of every pruvc() call (tests/pcache_check.py)
_verdicts_lock = threading.Lock()


def _verdict_text(s):
    """a path or flag with the per-run work dir and the checkout dir replaced by fixed tags"""
    s = str(s)
    for base, tag in ((WORK, "<work>"), (ROOT, "<root>")):
        if base:
            s = s.replace(base, tag)
    return s.replace(os.sep, "/")


def _record_verdict(src, flags, backend, c):
    """The verdict of one call: result kind and the sorted (stage, code, file, line, col) of every JSON diagnostic.
    Messages are left out (counterexample values are not part of the verdict)."""
    diags = set()
    for line in (c.stdout or "").splitlines():
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if isinstance(d, dict) and "code" in d:
            diags.add(tuple(_verdict_text(d.get(k)) for k in ("stage", "code", "file", "line", "col")))
    key = json.dumps([_verdict_text(src), backend, [_verdict_text(f) for f in flags]])
    with _verdicts_lock:
        VERDICTS.setdefault(key, []).append([c.kind, sorted(diags)])


def pruvc(src, out, flags=(), backend="rust", timeout=300):
    """Always passes --backend explicitly (pruvc.py default is rust, so this equals the old omitted form)."""
    d = _driver()
    c = d.run(d.argv(src, out, list(flags) + CACHE_FLAGS, backend), timeout=timeout).raise_if_timeout()
    if VERDICTS is not None:
        _record_verdict(src, flags, backend, c)
    return c


def pruvc_llvm(src, ll, rs, flags=()):
    """LLVM backend: writes IR to ll and Rust bindings to rs."""
    return pruvc(src, ll, ["--rust-bindings", rs] + list(flags), "llvm")


def runtime_object(count_allocs, lto=None):
    """runtime.c object for the variant, compiled once (thread-safe). Returns (path, error).
    With --ir-tool: `IR_TOOL runtime -o OUT.o --variant rust [--count-allocs]`; with an LTO plan: ThinLTO bitcode;
    else clang."""
    with _rt_lock:
        key = (count_allocs, bool(lto))
        if key not in _rt_cache:
            rt_o = os.path.join(WORK, "runtime%s%s.o" % ("_count" if count_allocs else "", "_lto" if lto else ""))
            if lto:
                err = llvm_lto.bitcode(lto["clang"], RUNTIME_C, rt_o, ["-std=c11", "-DPRUV_RUST_ALLOCATOR"] +
                                       (["-DPRUV_COUNT_ALLOCS"] if count_allocs else []))
                _rt_cache[key] = (None, err) if err else (rt_o, None)
                return _rt_cache[key]
            if IR_TOOL:
                cmd = [IR_TOOL, "runtime", "-o", rt_o, "--variant", "rust"] + (["--count-allocs"] if count_allocs else [])
                label = "pruvc-ir-tool (runtime)"
            else:
                extra = ["-DPRUV_COUNT_ALLOCS"] if count_allocs else []
                cmd = [CLANG, "-O2", CPU_FLAG, "-std=c11", "-DPRUV_RUST_ALLOCATOR"] + extra + ["-c", RUNTIME_C, "-o", rt_o]
                label = "clang (runtime.c)"
            try:
                c = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
                if c.returncode != 0:
                    _rt_cache[key] = (None, label + ": " + (c.stderr or c.stdout)[-400:])
                else:
                    _rt_cache[key] = (rt_o, None)
            except subprocess.TimeoutExpired:
                _rt_cache[key] = (None, label + ": timeout")
            except OSError as e:
                _rt_cache[key] = (None, label + ": cannot execute: %s" % e)
        return _rt_cache[key]


_proc_child = {}   # "r" -> (absolute path or None, error or None)
_proc_child_lock = threading.Lock()


def proc_child():
    """G10 proc: tests/g10_proc/child.rs compiled once into the work directory (thread-safe). Returns (absolute
    path, error); the g10p runtime drivers get the path in PRUV_PROC_CHILD."""
    with _proc_child_lock:
        if "r" not in _proc_child:
            exe = os.path.join(WORK, "proc_child" + (".exe" if os.name == "nt" else ""))
            try:
                c = subprocess.run([RUSTC, "-O", "--edition", "2021", os.path.join(ROOT, "tests", "g10_proc", "child.rs"),
                                    "-o", exe], capture_output=True, text=True, timeout=300)
                _proc_child["r"] = (os.path.abspath(exe), None) if c.returncode == 0 else \
                    (None, "rustc (proc child): " + c.stderr[-400:])
            except (OSError, subprocess.TimeoutExpired) as e:
                _proc_child["r"] = (None, "rustc (proc child): %r" % e)
        return _proc_child["r"]


def llvm_objects(ll, stem, work, count_allocs=False):
    """gen.ll to an object in work (clang, or `IR_TOOL obj IN.ll -o OUT.o -mcpu=native` with --ir-tool);
    runtime object is shared. Returns (rustc link args, error or None)."""
    gen_o = os.path.join(work, stem + "_gen.o")
    lto = {} if IR_TOOL else llvm_lto.plan(RUSTC, CLANG)
    if "clang" in lto:   # ThinLTO bitcode + linker-plugin-lto (tests/llvm_lto.py)
        err = llvm_lto.bitcode(lto["clang"], ll, gen_o, cpu=lto.get("cpu"))
        if err:
            return [], err
        rt_o, err = runtime_object(count_allocs, lto)
        return ([], err) if err else (llvm_lto.link_args(lto, [gen_o, rt_o]), None)
    if IR_TOOL:
        cmd, label = [IR_TOOL, "obj", ll, "-o", gen_o, "-mcpu=native"], "pruvc-ir-tool (gen.ll)"
    else:
        # No LTO, so the raw and `__typed` entries share one body (as tests/llvm_lto.py does)
        shared = os.path.join(work, stem + "_gen_shared.ll")
        err = llvm_lto.share_entry_bodies(llvm_lto.ir_tool(DRIVER.path if DRIVER and DRIVER.kind == "rs" else None), ll, shared)
        if err:
            return [], err
        cmd, label = [CLANG, "-O2", CPU_FLAG, "-Wno-override-module", "-c", shared, "-o", gen_o], "clang (gen.ll)"
    try:
        c = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
    except OSError as e:
        return [], label + ": cannot execute: %s" % e
    if c.returncode != 0:
        return [], label + ": " + (c.stderr or c.stdout)[-400:]
    rt_o, err = runtime_object(count_allocs)
    if err:
        return [], err
    return ["-C", "link-arg=" + gen_o, "-C", "link-arg=" + rt_o], None


def bindings_rlib(gen, key, work, link, externs):
    """"bindings_rlib": the bindings as their own rlib crate `sol` (16 codegen units) and, without LTO, the
    LLVM object (link-arg *_gen.o) inside a static archive. Returns (rustc link args, error or None)."""
    lto = [a for a in link if a == "linker-plugin-lto"]
    lib = os.path.join(work, "libsol_%s.rlib" % key)
    r = subprocess.run([RUSTC, "-O", "--edition", "2021", "--crate-type", "rlib", "--crate-name", "sol",
                        "-C", "codegen-units=16", gen, "-o", lib] + externs + (["-C", "linker-plugin-lto"] if lto else []),
                       capture_output=True, text=True, timeout=300)
    if r.returncode != 0:
        return [], "rustc (bindings rlib): " + r.stderr[-400:]
    out = list(link)
    if not lto and shutil.which("ar"):
        for i, a in enumerate(out):
            if a.startswith("link-arg=") and a.endswith("_gen.o"):
                ar = os.path.join(work, "lib%s_gen.a" % key)
                if os.path.exists(ar):
                    os.remove(ar)
                c = subprocess.run(["ar", "rcs", ar, a[len("link-arg="):]], capture_output=True, text=True)
                if c.returncode != 0:
                    return [], "ar: " + c.stderr[-400:]
                out[i] = "link-arg=" + ar
    return out + ["--extern", "sol=" + lib], None


def rel_sample(p):
    return os.path.relpath(p, ROOT).replace(os.sep, "/")


_pending = None  # set of repo-relative sample paths from tests/llvm_pending.txt (read once)


def llvm_pending():
    """Sample paths whose llvm rows expect a codegen/unsupported_type rejection (empty set if the file is missing)."""
    global _pending
    if _pending is None:
        found = set()
        try:
            with open(os.path.join(HERE, "llvm_pending.txt"), encoding="utf-8") as fh:
                for line in fh:
                    line = line.strip()
                    if line and not line.startswith("#"):
                        found.add(line)
        except OSError:
            pass
        missing = sorted(x for x in found if not os.path.exists(os.path.join(ROOT, x)))
        if missing:  # a stale or misspelled entry must not be ignored silently
            raise RuntimeError("tests/llvm_pending.txt lists missing files: %s" % missing)
        _pending = found  # assigned only when complete (jobs run in threads)
    return _pending


def pending_result(c):
    """(ok, detail) for a pruvc run of a pending sample: exit 1 and a stage=codegen code=unsupported_type diagnostic."""
    diags = []
    layer_ok = False   # the message must name the llvm codegen layer (driver guard, not some other rejection)
    for line in c.stdout.splitlines():
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if isinstance(d, dict):
            diags.append((d.get("stage"), d.get("code")))
            if d.get("code") == "unsupported_type" and "the llvm codegen layer" in (d.get("message") or ""):
                layer_ok = True
    ok = c.returncode == 1 and ("codegen", "unsupported_type") in diags and layer_ok
    return ok, "pending: exit %d (expected 1), diagnostics %s (expected codegen/unsupported_type) %s" % (
        c.returncode, diags, c.stderr)


def safe(name, fn, row=None):
    """Wrap a job body so that it always returns (name, ok, detail).
    row: {"sample", "backend", "flags", "mode"} describing this test row (stored as job.row)."""
    def job():
        try:
            ok, detail = fn()
            return (name, ok, detail)
        except subprocess.TimeoutExpired:
            return (name, False, "timeout")
        except Exception as e:
            return (name, False, repr(e))
    job.row = dict(row) if row else None
    job.name = name
    return job


def must_reject_jobs():
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests/must_reject/*.pruv"))):
        name = "must_reject/" + os.path.basename(f)

        jf0 = os.path.splitext(f)[0] + ".json"
        flags = []
        if os.path.exists(jf0):
            try:
                fl = json.load(open(jf0)).get("flags")
            except (OSError, ValueError, AttributeError):
                fl = None
            if isinstance(fl, list) and all(isinstance(x, str) for x in fl):
                flags = list(fl)

        def fn(f=f, flags=flags):
            stem = os.path.splitext(os.path.basename(f))[0]
            t0 = time.monotonic()
            c = pruvc(f, os.path.join(WORK, "mr_%s.rs" % stem), flags)
            secs = time.monotonic() - t0
            ok = c.returncode == 1
            detail = "exit %d (expected 1) %s" % (c.returncode, c.stdout + c.stderr)
            jf = os.path.splitext(f)[0] + ".json"
            if ok and os.path.exists(jf):
                want = json.load(open(jf))
                diags = []
                for line in c.stdout.splitlines():
                    try:
                        d = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(d, dict):
                        diags.append(d)
                ok = any(all(d.get(k) == want.get(k) for k in ("stage", "code", "line", "col", "message", "fix") if k in want)
                         for d in diags)
                detail = "expected stage=%s code=%s; got %s" % (
                    want.get("stage"), want.get("code"),
                    [(d.get("stage"), d.get("code")) for d in diags])
                cex = want.get("cex_contains")  # optional: every string must appear in the diagnostic output text
                if ok and isinstance(cex, list):
                    text = c.stdout + c.stderr
                    missing = [s for s in cex if isinstance(s, str) and s not in text]
                    if missing:
                        ok = False
                        detail = "cex_contains missing %s in %s" % (missing, text[-600:])
                lim = want.get("max_seconds")  # optional time bound on the rejection
                if ok and isinstance(lim, (int, float)) and secs > lim:
                    ok = False
                    detail = "rejected in %.1f s (max_seconds %s)" % (secs, lim)
            return ok, detail
        jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None, "flags": list(flags), "mode": None,
                                     "group": "must_reject"}))
    return jobs + g4_reject_jobs()


def _g4():
    """tests/g4/projects.py (project fixtures); imported lazily"""
    if HERE not in sys.path:
        sys.path.insert(0, HERE)
    import importlib
    return importlib.import_module("g4.projects")


def g4_reject_jobs():
    """G4: tests/must_reject/g4_*/root.pruv (project directories; companion modules are not roots). The project is
    copied to a new work directory first, so the run also shows that nothing depends on the original location; the
    expected stage/code come from the project's root.json."""
    jobs = []
    P = _g4()
    # G5/G8, L3 visibility, LLVM ABI and entry rejections follow the same convention.
    for f in sorted(glob.glob(os.path.join(ROOT, "tests/must_reject/g[458]_*/root.pruv")) +
                    glob.glob(os.path.join(ROOT, "tests/must_reject/l3_*/root.pruv")) +
                    glob.glob(os.path.join(ROOT, "tests/must_reject/lg[35]_*/root.pruv"))):
        rel = rel_sample(f)
        name = "must_reject/" + rel[len("tests/must_reject/"):]
        proj = os.path.basename(os.path.dirname(f))
        jf = os.path.join(os.path.dirname(f), "root.json")
        flags = []
        want = {}
        if os.path.exists(jf):
            try:
                want = json.load(open(jf))
            except (OSError, ValueError):
                want = {}
            fl = want.get("flags") if isinstance(want, dict) else None
            if isinstance(fl, list) and all(isinstance(x, str) for x in fl):
                flags = list(fl)

        def fn(f=f, proj=proj, want=want, flags=flags):
            root = P.copy_project(f, os.path.join(WORK, "g4mr_" + proj))
            backends = ("llvm",) if proj.startswith("lg3_") else (
                ("rust", "llvm") if proj.startswith(("g8_", "l3_")) else ("rust",))
            for backend in backends:
                c = pruvc(root, os.path.join(WORK, "g4mr_%s_%s.out" % (proj, backend)), flags, backend)
                if c.returncode != 1:
                    return False, "exit %d (expected 1) %s" % (c.returncode, c.stdout + c.stderr)
                diags = []
                for line in c.stdout.splitlines():
                    try:
                        d = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(d, dict):
                        diags.append(d)
                ok = any(d.get("stage") == want.get("stage") and d.get("code") == want.get("code")
                         and all(d.get(k) == want[k] for k in ("file", "line", "col", "message") if k in want)
                         for d in diags)
                detail = "expected stage=%s code=%s file=%s; got %s" % (
                    want.get("stage"), want.get("code"), want.get("file"),
                    [(d.get("stage"), d.get("code"), d.get("file")) for d in diags])
                if not ok:
                    return False, backend + ": " + detail
            return True, ""
        jobs.append(safe(name, fn, {"sample": rel, "backend": None, "flags": list(flags), "mode": None,
                                     "group": "must_reject"}))
    return jobs


# G4 (docs/G4_SPEC.md 10): guard switch for explicit-mode programs. Both backends lower them, so it is off and the rows
# expect exit 0.
G4_GUARD = False
G4_GUARD_CODE = "unsupported_type"
G4_GUARD_LAYER = "G4 modules and visibility"


def g4_frontend_jobs(group="g4_frontend", modes=(("no-verify", ["--no-verify"]),)):
    """tests/g4/frontend/*/root.pruv (listed in tests/g4/fixtures.json); rows have backend null. Each project is copied
    to a new directory first (relocation: the relative tree and the root basename must be all that matters)."""
    jobs = []
    P = _g4()
    for e in P.frontend():
        f = os.path.join(ROOT, *e["root"].split("/"))
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, e["name"], mode)

            def fn(f=f, flags=flags, mode=mode, nm=e["name"]):
                root = P.copy_project(f, os.path.join(WORK, "g4fe_%s_%s" % (nm, mode)))
                c = pruvc(root, os.path.join(WORK, "g4fe_%s_%s.rs" % (nm, mode)), flags)
                text = c.stdout + c.stderr
                if G4_GUARD:
                    ok = c.returncode == 1 and G4_GUARD_CODE in text and G4_GUARD_LAYER in text
                    return ok, "pruvc exit %d (expected 1 with the G4 guard %s / %r) %s" % (
                        c.returncode, G4_GUARD_CODE, G4_GUARD_LAYER, text[-400:])
                return c.returncode == 0, "pruvc exit %d (expected 0) %s" % (c.returncode, text[-400:])
            jobs.append(safe(name, fn, {"sample": e["root"], "backend": None, "flags": flags, "mode": mode,
                                         "group": group}))
    if group == "g4_frontend":
        def lib_checks():
            c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g4/check_lib.py"), WORK] +
                               ["--rs" if _driver().kind == "rs" else "--py", _driver().path],
                               capture_output=True, text=True, timeout=300)
            return c.returncode == 0, c.stdout + c.stderr
        jobs.append(safe("g4_frontend/lib", lib_checks,
                         {"sample": "tests/g4/check_lib.py", "backend": None, "flags": [],
                          "mode": "lib", "group": "g4_frontend"}))
    return jobs


def g4b_frontend_jobs():
    """G4b-1 (docs/G4B_SPEC.md 8): tests/g4b/check_pkg.py, one row; backend null."""
    def pkg_checks():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g4b/check_pkg.py"), WORK] +
                           ["--rs" if _driver().kind == "rs" else "--py", _driver().path],
                           capture_output=True, text=True, timeout=1200)
        return c.returncode == 0, c.stdout + c.stderr
    def trust_checks():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g4b/check_trust.py"), WORK] +
                           _rs_tool_args(None),
                           capture_output=True, text=True, timeout=1200)
        return c.returncode == 0, c.stdout + c.stderr
    return [safe("g4b_frontend/pkg", pkg_checks,
                 {"sample": "tests/g4b/check_pkg.py", "backend": None, "flags": [],
                  "mode": "pkg", "group": "g4b_frontend"}),
            safe("g4b_frontend/trust", trust_checks,
                 {"sample": "tests/g4b/check_trust.py", "backend": None, "flags": [],
                  "mode": "trust", "group": "g4b_frontend"})]


def l3_abi_jobs():
    """L3 ABI probes for raw entries, C handles and checked-length Rust entries."""
    def abi_check(name):
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/l3/abi", name), WORK] +
                           _rs_tool_args(),
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    return [safe("l3_abi/raw_entries", lambda: abi_check("check_raw_entries.py"),
                 {"sample": "tests/l3/abi/check_raw_entries.py", "backend": None, "flags": [],
                  "mode": "raw_entries", "group": "l3_abi"}),
            safe("l3_abi/c_handle", lambda: abi_check("check_c_handle.py"),
                 {"sample": "tests/l3/abi/check_c_handle.py", "backend": None, "flags": [],
                  "mode": "c_handle", "group": "l3_abi"}),
            safe("l3_abi/proven_entries", lambda: abi_check("check_proven_entries.py"),
                 {"sample": "tests/l3/abi/check_proven_entries.py", "backend": None,
                  "flags": ["--proven-entries"], "mode": "proven_entries", "group": "l3_abi"})]


def g4b_proof_jobs():
    """G4b-3 (docs/G4B_SPEC.md 8): tests/g4b/check_cache.py, one row; PR1 (7.8): tests/g4b/check_module_cache.py,
    one row; backend null."""
    def cache_checks(script="check_cache.py"):
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g4b", script), WORK] +
                           _rs_tool_args(),
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    def module_checks():
        # G4B_SPEC 7.8: this run's compiler only
        k = _driver().kind
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g4b/check_module_cache.py"), WORK,
                            "--" + k, _driver().path, "--only", k],
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    return [safe("g4b_proof/cache", cache_checks,
                 {"sample": "tests/g4b/check_cache.py", "backend": None, "flags": [],
                  "mode": "cache", "group": "g4b_proof"}),
            safe("g4b_proof/fn_cache", lambda: cache_checks("check_fn_cache.py"),
                 {"sample": "tests/g4b/check_fn_cache.py", "backend": None, "flags": [],
                  "mode": "fn_cache", "group": "g4b_proof"}),
            safe("g4b_proof/module_cache", module_checks,
                 {"sample": "tests/g4b/check_module_cache.py", "backend": None, "flags": [],
                  "mode": "module_cache", "group": "g4b_proof"})]


def spec_trace_jobs():
    """tests/spec_trace.py with this run's compiler, one row; backend null."""
    def trace_checks():
        k = _driver().kind
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/spec_trace.py"), "--only-" + k,
                            "--" + k, _driver().path, "--work", os.path.join(WORK, "spec_trace")],
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    return [safe("spec_trace/trace", trace_checks,
                 {"sample": "tests/spec_trace.py", "backend": None, "flags": [],
                  "mode": "trace", "group": "spec_trace"})]


def vacuity_jobs():
    """Run the vacuity cases with this run's compiler, one row; backend null."""
    def vacuity_checks():
        drv = _driver()
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/vacuity/run.py"),
                            "--compiler", drv.kind, "--compiler-path", drv.path],
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    return [safe("vacuity/cases", vacuity_checks,
                 {"sample": "tests/vacuity/run.py", "backend": None, "flags": [],
                  "mode": "vacuity", "group": "vacuity"})]


def check_generated_jobs():
    """tests/check_generated.py: generated shared tables are up to date; one row; backend null."""
    def generated_checks():
        k = _driver().kind
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/check_generated.py"), "--only-" + k,
                            "--" + k, _driver().path, "--work", os.path.join(WORK, "check_generated")] +
                           ([] if k == "rs" else ["--vs-py"]),
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    return [safe("check_generated/tables", generated_checks,
                 {"sample": "tests/check_generated.py", "backend": None, "flags": [],
                  "mode": "trace", "group": "check_generated"})]


def codegen_boundaries_jobs():
    """tests/check_codegen_boundaries.py: inline/specialization limits and Node-API headers; backend null."""
    def boundary_checks():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/check_codegen_boundaries.py"), WORK,
                            "--rs" if _driver().kind == "rs" else "--py", _driver().path],
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    def napi_checks():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/napi/check.py"), _driver().path],
                           capture_output=True, text=True, timeout=120)
        return c.returncode == 0, c.stdout + c.stderr
    def host_checks():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/iod/host.py"), _driver().path, "--emit-only"],
                           capture_output=True, text=True, timeout=120)
        return c.returncode == 0, c.stdout + c.stderr
    jobs = [safe("codegen_boundaries/limits", boundary_checks,
                 {"sample": "tests/check_codegen_boundaries.py", "backend": None, "flags": [],
                  "mode": "codegen", "group": "codegen_boundaries"})]
    if _driver().kind == "rs":
        jobs.append(safe("codegen_boundaries/host", host_checks,
                         {"sample": "tests/iod/host.pruv", "backend": None, "only_compiler": "rs", "flags": ["--rust-extern", "pruv_host=adapter"],
                          "mode": "codegen", "group": "codegen_boundaries"}))
        jobs.append(safe("codegen_boundaries/napi", napi_checks,
                         {"sample": "tests/napi/entries.pruv", "backend": None, "only_compiler": "rs", "flags": ["--emit", "napi"],
                          "mode": "codegen", "group": "codegen_boundaries"}))
    return jobs


def shim_edges_jobs():
    """tests/shim_edges.py: each G6 shim helper edge links (LLVM IR + Rust bindings); one row; backend null."""
    def shim_checks():
        k = _driver().kind
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/shim_edges.py"), "--only-" + k,
                            "--" + k, _driver().path, "--work", os.path.join(WORK, "shim_edges")],
                           capture_output=True, text=True, timeout=1800)
        return c.returncode == 0, c.stdout + c.stderr
    return [safe("shim_edges/link", shim_checks,
                 {"sample": "tests/shim_edges.py", "backend": None, "flags": [],
                  "mode": "trace", "group": "shim_edges"})]


def g4_proof_jobs():
    """G4: tests/g4/proof/*/root.pruv (listed in tests/g4/fixtures.json) must verify completely in the default mode
    (rows have backend null). With G4_GUARD on the run then stops at the guard (exit 1); a verification
    error is a different diagnostic and fails the row. The project is copied to a new directory first."""
    jobs = []
    P = _g4()
    for e in P.proof():
        f = os.path.join(ROOT, *e["root"].split("/"))
        name = "g4_proof/%s [default]" % e["name"]

        def fn(f=f, nm=e["name"]):
            root = P.copy_project(f, os.path.join(WORK, "g4pr_" + nm))
            c = pruvc(root, os.path.join(WORK, "g4pr_%s.rs" % nm), [])
            text = c.stdout + c.stderr
            if G4_GUARD:
                ok = c.returncode == 1 and G4_GUARD_CODE in text and G4_GUARD_LAYER in text
                return ok, "pruvc exit %d (expected 1 with the G4 guard %s / %r after verification) %s" % (
                    c.returncode, G4_GUARD_CODE, G4_GUARD_LAYER, text[-400:])
            return c.returncode == 0, "pruvc exit %d (expected 0) %s" % (c.returncode, text[-400:])
        jobs.append(safe(name, fn, {"sample": e["root"], "backend": None, "flags": [], "mode": "default",
                                     "group": "g4_proof"}))
    return jobs


def g3_proof_jobs():
    """G3: proof fixtures must verify. Reject twins must fail with the expected diagnostic.
    Rust compiles normally with verification enabled. Python runs tests/g3/verify_only.py."""
    jobs = []
    script = os.path.join(ROOT, "tests/g3/verify_only.py")

    def compile_sample(f, prefix):
        drv = _driver()
        if drv.kind == "rs":
            basename = os.path.splitext(os.path.basename(f))[0]
            out = os.path.join(WORK, prefix + basename + ".rs")
            return drv.run(drv.argv(f, out, [], "rust"), timeout=300)
        return subprocess.run([CD.pinned_python(), script, f], capture_output=True, text=True, timeout=300)

    for f in sorted(glob.glob(os.path.join(ROOT, "tests/g3/proof/*.pruv"))):
        name = "g3_proof/" + os.path.basename(f)

        if _driver().kind == "rs":
            def verify(f=f):
                from spec_trace import diags_of

                try:
                    c = compile_sample(f, "g3_")
                except subprocess.TimeoutExpired:
                    raise
                except Exception as e:
                    return False, "other: %r" % e
                if c.timed_out:
                    return False, "timeout: " + (c.stdout + c.stderr)[-600:]
                if c.returncode == 0:
                    return True, ""
                cls = "false_reject" if c.returncode == 1 and any(
                    "stage" in d for d in diags_of(c.stdout + "\n" + c.stderr)) else "other"
                return False, "%s: exit %d (expected 0) %s" % (cls, c.returncode, (c.stdout + c.stderr)[-600:])

            # Same row as the py side: the rows file is shared by both compilers and the row means "this sample
            # proves"; how each compiler checks it (full compile here, verify_only.py on py) is not part of the key.
            jobs.append(safe(name, verify, {"sample": rel_sample(f), "backend": None, "flags": [], "mode": "verify_only",
                                             "group": "g3_proof"}))
            continue

        def fn(f=f):
            c = compile_sample(f, "g3_")
            return c.returncode == 0, "exit %d (expected 0) %s" % (c.returncode, (c.stdout + c.stderr)[-600:])
        jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None, "flags": [], "mode": "verify_only",
                                     "group": "g3_proof"}))

    for f in sorted(glob.glob(os.path.join(ROOT, "tests/g3/reject/*.pruv"))):
        name = "g3_proof/reject/" + os.path.basename(f)

        def reject(f=f):
            from spec_trace import diags_of

            expected = None
            try:
                with open(os.path.splitext(f)[0] + ".json", encoding="utf-8") as fh:
                    expected = json.load(fh)
                c = compile_sample(f, "g3_reject_")
            except subprocess.TimeoutExpired as e:
                output = [(part or b"").decode(errors="replace") if not isinstance(part, str) else part
                          for part in (e.stdout, e.stderr)]
                return False, "timeout: expected %r, diagnostics %s" % (
                    expected, repr(diags_of("\n".join(output)))[:600])
            except Exception as e:
                return False, "other: expected %r, diagnostics [], error %s" % (expected, repr(e)[:600])

            diags = diags_of(c.stdout + "\n" + c.stderr)
            matching = [d for d in diags if d.get("stage") == expected["stage"] and d.get("code") == expected["code"]]
            location_matches = any(all(d.get(k) == expected[k] for k in ("line", "col") if k in expected)
                                   for d in matching)
            if getattr(c, "timed_out", False):
                cls = "timeout"
            elif c.returncode == 0:
                cls = "false_accept"
            elif c.returncode == 1 and location_matches:
                return True, ""
            elif matching and not location_matches:
                cls = "wrong_location"
            else:
                cls = "other"
            return False, "%s: exit %s, expected %r, diagnostics %s" % (
                cls, c.returncode, expected, repr(diags)[:600])

        jobs.append(safe(name, reject, {"sample": rel_sample(f), "backend": None, "flags": [], "mode": "verify_reject",
                                         "group": "g3_proof"}))
    return jobs


def g6_frontend_jobs(group="g6_frontend", sub="frontend", modes=(("no-verify", ["--no-verify"]),)):
    """G6 (docs/G6_SPEC.md 11.1, 12): the Rust source backend lowers G6, so the compiler under test must
    succeed (exit 0, Rust backend). The samples name Rust paths that need not exist, so the output is not compiled
    here; the runtime fixtures (tests/runtime/g6_*) compile and run generated code.
    g6_frontend: tests/g6/frontend/*.pruv are well-typed and pass the ownership rules (--no-verify only).
    g6_proof: tests/g6/proof/*.pruv must also verify completely (default mode). Rows have backend null."""
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests/g6", sub, "*.pruv"))):
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, os.path.basename(f), mode)

            def fn(f=f, flags=flags, mode=mode):
                stem = "g6_%s_%s_%s" % (sub, os.path.splitext(os.path.basename(f))[0], mode)
                out = os.path.join(WORK, stem + ".rs")
                c = pruvc(f, out, flags)
                return c.returncode == 0, "pruvc exit %d (expected 0) %s" % (c.returncode, (c.stdout + c.stderr)[-400:])
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None, "flags": flags, "mode": mode,
                                         "group": group}))
    return jobs

# G9 (docs/G9_SPEC.md 9, 10): guard switch. Both backends lower G9 programs, so it is off and the rows expect exit 0.
G9_GUARD = False   # G9: the Rust backend lowers G9 programs
G9_GUARD_CODE = "unsupported_type"
G9_GUARD_LAYER = "rust codegen layer"


def g9_frontend_jobs(group="g9_frontend", sub="frontend", modes=(("no-verify", ["--no-verify"]),)):
    """G9: tests/g9/frontend/*.pruv are well-typed and pass checking (--no-verify only, Rust backend, rows have
    backend null). With G9_GUARD the expected outcome is the downstream guard (see above); without it exit 0."""
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests/g9", sub, "*.pruv"))):
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, os.path.basename(f), mode)

            def fn(f=f, flags=flags, mode=mode):
                stem = "g9_%s_%s_%s" % (sub, os.path.splitext(os.path.basename(f))[0], mode)
                out = os.path.join(WORK, stem + ".rs")
                c = pruvc(f, out, flags)
                text = c.stdout + c.stderr
                if G9_GUARD:
                    ok = c.returncode == 1 and G9_GUARD_CODE in text and G9_GUARD_LAYER in text
                    return ok, "pruvc exit %d (expected 1 with the G9 guard %s / %r) %s" % (
                        c.returncode, G9_GUARD_CODE, G9_GUARD_LAYER, text[-400:])
                return c.returncode == 0, "pruvc exit %d (expected 0) %s" % (c.returncode, text[-400:])
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None, "flags": flags, "mode": mode,
                                         "group": group}))
    return jobs


def g9_proof_jobs(group="g9_proof", sub="proof", modes=(("default", []),)):
    """G9: tests/g9/proof/*.pruv must verify completely (default mode, backend null rows). While G9_GUARD is True
    the run then stops at the codegen guard (exit 1, "rust codegen layer"); a verification error fails the row."""
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests/g9", sub, "*.pruv"))):
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, os.path.basename(f), mode)

            def fn(f=f, flags=flags, mode=mode):
                stem = "g9_%s_%s_%s" % (sub, os.path.splitext(os.path.basename(f))[0], mode)
                out = os.path.join(WORK, stem + ".rs")
                c = pruvc(f, out, flags)
                text = c.stdout + c.stderr
                if G9_GUARD:   # G9: verification runs first; only the downstream codegen guard may stop it
                    ok = c.returncode == 1 and G9_GUARD_CODE in text and G9_GUARD_LAYER in text
                    return ok, "pruvc exit %d (expected 1 with the G9 guard %s / %r after verification) %s" % (
                        c.returncode, G9_GUARD_CODE, G9_GUARD_LAYER, text[-400:])
                return c.returncode == 0, "pruvc exit %d (expected 0) %s" % (c.returncode, text[-400:])
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None, "flags": flags, "mode": mode,
                                         "group": group}))
    return jobs


# G5 (docs/G5_SPEC.md 9, 10, 11, 12, 13): both backends lower inout programs, so every
# g5_frontend fixture ("guard" and "ok") and every g5_proof root must make pruvc exit 0 on the Rust AND on the llvm
# backend (a proof root must also have no verify diagnostic). The static rejections hold in every mode (group
# g5_reject rows).


def _g5_rows(group):
    """tests/g5/fixtures.json entries of one group -> [(entry, absolute root, project dir or None)]"""
    P = _g4()
    return [(e, os.path.join(ROOT, *e["root"].split("/")), bool(e.get("project"))) for e in P.g5_entries(group)]


def g5_frontend_jobs(group="g5_frontend", modes=(("no-verify", ["--no-verify"]), ("default", []))):
    """G5: tests/g5/frontend roots (flat files, or tests/g5/frontend/<name>/root.pruv projects copied to a new directory
    first); rows have backend null and run in --no-verify and default mode."""
    jobs = []
    P = _g4()
    for e, f, proj in _g5_rows("frontend"):
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, e["name"], mode)

            def fn(e=e, f=f, proj=proj, flags=flags, mode=mode):
                stem = "g5fe_%s_%s" % (e["name"], mode)
                src = P.copy_project(f, os.path.join(WORK, stem)) if proj else f
                c = pruvc(src, os.path.join(WORK, stem + ".rs"), flags)
                text = c.stdout + c.stderr
                if c.returncode != 0:
                    return False, "pruvc exit %d (expected 0) %s" % (c.returncode, text[-400:])
                # G5: the llvm backend generates the same program
                cl = pruvc_llvm(src, os.path.join(WORK, stem + ".ll"), os.path.join(WORK, stem + "_llvm.rs"), flags)
                return cl.returncode == 0, "llvm: pruvc exit %d (expected 0) %s" % (
                    cl.returncode, (cl.stdout + cl.stderr)[-400:])
            jobs.append(safe(name, fn, {"sample": e["root"], "backend": None, "flags": list(flags), "mode": mode,
                                         "group": group}))
    return jobs



def g10_frontend_jobs(group="g10_frontend", subdir="frontend", modes=None, base="g10"):
    """G10: both backends generate code, after verification for proof roots (l3 reuses it with base="l3")."""
    if modes is None:
        modes = (("default", []), ("no-verify", ["--no-verify"]),
                 ("trust-callers", ["--trust-callers"]), ("infer", ["--infer"]))
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests", base, subdir, "*.pruv"))):
        stem = os.path.splitext(os.path.basename(f))[0]
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, stem, mode)

            def fn(f=f, stem=stem, mode=mode, flags=flags):
                out = os.path.join(WORK, "%s_%s_%s" % (group, stem, mode))
                for backend in ("rust", "llvm"):
                    c = (pruvc(f, out + ".rs", flags) if backend == "rust" else
                         pruvc_llvm(f, out + ".ll", out + "_llvm.rs", flags))
                    ok = c.returncode == 0
                    if not ok:
                        return False, "%s: exit %d %s" % (backend, c.returncode, (c.stdout + c.stderr)[-600:])
                return True, ""
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None,
                                       "flags": list(flags), "mode": mode, "group": group}))
    return jobs


G10_PROC_COMPILES = ("proc_only",)   # the only frontend roots that use no Process type or proc_* operation


def g10_proc_frontend_jobs(group="g10_proc_frontend", subdir="frontend", modes=None):
    """G10 proc: every root generates code on both backends in every mode; the generated Rust of a Process
    program compiles (rustc --emit=metadata)."""
    if modes is None:
        modes = (("default", []), ("no-verify", ["--no-verify"]), ("trust-callers", ["--trust-callers"]),
                 ("foreign-checks-off", ["--foreign-checks", "off"]))
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests", "g10_proc", subdir, "*.pruv"))):
        stem = os.path.splitext(os.path.basename(f))[0]
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, stem, mode)

            def fn(f=f, stem=stem, mode=mode, flags=flags):
                out = os.path.join(WORK, "%s_%s_%s" % (group, stem, mode))
                for backend in ("rust", "llvm"):
                    c = (pruvc(f, out + ".rs", flags) if backend == "rust" else
                         pruvc_llvm(f, out + ".ll", out + "_llvm.rs", flags))
                    if c.returncode != 0:
                        return False, "%s: exit %d (expected 0) %s" % (backend, c.returncode, (c.stdout + c.stderr)[-600:])
                    if backend == "rust" and stem not in G10_PROC_COMPILES:
                        # The generated Rust must compile (type and borrow check only; no code generation)
                        r = subprocess.run([RUSTC, "--crate-type=lib", "--emit=metadata", "--edition", "2021",
                                            "--crate-name", "g10proc_gen", out + ".rs", "-o", out + ".rmeta"],
                                           capture_output=True, text=True, timeout=300)
                        if r.returncode != 0:
                            return False, "rustc: " + r.stderr[-600:]
                return True, ""
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None,
                                       "flags": list(flags), "mode": mode, "group": group}))
    return jobs


def g10_proc_proof_jobs():
    """G10 proc: every tests/g10_proc/proof root verifies completely (default mode); then both backends
    generate code (the Rust must compile); --no-verify: both backends generate."""
    return g10_proc_frontend_jobs("g10_proc_proof", "proof", (("default", []), ("no-verify", ["--no-verify"])))


G10_NET_COMPILES = ("net_only",)   # the only frontend roots that use no Socket / Listener type or net_* operation


def g10_async_frontend_jobs(group="g10_async_frontend", subdir="frontend", modes=None):
    """G10 async: both backends lower every accepted root; native shim targets are rejected."""
    if modes is None:
        modes = (("default", []), ("no-verify", ["--no-verify"]), ("trust-callers", ["--trust-callers"]),
                 ("foreign-checks-off", ["--foreign-checks", "off"]))
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests", "g10_async", subdir, "*.pruv"))):
        stem = os.path.splitext(os.path.basename(f))[0]
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, stem, mode)

            def fn(f=f, stem=stem, mode=mode, flags=flags):
                out = os.path.join(WORK, "%s_%s_%s" % (group, stem, mode))
                for backend in ("rust", "llvm"):
                    c = (pruvc(f, out + ".rs", flags) if backend == "rust" else
                         pruvc_llvm(f, out + ".ll", out + "_llvm.rs", flags))
                    if c.returncode != 0:
                        return False, "%s: exit %d (expected 0) %s" % (backend, c.returncode, (c.stdout + c.stderr)[-600:])
                if stem == "both_branch" and mode in ("default", "no-verify"):
                    for target in ("exe", "obj"):
                        c = pruvc(f, out + "." + target, flags + ["--emit", target], "llvm")
                        if c.returncode != 1 or '"code": "foreign_target"' not in c.stdout:
                            return False, "native target rejection: " + c.stdout + c.stderr
                return True, ""
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None,
                                       "flags": list(flags), "mode": mode, "group": group}))
    return jobs



def g10_net_frontend_jobs(group="g10_net_frontend", subdir="frontend", modes=None):
    """G10 net: every root generates code on the Rust backend (exit 0, and the generated Rust compiles, rustc
    --emit=metadata) and on the llvm backend too (exit 0) in every mode, after the type check
    accepted it (and, in default mode, the verifier proved it)."""
    if modes is None:
        modes = (("default", []), ("no-verify", ["--no-verify"]), ("trust-callers", ["--trust-callers"]),
                 ("foreign-checks-off", ["--foreign-checks", "off"]))
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests", "g10_net", subdir, "*.pruv"))):
        stem = os.path.splitext(os.path.basename(f))[0]
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, stem, mode)

            def fn(f=f, stem=stem, mode=mode, flags=flags):
                out = os.path.join(WORK, "%s_%s_%s" % (group, stem, mode))
                for backend in ("rust", "llvm"):
                    c = (pruvc(f, out + ".rs", flags) if backend == "rust" else
                         pruvc_llvm(f, out + ".ll", out + "_llvm.rs", flags))
                    if c.returncode != 0:
                        return False, "%s: exit %d (expected 0) %s" % (backend, c.returncode,
                                                                       (c.stdout + c.stderr)[-600:])
                    if backend == "rust" and stem not in G10_NET_COMPILES:
                        # the generated Rust must compile
                        r = subprocess.run([RUSTC, "--crate-type=lib", "--emit=metadata", "--edition", "2021",
                                            "--crate-name", "g10net_gen", out + ".rs", "-o", out + ".rmeta"],
                                           capture_output=True, text=True, timeout=300)
                        if r.returncode != 0:
                            return False, "rustc: " + r.stderr[-600:]
                return True, ""
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None,
                                       "flags": list(flags), "mode": mode, "group": group}))
    return jobs


def g10_async_proof_jobs():
    """Proof roots verify and generate code on both backends."""
    return g10_async_frontend_jobs("g10_async_proof", "proof", (("default", []), ("no-verify", ["--no-verify"])))


def g10_net_proof_jobs():
    """G10 net: every tests/g10_net/proof root verifies completely (default mode) and then generates code on both
    backends (the Rust must compile); --no-verify: the same without the proof."""
    return g10_net_frontend_jobs("g10_net_proof", "proof", (("default", []), ("no-verify", ["--no-verify"])))


G7_GROUP_RE =re.compile(r"^\s*par\s*\{", re.M)


def g7_frontend_jobs(group="g7_frontend", subdir="frontend",
                     modes=(("default", []), ("no-verify", ["--no-verify"]))):
    jobs = []
    roots = sorted(glob.glob(os.path.join(ROOT, "tests", "g7", subdir, "*.pruv")))
    roots += sorted(glob.glob(os.path.join(ROOT, "tests", "g7", subdir, "*", "root.pruv")))
    for f in roots:
        stem = os.path.basename(os.path.dirname(f)) if os.path.basename(f) == "root.pruv" else os.path.splitext(os.path.basename(f))[0]
        source = open(f, encoding="utf-8").read()
        has_group = G7_GROUP_RE.search(source) is not None
        has_main = re.search(r"\bfn\s+main\s*\(", source) is not None
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, stem, mode)
            def fn(f=f, stem=stem, mode=mode, flags=flags, has_group=has_group, has_main=has_main):
                out = os.path.join(WORK, "%s_%s_%s" % (group, stem, mode))
                c = pruvc(f, out + ".rs", flags)
                if c.returncode:
                    return False, c.stdout + c.stderr
                argv = [RUSTC, "--edition=2021", "--crate-name", "g7_fixture", out + ".rs", "-o", out + "_bin"]
                if not has_main:
                    argv += ["--crate-type=lib"]
                r = subprocess.run(argv, capture_output=True, text=True, timeout=300)
                if r.returncode:
                    return False, r.stderr[-1200:]
                if has_main:
                    r = subprocess.run([out + "_bin"], capture_output=True, text=True, timeout=60)
                    if r.returncode:
                        return False, r.stderr
                c = pruvc_llvm(f, out + ".ll", out + "_llvm.rs", flags)
                if has_group:
                    if c.returncode:
                        return False, c.stdout + c.stderr
                    c = pruvc(f, out + "_dual.rs", list(flags) + ["--also-llvm", out + "_dual.ll", out + "_dual_bindings.rs"])
                return c.returncode == 0, c.stdout + c.stderr
            jobs.append(safe(name, fn, {"sample": rel_sample(f), "backend": None,
                                       "flags": list(flags), "mode": mode, "group": group}))
    return jobs


def s5_erase(source):
    # These proof fixtures use expression-only cost headers and assert/invariant clauses.
    # Remove whole ghost clauses (including inline ones), preserving executable source.
    source = re.sub(r"\bcost\b[^{}]*(?=\{)", "", source)
    source = re.sub(r"\bassert\b[^;]*\bspent\b[^;]*;", "", source)
    return re.sub(r"\binvariant\b(?:(?!\binvariant\b|\bdecreases\b|[{}]).)*\bspent\b"
                  r"(?:(?!\binvariant\b|\bdecreases\b|[{}]).)*", "", source, flags=re.S)


def g8_proof_jobs():
    """Std proofs precede emission on both backends."""
    inventory = json.load(open(os.path.join(ROOT, "tests/g8/fixtures.json")))
    jobs = []
    for entry in inventory["proof"]:
        modes = [("default", [])] + ([("infer", ["--infer"])] if entry.get("infer") else [])
        for mode, flags in modes:
            for backend in ("rust", "llvm"):
                def fn(entry=entry, mode=mode, flags=flags, backend=backend):
                    stem = "g8p_%s_%s_%s" % (entry["name"], mode, backend)
                    root = _g4().copy_project(os.path.join(ROOT, entry["root"]), os.path.join(WORK, stem))
                    out = os.path.join(WORK, stem + ".out")
                    c = pruvc(root, out, flags, backend)
                    ok = c.returncode == 0 and os.path.exists(out)
                    return ok, c.stdout + c.stderr
                jobs.append(safe("g8_proof/%s [%s/%s]" % (entry["name"], mode, backend), fn,
                                 {"sample": entry["root"], "backend": backend, "flags": flags,
                                  "mode": mode, "group": "g8_proof"}))
    def proof_checks():
        # The Rust compiler embeds the bundle, so its run checks patched copies of that binary.
        d = _driver()
        rs = ["--rs", d.path] if d.kind == "rs" else []
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g8/check_proof.py"), WORK] + rs,
                           capture_output=True, text=True, timeout=600)
        if c.returncode == 0:
            print(c.stdout.strip())
        return c.returncode == 0, c.stdout + c.stderr
    jobs.append(safe("g8_proof/bundle", proof_checks,
                     {"sample": "tests/g8/check_proof.py", "backend": None, "flags": [],
                      "mode": "proof_checks", "group": "g8_proof"}))
    return jobs


def g8_frontend_jobs():
    """Rows check both backends; resource checks use a disposable Python distribution."""
    inventory = json.load(open(os.path.join(ROOT, "tests/g8/fixtures.json")))
    jobs = []
    for entry in inventory["frontend"]:
        f = os.path.join(ROOT, entry["root"])
        for mode, flags in (("default", []), ("no-verify", ["--no-verify"]),
                            ("trust-callers", ["--trust-callers"]), ("infer", ["--infer"]),
                            ("exe", ["--emit", "exe"]), ("obj", ["--emit", "obj"])):
            if mode in ("exe", "obj") and _driver().kind == "py":
                continue  # Native output is a Rust-compiler CLI feature.
            def fn(f=f, mode=mode, flags=flags, name=entry["name"]):
                root = _g4().copy_project(f, os.path.join(WORK, "g8_" + name + "_" + mode))
                out = os.path.join(WORK, "g8_" + name + "_" + mode)
                if mode == "exe" and "pub fn main(" not in open(root).read():
                    with open(root, "a") as fh:
                        fh.write("\npub fn main() -> () {}\n")
                # Native emits exist only for the LLVM backend.
                for backend in (("llvm",) if mode in ("exe", "obj") else ("rust", "llvm")):
                    c = (pruvc(root, out + ".rs", flags) if backend == "rust" else
                         pruvc(root, out + ".bin", flags, "llvm") if mode in ("exe", "obj") else
                         pruvc_llvm(root, out + ".ll", out + "_llvm.rs", flags))
                    if c.returncode != 0:
                        return False, backend + ": " + c.stdout + c.stderr
                return True, ""
            meta = {"sample": entry["root"], "backend": None, "flags": flags, "mode": mode, "group": "g8_frontend"}
            if mode in ("exe", "obj"):
                meta["only_compiler"] = "rs"  # rows file comparisons skip these on the Python compiler
            jobs.append(safe("g8_frontend/%s [%s]" % (entry["name"], mode), fn, meta))
    def resources():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g8/check_bundle.py"), WORK] + _rs_tool_args(None),
                           capture_output=True, text=True, timeout=120)
        return c.returncode == 0, c.stdout + c.stderr
    jobs.append(safe("g8_frontend/bundle", resources,
                     {"sample": "tests/g8/check_bundle.py", "backend": None, "flags": [],
                      "mode": "resources", "group": "g8_frontend"}))
    def codegen_checks():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g8/check_codegen.py"), WORK] +
                           _rs_tool_args(),
                           capture_output=True, text=True, timeout=120)
        return c.returncode == 0, c.stdout + c.stderr
    jobs.append(safe("g8_frontend/codegen", codegen_checks,
                     {"sample": "tests/g8/check_codegen.py", "backend": None, "flags": [],
                      "mode": "codegen", "group": "g8_frontend"}))
    def llvm_checks():
        c = subprocess.run([CD.pinned_python(), os.path.join(ROOT, "tests/g8/check_llvm.py"), WORK] +
                           _rs_tool_args(),
                           capture_output=True, text=True, timeout=600)
        return c.returncode == 0, c.stdout + c.stderr
    jobs.append(safe("g8_frontend/llvm", llvm_checks,
                     {"sample": "tests/g8/check_llvm.py", "backend": None, "flags": [],
                      "mode": "inspection", "group": "g8_frontend"}))
    return jobs


def s5_frontend_jobs(group="s5_frontend", folder="frontend", modes=None):
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "tests", "s5", folder, "*.pruv"))):
        stem = os.path.splitext(os.path.basename(f))[0]
        for mode, flags in (modes or (("default", []), ("no-verify", ["--no-verify"]),
                            ("trust-callers", ["--trust-callers"]), ("infer", ["--infer"]))):
            def fn(f=f, stem=stem, mode=mode, flags=flags):
                out = os.path.join(WORK, "%s_%s_%s" % (group, stem, mode))
                for backend in ("rust", "llvm"):
                    c = (pruvc(f, out + ".rs", flags) if backend == "rust" else
                         pruvc_llvm(f, out + ".ll", out + "_llvm.rs", flags))
                    ok = c.returncode == 0
                    if not ok:
                        return False, backend + ": " + c.stdout + c.stderr
                if folder == "proof" and mode in ("default", "trust-callers"):
                    twin = out + "_erased.pruv"
                    with open(twin, "w", encoding="utf-8") as fh:
                        fh.write(s5_erase(open(f, encoding="utf-8").read()))
                    c = pruvc(twin, out + "_erased.rs", flags)
                    if c.returncode != 0:
                        return False, "erased twin: " + c.stdout + c.stderr
                    if open(out + ".rs", "rb").read() != open(out + "_erased.rs", "rb").read():
                        return False, "cost erasure changed generated Rust"
                    c = pruvc_llvm(twin, out + "_erased.ll", out + "_erased_llvm.rs", flags)
                    if c.returncode != 0:
                        return False, "erased LLVM twin: " + c.stdout + c.stderr
                    for suffix in (".ll", "_llvm.rs"):
                        if open(out + suffix, "rb").read() != open(out + "_erased" + suffix, "rb").read():
                            return False, "cost erasure changed generated " + suffix
                return True, ""
            jobs.append(safe("%s/%s [%s]" % (group, stem, mode), fn,
                             {"sample": rel_sample(f), "backend": None, "flags": list(flags),
                              "mode": mode, "group": group}))
    return jobs


def s5_proof_jobs():
    return s5_frontend_jobs("s5_proof", "proof", (("default", []),
                            ("trust-callers", ["--trust-callers"]), ("infer", ["--infer"])))


def g7_proof_jobs():
    return g7_frontend_jobs("g7_proof", "proof", (("default", []), ("infer", ["--infer"])))


def g5_reject_jobs(group="g5_reject", modes=(("no-verify", ["--no-verify"]), ("trust-callers", ["--trust-callers"]))):
    """G5: every G5 rejection root (tests/g5/fixtures.json) is static: it must be rejected with the recorded stage/code
    also with --no-verify and --trust-callers (the default-mode rows are the ordinary must_reject rows)."""
    jobs = []
    P = _g4()
    for e, f, proj in _g5_rows("reject"):
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, e["name"], mode)

            def fn(e=e, f=f, proj=proj, flags=flags, mode=mode):
                stem = "g5rj_%s_%s" % (e["name"], mode)
                src = P.copy_project(f, os.path.join(WORK, stem)) if proj else f
                c = pruvc(src, os.path.join(WORK, stem + ".rs"), flags)
                if c.returncode != 1:
                    return False, "exit %d (expected 1) %s" % (c.returncode, c.stdout + c.stderr)
                diags = []
                for line in c.stdout.splitlines():
                    try:
                        d = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(d, dict):
                        diags.append(d)
                ok = any(d.get("stage") == e["stage"] and d.get("code") == e["code"] for d in diags)
                return ok, "expected stage=%s code=%s; got %s" % (
                    e["stage"], e["code"], [(d.get("stage"), d.get("code")) for d in diags])
            jobs.append(safe(name, fn, {"sample": e["root"], "backend": None, "flags": list(flags), "mode": mode,
                                         "group": group}))
    return jobs


def g5_proof_jobs(group="g5_proof"):
    """G5 (tests/g5/fixtures.json "proof" and "proof_reject"; rows have backend null).
    Positive roots (project roots are copied to a new directory first) run in default mode and, where the entry says
    "infer": true, also with --infer. The Rust backend generates the program, so a passing row exits 0 with NO
    verify diagnostic; a verification error (or a timeout/unknown) fails it.
    Negative roots (tests/must_reject/g5p_*.pruv, "proof_reject") are ordinary must_reject rows in default mode; here
    only their --infer rows (entries marked "infer": true) are added: the recorded stage/code must hold there too."""
    jobs = []
    P = _g4()
    for e, f, proj in _g5_rows("proof"):
        modes = [("default", [])] + ([("infer", ["--infer"])] if e.get("infer") else [])
        for mode, flags in modes:
            name = "%s/%s [%s]" % (group, e["name"], mode)

            def fn(e=e, f=f, proj=proj, flags=flags, mode=mode):
                stem = "g5pf_%s_%s" % (e["name"], mode)
                src = P.copy_project(f, os.path.join(WORK, stem)) if proj else f
                c = pruvc(src, os.path.join(WORK, stem + ".rs"), flags)
                text = c.stdout + c.stderr
                diags = []
                for line in c.stdout.splitlines():
                    try:
                        d = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(d, dict):
                        diags.append(d)
                verify_errs = [(d.get("stage"), d.get("code")) for d in diags if d.get("stage") == "verify"]
                ok = c.returncode == 0 and not verify_errs
                if not ok:
                    return False, "pruvc exit %d (expected 0 after a complete proof); verify errors %s: %s" % (
                        c.returncode, verify_errs, text[-400:])
                # G5: the llvm backend generates the proved program too
                cl = pruvc_llvm(src, os.path.join(WORK, stem + ".ll"), os.path.join(WORK, stem + "_llvm.rs"), flags)
                return cl.returncode == 0, "llvm: pruvc exit %d (expected 0) %s" % (
                    cl.returncode, (cl.stdout + cl.stderr)[-400:])
            jobs.append(safe(name, fn, {"sample": e["root"], "backend": None, "flags": list(flags), "mode": mode,
                                         "group": group}))
    for e, f, proj in _g5_rows("proof_reject"):
        if not e.get("infer"):
            continue
        name = "%s/%s [infer]" % (group, e["name"])

        def fn(e=e, f=f):
            stem = "g5pf_%s_infer" % e["name"]
            c = pruvc(f, os.path.join(WORK, stem + ".rs"), ["--infer"])
            if c.returncode != 1:
                return False, "exit %d (expected 1) %s" % (c.returncode, c.stdout + c.stderr)
            diags = []
            for line in c.stdout.splitlines():
                try:
                    d = json.loads(line)
                except ValueError:
                    continue
                if isinstance(d, dict):
                    diags.append(d)
            ok = any(d.get("stage") == e["stage"] and d.get("code") == e["code"] for d in diags)
            return ok, "expected stage=%s code=%s; got %s" % (
                e["stage"], e["code"], [(d.get("stage"), d.get("code")) for d in diags])
        jobs.append(safe(name, fn, {"sample": e["root"], "backend": None, "flags": ["--infer"], "mode": "infer",
                                     "group": group}))
    return jobs


EXAMPLE_MODES = [("default", []), ("no-verify", ["--no-verify"]), ("trust-callers", ["--trust-callers"])]
ARITH_OR_INDEX = re.compile(r"\b(add|sub|mul|getelementptr)\b")


def example_job(f, mode, flags, llvm, name):
    base = os.path.basename(f)
    stem = os.path.splitext(base)[0]
    if base == "root.pruv":      # G4 project example (examples/g4_NAME/root.pruv): work files are named by the project
        stem = os.path.basename(os.path.dirname(f))
    work = WORK

    def fn():
        if base == "bad_index.pruv":
            if llvm:
                c = pruvc_llvm(f, os.path.join(work, stem + "_bad.ll"), os.path.join(work, stem + "_bad_llvm.rs"))
            else:
                c = pruvc(f, os.path.join(work, stem + ".rs"))
            return c.returncode == 1, "exit %d (expected rejection) %s" % (c.returncode, c.stdout + c.stderr)
        if llvm:
            key = "%s_%s_llvm" % (stem, mode)
            ll = os.path.join(work, key + ".ll")
            rs = os.path.join(work, key + ".rs")
            c = pruvc_llvm(f, ll, rs, flags)
            if rel_sample(f) in llvm_pending():
                return pending_result(c)
            if c.returncode != 0:
                return False, "pruvc exit %d %s" % (c.returncode, c.stdout + c.stderr)
            text = open(ll).read()
            if base == "root.pruv":   # G4: only the root `pub fn` entries are exported (bodies and wrappers are internal)
                ps = exports_problems(text, root_entry_exports(open(f, encoding="utf-8").read(), exported_symbols(text)))
                if ps:
                    return False, "; ".join(ps)
            bodies = body_functions(text)
            if not bodies:
                return False, "no @..__pruv_body( definitions found in .ll"
            bad = None
            for fname, btxt in bodies.items():
                if mode == "no-verify":
                    if " nsw " in btxt or " nuw " in btxt:  # unsigned u8/u16 proof arithmetic uses nuw
                        bad = "--no-verify body %s contains nsw/nuw" % fname
                elif mode == "default":
                    if ARITH_OR_INDEX.search(btxt) and "nsw" not in btxt and "nuw" not in btxt and "inbounds" not in btxt:
                        bad = "proof-mode body %s has neither nsw/nuw nor inbounds" % fname
                if bad:
                    break
            if bad:
                return False, bad
            link, err = llvm_objects(ll, key, work)
            if err:
                return False, err
            main = os.path.join(work, key + "_main.rs")
            with open(main, "w") as fh:
                fh.write('#![allow(dead_code, unused_imports)]\n#[path = "%s"] mod sol;\nfn main() {}\n' % rs)
            r = subprocess.run([RUSTC, "-O", "--edition", "2021", main, "-o", os.path.join(work, key + "_bin")] + link,
                               capture_output=True, text=True, timeout=300)
            return r.returncode == 0, "rustc link: " + r.stderr[-400:]
        out = os.path.join(work, "%s_%s.rs" % (stem, mode))
        c = pruvc(f, out, flags)
        if c.returncode != 0:
            return False, "pruvc exit %d %s" % (c.returncode, c.stdout + c.stderr)
        if mode == "no-verify":
            text = open(out).read()
            bad = [s for s in ("unsafe", "get_unchecked") if s in text]
            if bad:
                return False, "--no-verify output contains %s" % bad
        r = subprocess.run([RUSTC, "--crate-type=lib", "-O", "--edition", "2021", out,
                            "--crate-name", stem, "-o", os.path.join(work, "lib%s_%s.rlib" % (stem, mode))],
                           capture_output=True, text=True, timeout=300)
        return r.returncode == 0, "rustc: " + r.stderr[-400:]
    return safe(name, fn, {"sample": rel_sample(f), "backend": "llvm" if llvm else "rust",
                           "flags": list(flags), "mode": mode, "group": "examples"})


def examples_jobs(backend):
    llvm = backend == "llvm"
    tag = " [llvm]" if llvm else ""
    jobs = []
    for f in sorted(glob.glob(os.path.join(ROOT, "examples/*.pruv"))):   # top level only: project companions are not examples
        base = os.path.basename(f)
        if base == "bad_index.pruv":
            jobs.append(example_job(f, "bad", [], llvm, "examples/" + base + tag))
            continue
        for mode, flags in EXAMPLE_MODES:
            jobs.append(example_job(f, mode, flags, llvm, "examples/%s [%s]%s" % (base, mode, tag)))
    # G4: project examples; the root is the only input, the companion modules are loaded by the compiler
    # G5: examples/g5_*/root.pruv project examples follow the same convention
    for f in sorted(glob.glob(os.path.join(ROOT, "examples/g[458]_*/root.pruv"))):
        proj = os.path.basename(os.path.dirname(f))
        for mode, flags in EXAMPLE_MODES:
            jobs.append(example_job(f, mode, flags, llvm, "examples/%s/root.pruv [%s]%s" % (proj, mode, tag)))
    return jobs


def runtime_src(j, t):
    """the compiler input of a runtime spec: tests/runtime/T.pruv, or root.pruv of a G4 project (spec.json)"""
    d = os.path.dirname(j)
    return os.path.join(d, "root.pruv") if os.path.basename(j) in ("spec.json", "root.json") else os.path.join(d, t + ".pruv")


_PRUV_FS_LOCK = threading.Lock()
_PRUV_FS = []


def pruv_fs_rlib():
    """(rlib, dependency directories, error) of bridge/fs, built once per run"""
    with _PRUV_FS_LOCK:
        if not _PRUV_FS:
            target = os.path.join(WORK, "pruv_fs")
            r = subprocess.run(["cargo", "build", "--release", "--message-format=json", "--manifest-path",
                                os.path.join(ROOT, "bridge/fs/Cargo.toml"), "--target-dir", target],
                               capture_output=True, text=True, timeout=600)
            err = "cargo (pruv_fs): %s" % r.stderr[-400:] if r.returncode != 0 else None
            # cargo says where each library went: not every version puts them all in release/deps
            deps = set()
            for line in r.stdout.splitlines():
                msg = json.loads(line)
                if msg.get("reason") == "compiler-artifact":
                    deps.update(os.path.dirname(f) for f in msg["filenames"])
            _PRUV_FS.append((os.path.join(target, "release", "libpruv_fs.rlib"), sorted(deps), err))
        return _PRUV_FS[0]


def runtime_job(j, t, spec, flags, name, suffix, llvm):
    work = WORK

    def fn():
        d = os.path.dirname(j)
        proj = os.path.basename(j) in ("spec.json", "root.json")  # project: root.pruv + modules + main.rs/root.rs
        main = "root.rs" if os.path.basename(j) == "root.json" else "main.rs"   # tests/spec/NAME/ uses root.rs
        pruv, drv = (os.path.join(d, "root.pruv"), os.path.join(d, main)) if proj else \
            (os.path.join(d, t + ".pruv"), os.path.join(d, t + ".rs"))
        if "--no-verify" in flags and "--trust-callers" in flags and spec.get("trust_driver"):
            drv = os.path.join(d, spec.get("trust_driver_llvm", spec["trust_driver"]) if llvm else spec["trust_driver"])
        if llvm and proj and os.path.exists(os.path.join(d, "main_llvm.rs")):
            # G4: a project may need a llvm-only host driver (raw `pruv_abi_*` calls with invalid representations)
            drv = os.path.join(d, "main_llvm.rs")
        elif llvm and not proj and os.path.exists(os.path.join(d, t + "_llvm.rs")):
            # G5: a flat sample may have a llvm-only host driver T_llvm.rs (a llvm panic exits the process, so a
            # driver that catch_unwind()s the Rust panics re-runs itself per failing case instead)
            drv = os.path.join(d, t + "_llvm.rs")
        link = []
        # G6 (G6_SPEC 12.5): "rust_externs": {"NAME": "tests/runtime/FILE.rs"} -> an rlib per job, passed to
        # pruvc as --rust-extern NAME=RLIB and to the final rustc as --extern NAME=RLIB
        xflags, xlink = [], []
        for xname, xsrc in sorted((spec.get("rust_externs") or {}).items()):
            rlib = os.path.join(work, "lib%s_%s%s%s.rlib" % (xname, t, suffix, "_llvm" if llvm else ""))
            r = subprocess.run([RUSTC, "-O", "--edition", "2021", "--crate-type", "rlib", "--crate-name", xname,
                                os.path.join(ROOT, xsrc), "-o", rlib], capture_output=True, text=True, timeout=300)
            if r.returncode != 0:
                return False, "rustc (extern %s): %s" % (xname, r.stderr[-400:])
            xflags += ["--rust-extern", "%s=%s" % (xname, rlib)]
            xlink += ["--extern", "%s=%s" % (xname, rlib)]
        # "pruv_fs": true -> the program declares ::pruv_fs::Cancel; bridge/fs is built with cargo (it has
        # dependencies) and its rlib is passed to pruvc and to the final rustc
        if spec.get("pruv_fs"):
            rlib, deps, err = pruv_fs_rlib()
            if err:
                return False, err
            xflags += ["--rust-extern", "pruv_fs=%s" % rlib]
            xlink += ["--extern", "pruv_fs=%s" % rlib] + [a for d in deps for a in ("-L", "dependency=" + d)]
        # "manifest": "tests/runtime/T.manifest" compiles the flat test with a package manifest (its
        # dependencies, e.g. bench/l3/pkgs/transport), passed as --manifest
        if spec.get("manifest"):
            xflags += ["--manifest", os.path.join(ROOT, spec["manifest"])]
        # compile-time test-only hooks: PRUV_G7_TEST_HOOK (spec "g7_hook"), PRUV_PROC_TEST_HOOK (spec "proc_hook", G10 proc),
        # PRUV_NET_TEST_HOOK (spec "net_hook", G10 net)
        hook_env = {}
        if spec.get("g7_hook"):
            hook_env["PRUV_G7_TEST_HOOK"] = spec["g7_hook"]
        if spec.get("proc_hook"):
            hook_env["PRUV_PROC_TEST_HOOK"] = spec["proc_hook"]
        if spec.get("async_hook"):
            hook_env["PRUV_ASYNC_TEST_HOOK"] = spec["async_hook"]
        if spec.get("net_hook"):   # G10 net: PRUV_NET_TEST_HOOK (accept, read, write, shutdown, connect_list)
            hook_env["PRUV_NET_TEST_HOOK"] = spec["net_hook"]
            hook_env["PRUV_TEST_HOOKS"] = "1"   # The Rust compiler honours the net hook only with this switch
        if llvm:
            key = t + suffix + "_llvm"
            ll = os.path.join(work, key + ".ll")
            gen = os.path.join(work, key + "_gen.rs")
            src = _g4().copy_project(pruv, os.path.join(work, "g4rt_" + key)) if proj else pruv
            abi_json = os.path.join(work, key + ".abi.json")   # "abi_manifest_contains"
            if spec.get("abi_manifest_contains"):
                xflags = xflags + ["--abi-manifest", abi_json]
            if hook_env:
                c = subprocess.run(_driver().argv(src, ll, ["--rust-bindings", gen] + list(flags) + xflags, "llvm"),
                                   env=dict(os.environ, **hook_env),
                                   capture_output=True, text=True, timeout=300)
            else:
                c = pruvc_llvm(src, ll, gen, list(flags) + xflags)
            if rel_sample(pruv) in llvm_pending():
                return pending_result(c)
        else:
            key = t + suffix
            gen = os.path.join(work, key + "_gen.rs")
            src = _g4().copy_project(pruv, os.path.join(work, "g4rt_" + key)) if proj else pruv
            if hook_env:
                c = subprocess.run(_driver().argv(src, gen, list(flags) + xflags, "rust"),
                                   env=dict(os.environ, **hook_env),
                                   capture_output=True, text=True, timeout=300)
            else:
                # "timeout": seconds for a test whose proof does not fit the default on a loaded CI runner
                c = pruvc(src, gen, list(flags) + xflags, timeout=spec.get("timeout", 300))
        if c.returncode != 0:
            return False, "pruvc exit %d %s" % (c.returncode, c.stdout + c.stderr)
        if spec.get("g7_native_reject"):
            for target in ("exe", "obj"):
                c = pruvc(src, os.path.join(work, key + "." + target), list(flags) + ["--emit", target], "llvm")
                if c.returncode != 1 or '"code": "parallel_target"' not in c.stdout:
                    return False, "native target rejection: " + c.stdout + c.stderr
        if llvm:
            link, err = llvm_objects(ll, key, work, bool(spec.get("alloc_balance")))
            if err:
                return False, err
        main = os.path.join(work, key + "_main.rs")
        if llvm and spec.get("hv_strip_strong"):
            with open(gen) as fh:
                text = fh.read()
            stripped = re.sub(r'#\[(?:unsafe\(no_mangle\)|no_mangle)\]\n((?:#\[inline\(always\)\]\n)?pub unsafe extern "C" fn \w*pruv_hl_\w*\()', r'\1', text)
            if stripped == text:
                return False, "hv_strip_strong: no strong host-view shim in the bindings"
            with open(gen, "w") as fh:
                fh.write(stripped)
        rlib = llvm and spec.get("bindings_rlib")
        if rlib:
            link, err = bindings_rlib(gen, key, work, link, xlink)
            if err:
                return False, err
        with open(main, "w") as fh:
            text = open(drv).read()
            if rlib:
                fh.write('#![allow(dead_code, unused_imports)]\n')
            elif spec.get("gen_include"):   # the driver include!s the generated Rust itself at "@GEN@"
                fh.write('#![allow(dead_code, unused_imports)]\n')
                text = text.replace("@GEN@", gen.replace("\\", "/"))
            else:
                fh.write('#![allow(dead_code, unused_imports)]\n#[path = "%s"] mod sol;\n' % gen.replace("\\", "/"))   # Windows: a #[path] string takes no backslash escapes
            fh.write(text)
        exe = os.path.join(work, key + "_bin")
        r = subprocess.run([RUSTC, "-O", "--edition", "2021", main, "-o", exe] + link + xlink,
                           capture_output=True, text=True, timeout=300)
        if r.returncode != 0:
            return False, "rustc: " + r.stderr[-400:]
        for edition in spec.get("extra_editions", []):   # the host driver must also type-check on these Rust editions
            r = subprocess.run([RUSTC, "--edition", edition, "--emit=metadata", main, "-o", exe + "_" + edition + ".rmeta"]
                               + link + xlink, capture_output=True, text=True, timeout=300)
            if r.returncode != 0:
                return False, "rustc --edition %s: %s" % (edition, r.stderr[-400:])
        g6_count = bool(llvm and spec.get("g6_drop_balance"))   # G6 (G6_SPEC 13.4)
        env = dict(os.environ, PRUV_G6_COUNT="1") if g6_count else None
        if t.startswith(("g10p_", "g10a_")):
            # G10 proc: the fixture child (compiled once) and a fresh temporary directory for the driver
            child, child_err = proc_child()
            if child_err:
                return False, child_err
            with tempfile.TemporaryDirectory(prefix="g10p_run_", dir=work) as run_dir:
                p = subprocess.run([exe], capture_output=True, text=True, timeout=120,
                                   env=dict(env if env is not None else os.environ, PRUV_PROC_CHILD=child), cwd=run_dir)
        elif t.startswith("g10_"):
            with tempfile.TemporaryDirectory(prefix="g10_fs_", dir=work) as run_dir:
                p = subprocess.run([exe], capture_output=True, text=True, timeout=60, env=env, cwd=run_dir)
        else:
            p = subprocess.run([exe], capture_output=True, text=True, timeout=60, env=env)
        problems = []
        if "g7_joined" in spec and p.stderr.count("pruv test joined") != spec["g7_joined"]:
            problems.append("wrong joined worker count: " + p.stderr)
        if g6_count:
            m = re.search(r"pruv-g6-live: (-?\d+)", p.stderr)
            if m is None or m.group(1) != "0":
                problems.append("g6 live boxes at exit: %s (expected 0)" % (m.group(1) if m else "no report"))
        if p.returncode != spec["exit"]:
            problems.append("exit %d (expected %d): %s" % (p.returncode, spec["exit"], p.stderr[-1200:]))
        so, se = spec.get("stdout_contains"), spec.get("stderr_contains")
        if so is not None and so not in p.stdout:
            problems.append("stdout %r lacks %r" % (p.stdout[:150], so))
        if se is not None and se not in p.stderr:
            problems.append("stderr %r lacks %r" % (p.stderr[:150], se))
        sa = spec.get("stderr_absent")
        if sa is not None and sa in p.stderr:
            problems.append("stderr %r contains forbidden %r" % (p.stderr[:150], sa))
        sl = spec.get("stdout_lines")
        if sl is not None and p.stdout.splitlines() != sl:
            problems.append("stdout lines %r != %r" % (p.stdout.splitlines(), sl))
        if llvm:
            if spec.get("alloc_balance"):
                m = re.search(r"pruv-alloc-balance: (\d+) (\d+)", p.stderr)
                if not m:
                    problems.append("no pruv-alloc-balance line in stderr %r" % p.stderr[-150:])
                else:
                    # "alloc_adopted": N buffers move to the Rust host (Vec::from_raw_parts) and are
                    # freed by Rust, which this runtime counter does not see
                    # "alloc_taken": N host Vec<u8> buffers the runtime frees but never allocated
                    a = int(m.group(1)) + int(spec.get("alloc_taken", 0))
                    fr = int(m.group(2)) + int(spec.get("alloc_adopted", 0))
                    # A program whose arrays all live on the stack has no heap call, so 0 / 0 is the
                    # expected balance there; any heap allocator call in the module still requires a > 0
                    # (the module's own inline pruv_alloc / pruv_alloc_u8 definitions are not calls)
                    heap = re.search(r"^\s*(?!declare|define)[^\n]*@pruv_(?:node_)?alloc\w*\(", open(ll).read(), re.M)
                    if a != fr or (a <= 0 and heap):
                        problems.append("alloc balance %d allocs / %d frees" % (a, fr))
            ll_text = open(ll).read()
            if proj:   # G4: the exported-symbol check; spec.json "llvm_exports" lists the expected defined externals
                if "llvm_exports" not in spec:
                    problems.append("spec.json has no llvm_exports")
                else:
                    problems += exports_problems(ll_text, llvm_entry_exports(spec["llvm_exports"]))
            for s in spec.get("ll_contains") or []:
                if s not in ll_text:
                    problems.append("ll lacks %r" % s)
            for s in spec.get("ll_absent") or []:   # G5: strings that must not occur anywhere in the .ll
                if s in ll_text:
                    problems.append("ll contains forbidden %r" % s)
            if spec.get("abi_manifest_contains"):   # The --abi-manifest text (one JSON line)
                abi_text = open(abi_json).read() if os.path.exists(abi_json) else ""
                for s in spec["abi_manifest_contains"]:
                    if s not in abi_text:
                        problems.append("abi manifest lacks %r" % s)
            if spec.get("bindings_contains") or spec.get("bindings_absent"):   # G4: the generated Rust bindings (gen)
                bind_text = open(gen).read()
                for s in spec.get("bindings_contains") or []:
                    if s not in bind_text:
                        problems.append("bindings lack %r" % s)
                for s in spec.get("bindings_absent") or []:
                    if s in bind_text:
                        problems.append("bindings contain forbidden %r" % s)
            if spec.get("sig_equal"):   # Every `pub fn` line of the llvm bindings equals the rs/rust one
                rs_out = os.path.join(work, key + "_sig.rs")
                # the rust backend takes the same flags minus the llvm-only --abi-manifest pair
                allf = list(flags) + list(xflags)
                rflags = [x for k, x in enumerate(allf) if x != "--abi-manifest" and (k == 0 or allf[k - 1] != "--abi-manifest")]
                rc = pruvc(src, rs_out, rflags, "rust")
                if rc.returncode != 0:
                    problems.append("sig_equal: rust backend: %s" % (rc.stdout + rc.stderr)[-300:])
                else:
                    # every top-level `pub fn` line and the `pub fn` methods of top-level `impl` blocks (the helper
                    # modules' own impls are nested, so they stay out)
                    def sigs(text):
                        out, top_impl = [], None
                        for l in text.splitlines():
                            if l[:1] not in ("", " ", "\t", "}"):
                                top_impl = re.sub(r"\s*\{.*$", "", l.strip()) if l.startswith("impl") else None
                            if l.startswith("pub fn ") or (top_impl and l.lstrip().startswith("pub fn ")):
                                # a method keeps its `impl` header, so moving it to another type is a difference
                                head = top_impl + " :: " if top_impl and not l.startswith("pub fn ") else ""
                                # A `mut` binding pattern is not part of the signature
                                out.append(head + re.sub(r"([(,] *)mut ", r"\1", re.sub(r"\s*\{.*$", "", l.strip())))
                        return sorted(out)
                    want, got = sigs(open(rs_out).read()), sigs(open(gen).read())
                    if want != got:
                        diff = [x for x in got if x not in want] + [x for x in want if x not in got]
                        problems.append("sig_equal: llvm bindings differ from rs/rust: %r" % (diff[:2] or "order"))
            if spec.get("lto_symbols_absent") and "linker-plugin-lto" in link:
                # under the ThinLTO host link (tests/llvm_lto.py) an inlined entry leaves no symbol in the binary;
                # the object path (PRUV_LTO=off, Windows) keeps the call, so the check runs only here
                nm = shutil.which("nm") or shutil.which("llvm-nm")
                nmp = subprocess.run([nm, exe], capture_output=True, text=True) if nm else None
                if nmp is None or nmp.returncode != 0 or not nmp.stdout.strip():
                    problems.append("lto_symbols_absent: nm / llvm-nm failed or is missing: %s" % (nmp.stderr[-200:] if nmp else ""))
                else:
                    # exact names; Mach-O adds exactly one leading underscore
                    names = {l.split()[-1] for l in nmp.stdout.splitlines() if l.split()}
                    pre = "_" if sys.platform == "darwin" else ""
                    problems += ["binary keeps symbol %r (not inlined)" % s for s in spec["lto_symbols_absent"]
                                 if pre + s in names]
            bodies = body_functions(ll_text)
            for field, want in (("llvm_fn_contains", True), ("llvm_fn_absent", False)):
                for fn_name, pats in (spec.get(field) or {}).items():
                    btxt = bodies.get(fn_name)
                    if btxt is None:
                        problems.append("%s: no @%s__pruv_body( definition" % (field, fn_name))
                        continue
                    for s in pats:
                        if (s in btxt) != want:
                            problems.append("body of %s %s %r" % (fn_name, "lacks" if want else "contains", s))
        else:
            gc, ga = spec.get("gen_contains"), spec.get("gen_absent")   # gen_absent: G4 (strings that must not occur)
            if gc or ga:
                gen_text = open(gen).read()
                for s in gc or []:
                    if s not in gen_text:
                        problems.append("generated rs lacks %r" % s)
                for s in ga or []:
                    if s in gen_text:
                        problems.append("generated rs contains forbidden %r" % s)
        return not problems, "; ".join(problems)
    return safe(name, fn, {"sample": rel_sample(runtime_src(j, t)),
                           "backend": "llvm" if llvm else "rust", "flags": list(flags), "mode": None, "group": "runtime"})


def runtime_jobs(backend):
    llvm = backend == "llvm"
    tag = " [llvm]" if llvm else ""
    jobs = []
    specs = [(j, os.path.splitext(os.path.basename(j))[0]) for j in sorted(glob.glob(os.path.join(ROOT, "tests/runtime/*.json")))]
    # G4: project directories tests/runtime/g4_*/ (spec.json next to root.pruv and main.rs)
    specs += [(j, os.path.basename(os.path.dirname(j)))
              for j in sorted(glob.glob(os.path.join(ROOT, "tests/runtime/g4_*/spec.json")))]
    # G5: project directories tests/runtime/g5_*/ follow the same convention
    specs += [(j, os.path.basename(os.path.dirname(j)))
              for j in sorted(glob.glob(os.path.join(ROOT, "tests/runtime/g5_*/spec.json")))]
    specs += [(j, os.path.basename(os.path.dirname(j)))
              for j in sorted(glob.glob(os.path.join(ROOT, "tests/runtime/g7_*/spec.json")))]
    specs += [(j, os.path.basename(os.path.dirname(j)))
              for j in sorted(glob.glob(os.path.join(ROOT, "tests/runtime/g8_*/spec.json")))]
    # Flat rule-traced fixtures may also supply a runtime spec and a Rust driver.
    specs += [(j, os.path.splitext(os.path.basename(j))[0])
              for j in sorted(glob.glob(os.path.join(ROOT, "tests/spec/*.json")))]
    # Rule-traced project fixtures tests/spec/NAME/root.json with a Rust driver root.rs.
    specs += [(j, os.path.basename(os.path.dirname(j)))
              for j in sorted(glob.glob(os.path.join(ROOT, "tests/spec/*/root.json")))]
    for j, t in specs:
        try:
            spec = json.load(open(j, encoding="utf-8"))
            if os.path.dirname(j) == os.path.join(ROOT, "tests/spec") or os.path.basename(j) == "root.json":
                if "run" not in spec:
                    continue
                spec = spec["run"]
            if backend not in spec.get("backends", ["rust", "llvm"]):
                continue
            if llvm and isinstance(spec.get("llvm"), dict):   # G4: "llvm": {...} overrides fields on the llvm backend
                spec = dict(spec, **spec["llvm"])
            budget = spec.get("contract_budget")
            extra = ["--contract-budget", str(budget)] if budget is not None else []
            rows = []
            matrix = spec.get("flags_matrix")
            if matrix:
                for n, fl in enumerate(matrix):
                    rows.append((list(fl), "[%s]" % (" ".join(fl) or "default"), "_m%d" % n))
            else:
                rows.append((list(spec.get("flags", [])), "", ""))
        except Exception as e:
            err = repr(e)
            jobs.append(safe("runtime/" + t + tag, lambda err=err: (False, err),
                             {"sample": rel_sample(runtime_src(j, t)),
                              "backend": backend, "flags": None, "mode": "spec_error",
                              "group": "runtime"}))
            continue
        for flags, label, suffix in rows:
            name = "runtime/" + t + (" " + label if label else "") + tag
            jobs.append(runtime_job(j, t, spec, flags + extra, name, suffix, llvm))
    return jobs


GROUPS = ("must_reject", "examples", "runtime", "g3_proof", "g6_frontend", "g6_proof", "g9_frontend",
                        "g9_proof", "g4_frontend", "g4b_frontend", "g4b_proof", "g4_proof", "g5_frontend", "g5_reject", "g5_proof", "g10_frontend", "g10_proof", "g10_proc_frontend", "g10_proc_proof", "g10_async_frontend", "g10_async_proof", "g10_net_frontend", "g10_net_proof", "g7_frontend", "g7_proof", "s5_frontend", "s5_proof", "g8_frontend", "g8_proof", "l3_frontend", "l3_proof", "l3_abi", "spec_trace", "vacuity", "check_generated", "codegen_boundaries", "shim_edges")
USAGE = ("usage: run_all.py [--only must_reject|examples|runtime|g3_proof|g6_frontend|g6_proof|g9_frontend|g9_proof|g4_frontend|g4b_frontend|g4b_proof|g4_proof|g5_frontend|g5_reject|g5_proof|g10_frontend|g10_proof|g10_proc_frontend|g10_proc_proof|g10_async_frontend|g10_async_proof|g10_net_frontend|g10_net_proof|g7_frontend|g7_proof|s5_frontend|s5_proof|g8_frontend|g8_proof|l3_frontend|l3_proof|l3_abi|spec_trace|vacuity|check_generated|codegen_boundaries|shim_edges] [--skip GROUP,...] [--backend rust|llvm|both] "
         "[--sample-prefix PATH] [--compiler py|rs] [--compiler-path PATH] [--ir-tool PATH] [--list-rows [FILE]] [--compare-rows FILE] "
         "[--cache-dir DIR] [--verdicts FILE]")


def row_key(row, with_compiler=True):
    r = dict(row)
    if not with_compiler:
        r.pop("compiler", None)
    return json.dumps(r, sort_keys=True)


def build_rows(jobs):
    """One row dict per job (compiler added; name added only where keys would collide). Returns list parallel to jobs."""
    rows = []
    for job in jobs:
        r = dict(job.row) if job.row else {"sample": None, "backend": None, "flags": None, "mode": None, "group": None}
        r["compiler"] = DRIVER.name
        rows.append(r)
    count = {}
    for r in rows:
        count[row_key(r)] = count.get(row_key(r), 0) + 1
    for job, r in zip(jobs, rows):
        if count[row_key(r)] > 1 or r["sample"] is None:
            r["name"] = job.name
    # name may still collide if two jobs share a name; make it unique with an index
    seen = {}
    for r in rows:
        k = row_key(r)
        seen[k] = seen.get(k, 0) + 1
        if seen[k] > 1:
            r["dup"] = seen[k]
    return rows


def main():
    global WORK, DRIVER, IR_TOOL, VERDICTS
    argv = sys.argv
    DRIVER = CD.from_argv(argv)  # removes --compiler/--compiler-path from sys.argv in place
    if "--list-rows" in argv and "--compare-rows" in argv:
        print(USAGE)
        return 2
    list_rows = False
    list_file = None
    if "--list-rows" in argv:
        i = argv.index("--list-rows")
        list_rows = True
        if i + 1 < len(argv) and not argv[i + 1].startswith("--"):
            list_file = argv[i + 1]
            del argv[i:i + 2]
        else:
            del argv[i:i + 1]
    compare_file = None
    saved_rows = None
    if "--compare-rows" in argv:
        i = argv.index("--compare-rows")
        compare_file = argv[i + 1] if i + 1 < len(argv) else None
        if not compare_file or compare_file.startswith("--"):
            print(USAGE)
            return 2
        del argv[i:i + 2]
        try:
            with open(compare_file, encoding="utf-8") as fh:
                saved_rows = [json.loads(l) for l in fh.read().splitlines() if l.strip()]
        except (OSError, ValueError) as e:
            print("--compare-rows: cannot read %s: %r" % (compare_file, e))
            return 2
        old = [r for r in saved_rows if not isinstance(r, dict) or "group" not in r]
        if old:
            print("--compare-rows: %d row(s) in %s have no \"group\" key (old format); regenerate it with --list-rows" % (
                len(old), compare_file))
            return 2
    if "--ir-tool" in argv:
        i = argv.index("--ir-tool")
        tool = argv[i + 1] if i + 1 < len(argv) else None
        if not tool:
            print(USAGE)
            return 2
        tool = os.path.abspath(tool)
        if not (os.path.isfile(tool) and os.access(tool, os.X_OK)):
            print("--ir-tool: not an executable file: %s" % tool)
            return 2
        IR_TOOL = tool
        del argv[i:i + 2]
    sample_prefix = None
    if "--sample-prefix" in argv:
        i = argv.index("--sample-prefix")
        sample_prefix = argv[i + 1]
        del argv[i:i + 2]
    verdicts_file = None
    for opt in ("--cache-dir", "--verdicts"):
        if opt in argv:
            i = argv.index(opt)
            val = argv[i + 1] if i + 1 < len(argv) else None
            if not val:
                print(USAGE)
                return 2
            val = os.path.abspath(val)
            if opt == "--cache-dir":
                CACHE_FLAGS[:] = ["--proof-cache", os.path.join(val, "proofs"), "--module-cache", os.path.join(val, "modules")]
            else:
                verdicts_file, VERDICTS = val, {}
            del argv[i:i + 2]
    only = None
    if "--only" in sys.argv:
        i = sys.argv.index("--only")
        only = sys.argv[i + 1] if i + 1 < len(sys.argv) else None
        if only not in GROUPS:
            print(USAGE)
            return 2
    skip = ()
    if "--skip" in sys.argv:
        i = sys.argv.index("--skip")
        skip = sys.argv[i + 1].split(",") if i + 1 < len(sys.argv) else [None]
        if not all(g in GROUPS for g in skip):
            print(USAGE)
            return 2

    def wanted(group):
        return only in (None, group) and group not in skip
    # The unfiltered row inventory includes both backends.
    backend = "both" if list_rows else "rust"
    if "--backend" in sys.argv:
        i = sys.argv.index("--backend")
        backend = sys.argv[i + 1] if i + 1 < len(sys.argv) else None
        if backend not in ("rust", "llvm", "both"):
            print(USAGE)
            return 2
    backends = ["rust", "llvm"] if backend == "both" else [backend]
    sweep_stale_work()
    # SIGHUP does not exist on Windows
    for name in ("SIGTERM", "SIGHUP"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), _terminate)
    WORK = tempfile.mkdtemp(prefix=WORK_PREFIX)
    with open(os.path.join(WORK, ".owner"), "w") as f:
        f.write("%d\n" % os.getpid())
    passed = total = 0
    try:
        jobs = []
        if wanted("must_reject"):
            jobs += must_reject_jobs()
        if wanted("g3_proof"):
            jobs += g3_proof_jobs()
        if wanted("g6_frontend"):
            jobs += g6_frontend_jobs()
        if wanted("g6_proof"):
            jobs += g6_frontend_jobs("g6_proof", "proof", (("default", []),))
        if wanted("g9_frontend"):
            jobs += g9_frontend_jobs()
        if wanted("g9_proof"):
            jobs += g9_proof_jobs()
        if wanted("g4_frontend"):
            jobs += g4_frontend_jobs()
        if wanted("g4b_frontend"):
            jobs += g4b_frontend_jobs()
        if wanted("g4b_proof"):
            jobs += g4b_proof_jobs()
        if wanted("l3_abi"):
            jobs += l3_abi_jobs()
        if wanted("spec_trace"):
            jobs += spec_trace_jobs()
        if wanted("vacuity"):
            jobs += vacuity_jobs()
        if wanted("check_generated"):
            jobs += check_generated_jobs()
        if wanted("codegen_boundaries"):
            jobs += codegen_boundaries_jobs()
        if wanted("shim_edges"):
            jobs += shim_edges_jobs()
        if wanted("g4_proof"):
            jobs += g4_proof_jobs()
        if wanted("g10_frontend"):
            jobs += g10_frontend_jobs()
        if wanted("g10_proof"):
            jobs += g10_frontend_jobs("g10_proof", "proof", (("default", []), ("infer", ["--infer"])))
        if wanted("l3_frontend"):
            jobs += g10_frontend_jobs("l3_frontend", "frontend", base="l3")
        if wanted("l3_proof"):
            jobs += g10_frontend_jobs("l3_proof", "proof", base="l3",
                                      modes=(("default", []), ("infer", ["--infer"])))
        if wanted("g10_proc_frontend"):
            jobs += g10_proc_frontend_jobs()
        if wanted("g10_proc_proof"):
            jobs += g10_proc_proof_jobs()
        if wanted("g10_async_frontend"):
            jobs += g10_async_frontend_jobs()
        if wanted("g10_net_frontend"):
            jobs += g10_net_frontend_jobs()
        if wanted("g10_async_proof"):
            jobs += g10_async_proof_jobs()
        if wanted("g10_net_proof"):
            jobs += g10_net_proof_jobs()
        if wanted("g8_frontend"):
            jobs += g8_frontend_jobs()
        if wanted("g8_proof"):
            jobs += g8_proof_jobs()
        if wanted("s5_frontend"):
            jobs += s5_frontend_jobs()
        if wanted("s5_proof"):
            jobs += s5_proof_jobs()
        if wanted("g7_frontend"):
            jobs += g7_frontend_jobs()
        if wanted("g7_proof"):
            jobs += g7_proof_jobs()
        if wanted("g5_frontend"):
            jobs += g5_frontend_jobs()
        if wanted("g5_reject"):
            jobs += g5_reject_jobs()
        if wanted("g5_proof"):
            jobs += g5_proof_jobs()
        for b in backends:
            if wanted("examples"):
                jobs += examples_jobs(b)
            if wanted("runtime"):
                jobs += runtime_jobs(b)
        if sample_prefix is not None:
            jobs = [job for job in jobs if job.row and job.row.get("sample", "").startswith(sample_prefix)]
        rows = build_rows(jobs)
        if list_rows:
            lines = sorted(row_key(r) for r in rows)
            text = "".join(l + "\n" for l in lines)
            if list_file:
                with open(list_file, "w", encoding="utf-8") as fh:
                    fh.write(text)
            else:
                sys.stdout.write(text)
                sys.stdout.flush()
            return 0
        failed_rows = []
        workers = int(os.environ.get("PRUV_TEST_JOBS") or 0) or os.cpu_count() or 4
        with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
            futures = [pool.submit(job) for job in jobs]
            try:
                for idx, fut in enumerate(futures):  # original order, streamed
                    name, ok, detail = fut.result()
                    total += 1
                    passed += 1 if ok else 0
                    if not ok:
                        failed_rows.append(rows[idx])
                    line = "%s %s" % ("PASS" if ok else "FAIL", name)
                    if not ok and detail:
                        line += "  -- " + detail.strip().replace("\n", " ")[:400]
                    print(line, flush=True)
            except KeyboardInterrupt:
                pool.shutdown(wait=False, cancel_futures=True)
                raise
    finally:
        shutil.rmtree(WORK, ignore_errors=True)
    print("compiler: %s" % DRIVER.name)
    print("object path: %s" % ("pruvc-ir-tool (%s)" % IR_TOOL if IR_TOOL else "clang"))
    if not IR_TOOL and llvm_lto._plan:   # only filled when an llvm row was built
        p = llvm_lto.plan(RUSTC, CLANG)
        print("llvm link: %s" % ("lto (%s)" % p["clang"] if "clang" in p else "objects (%s)" % p["reason"]))
    print("TOTAL %d/%d" % (passed, total))
    rc = 0 if passed == total else 1
    if verdicts_file:
        with open(verdicts_file, "w") as f:
            for k in sorted(VERDICTS):
                f.write(json.dumps([json.loads(k), sorted(VERDICTS[k])]) + "\n")
    if saved_rows is not None:
        # scope comes from the arguments (--only/--skip/--backend), not from the rows that actually ran
        scope = set()
        null_backend = ("must_reject", "g3_proof", "g6_frontend", "g6_proof", "g9_frontend", "g9_proof", "g4_frontend",
                        "g4b_frontend", "g4b_proof", "g4_proof", "g5_frontend", "g5_reject", "g5_proof", "g10_frontend", "g10_proof", "g10_proc_frontend", "g10_proc_proof", "g10_async_frontend", "g10_async_proof", "g10_net_frontend", "g10_net_proof", "g7_frontend", "g7_proof", "s5_frontend", "s5_proof", "g8_frontend", "l3_frontend", "l3_proof", "l3_abi", "spec_trace", "vacuity", "check_generated", "codegen_boundaries", "shim_edges")
        for g in null_backend + ("examples", "runtime", "g8_proof"):
            if wanted(g):
                # g8_proof always runs both backends (whatever --backend says) plus one backend-free bundle row.
                for b in ([None] if g in null_backend else ["rust", "llvm", None] if g == "g8_proof" else list(backends)):
                    scope.add((g, b))
        in_scope = [r for r in saved_rows if (r.get("group"), r.get("backend")) in scope
                    and r.get("only_compiler") in (None, DRIVER.name)]
        outside = len(saved_rows) - len(in_scope)
        saved_compilers = set(r.get("compiler") for r in in_scope)
        with_c = saved_compilers == {DRIVER.name}
        saved_keys = [row_key(r, with_c) for r in in_scope]
        run_keys = [row_key(r, with_c) for r in rows]
        saved_set, run_set = set(saved_keys), set(run_keys)
        missing = sorted(saved_set - run_set)
        extra = sorted(run_set - saved_set)
        failed = sorted(set(row_key(r, with_c) for r in failed_rows))
        if not with_c and in_scope:
            print("note: saved compiler %s != this run's %s; compiler field ignored" % (
                sorted(str(c) for c in saved_compilers), DRIVER.name))
        for k in missing:
            print("MISSING row %s" % k)
        for k in extra:
            print("EXTRA row %s" % k)
        for k in failed:
            print("FAIL row %s" % k)
        print("rows: %d saved (%d outside this run's scope), %d run, missing %d, extra %d, failed %d" % (
            len(saved_rows), outside, len(run_keys), len(missing), len(extra), len(failed)))
        if missing or extra or failed:
            rc = 1
    return rc


if __name__ == "__main__":
    sys.exit(main())
