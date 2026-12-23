# G4b: Packages, Versions, Proof Reuse, and Trust Reports

Status: implemented. Follows G4b-0 (`docs/G4B_LIB_SPEC.md`).
Owns the work that `docs/G4_SPEC.md` section 15 defers to G4b.

## 1. Goal and foundation

G4b-0 lets several programs share one copy of a module file, but the shared files are still mounted into the
consumer's namespace: a library module refers to its siblings as `crate::OTHER`, so every consumer must declare the
library's own dependencies (`lines` needs `json`, `lex`, `parse`), and every consumer re-proves every shared definition
on every compile (G8 section 5 rule 1 applies the same policy to std).

G4b fixes four things, in this order:

1. **Package identity and namespaces.** A package is a directory with a manifest. Inside a package, `crate` means that
   package's root. A consumer mounts a dependency at a name of its choice and never declares the dependency's own
   dependencies. One package is loaded, proved and emitted once per program even when several packages depend on it.
2. **Versions.** One version per package name per program; requirements are checked, not solved.
3. **Trust report.** Every compile can list every place where something is accepted without proof, per package.
4. **Proof reuse.** An opt-in local cache skips solver calls whose exact input was already proved.

Separate code generation is not a goal: output stays one flat Rust file per program (G4 section 6), monomorphization
stays whole-program.

### 1.1 Repository facts

Facts read from the tree for this design (Python paths under `pruvc/`; `CORE`, `PROOF` = `pruvc-rs/crates/pruv-core/src`,
`pruvc-rs/crates/pruv-proof/src`).

Trust points that exist today (there is no `assume`, `axiom` or `admit` syntax):

- `trusted rust fn NAME(...) ... = "::path";` (`vparser.py:259`, `:707`; `CORE/parser.rs:248`, `:1028`). Its `ensures`
  is assumed at call sites and only domain-checked, never proved (`verify.py:2855`; `PROOF/symbolic.rs:4038`).
- Built-in catalog operations: collections (`Vec`, `Map`, `String`), `File`, `Process`, `Net`, `Loop`. Their contracts
  are models written in the compiler and trusted (`foreign.py:56`-`129`; `CORE/foreign.rs:239`-`544`).
- Builtins (`len`, `alloc`, `copy`, `print`, `substr`, ...) are modeled directly by the verifier; they are part of the
  compiler, like the catalog, but have no per-use record.
- Flags: `--no-verify` (no proof at all), `--trust-callers` (host entries call bodies without checking `requires`;
  recorded nowhere today), `--foreign-checks requires|all|off` (runtime checks around trusted functions; recorded as
  `check_mode`), `--rust-extern` and `--rust-search` (outside Rust code linked into the build).

Existing provenance output: the foreign manifest `<out>.foreign.json`, schema `pruv-foreign-v1`, written only for Rust
source output (`foreign_codegen.py:43`; `CORE/foreign_codegen.rs:82`). Fields: `backend`, `check_mode`,
`rustc_checked`, `trusted[]` (`name`, `path`, `line`, `col`, `effects`, `requires`, `ensures`, `reachable`),
`catalog[]` (`op`, `type_args`), `externs[]` (`name`, `path`). It has no package, version, content hash, solver or
flag fields other than `check_mode`. The proof trace `pruv-trace-v2` records the SMT2 text of every attempt
(`verify.py:120`; `PROOF/obligation.rs:422`). There is no general JSON report.

Verification unit and solver call:

- Every definition is verified on every compile. Callers see callee contracts, never bodies. Inputs to one obligation
  are the path condition, guards, optionally the aggregate lemmas, and the negated obligation; it is first tried
  without lemmas and retried with them (`verify.py:1128`; `PROOF/obligation.rs:303`, `:392`). Type declarations,
  refinement expansion, `--infer` candidates, G9 measures and generic substitution all reach the solver only through
  that query.
- Each attempt builds a fresh solver and calls check exactly once: Python `Model.prove` inner `run`
  (`sol.check()`, `verify.py:1164`), Rust `run_attempt` (`sol.check()`, `PROOF/obligation.rs:419`, wrapping `Z3_solver_check` at
  `PROOF/sys.rs:862`). Inference uses the same path through `_probe_attempts`.
- Python shares one z3 context across the program; Rust builds a fresh Z3 context per function (`PROOF/lib.rs:78`,
  `:119`).
- The SMT2 text is rendered only when tracing (`sol.sexpr()` / `Solver::to_smt2()`, prefixed by the
  `set-option` lines for timeout, rlimit and seed).
- Options per attempt: timeout 8000 ms (`verify.py:11`, `:61`); inference uses rlimit 100000, timeout 500 ms, seed 0,
  at most 64 candidates, 512 attempts and 5 s wall time. No user flag sets any of them.
- Solver: Python `z3-solver==5.3.3.0` (pinned in CI); Rust the vendored libz3 (`z3 =0.22.0`, `z3-sys =0.14.1`,
  `z3-src =503.3.0`). Both expose the full version (`z3.get_full_version()`; `Z3_get_full_version`, `PROOF/sys.rs:149`).
- No proof cache, fingerprint or reuse exists.

Names: the G4 symbol allocator emits `pruv_m_f_` / `pruv_m_t_` plus a count and length-prefixed path components
(`modules.py:32`, `:39`; `CORE/modules.rs:48`, `:57`). G4b-0 library files display as `@lib/NAME.pruv` and mount at
`crate::NAME`; the physical directory is not part of identity (`modules.py:144`; `CORE/modules.rs:222`).

Cost: importing std adds about 170 ms (Python) and 118 ms (Rust) per compile, for parse, check, prove and emission of
its 12 bodies (macOS arm64 median). A larger root costs seconds (16.5 s for the full Rust-compiler
run of one of them). The proof cost of each shared `bench/l3/lib`
module has never been measured separately.

Transitive declarations today: every program root lists the shared modules it needs only through others, e.g. `json`
`a5_root.pruv:2` declares `json, lex, parse, lines` because `lines.pruv` calls `crate::lex::validate_utf8` and
`crate::parse::scan`. The loader follows explicit `mod`
lists only (`modules.py:138`; `CORE/modules.rs:193`).

Further facts:

- `bench/l3/lib/` holds seven modules. Their `crate::` references form this graph: `json`, `lex`, `tail` use no other
  module; `jstr` uses `json`; `parse` uses `json`, `lex`; `lines` uses `json`, `lex`, `parse`; `access` uses `json`,
  `jstr`. `jstr.pruv:2` declares `trusted rust fn utf8_to_string`, so a trust point already lives in shared code.
- No lib module uses `crate::std`.
- The Python compiler runs on Python 3.9 (no `tomllib`). The Rust workspace already depends on `serde_json` and has no
  TOML or SHA-256 crate.

### 1.2 Non-goals

No registry, no network access from the compiler, no Git or archive sources, no publishing, no workspace feature, no
features/conditional compilation, no re-exports or `use`, no several versions of one package in a program, no
pre-verified artifacts from other machines, no proof hints, no contract-aware SemVer checker, no build of separate
object files per package.

## 2. Decisions on the ten options

The options come from a survey of existing package systems.

| # | Option | Decision | Reason |
|---|---|---|---|
| 1 | Separate package identity from import name | Adopt | The identity is the `name` in the package's own manifest; the mount name is the dependency key in the consumer's manifest. Without the split, two consumers that mount the same package under different names would get two copies, and a rename would change symbols. Diagnostics show the identity, so the extra complexity is one rule (section 4.3). |
| 2 | Major version in the path (Go `/v2`) | Reject | It exists to let two majors coexist (option 4), which G4b rejects. With one version per name the major is just a field. |
| 3 | Minimal version selection | Adopt the rule, implement only the check | With path sources each package has exactly one available version, so selection degenerates to "the found version satisfies every requirement". The MVS rule (pick the highest minimum, never the newest) is fixed now so that a later source kind with several versions cannot change the result of an existing graph (section 5). |
| 4 | Incompatible versions coexist (Cargo) | Reject | Two versions of one package give two nominal types with the same source name and two proofs of the same code. Proof facts about one version's `Value` would not apply to the other's, and the research notes show users already struggle with this in Cargo. The cost of rejecting is a resolution error, which is visible and fixable. |
| 5 | Pin transitive revisions in a lock file | Hold | Path sources have no revision to pin; a lock would only repeat what the manifests already determine. The lock format is designed together with the first source kind that has revisions (section 9). Provenance for proofs is covered by content hashes in the trust report (section 6). |
| 6 | Pre-verified bundle matched on tool and options (Dafny `.doo`) | Reject | It moves trust to whoever built the bundle. Pruv's rule since G4 section 5 and G8 section 5 is that no compile succeeds on a definition that was not proved. A local cache (option 7) gets most of the saving without importing foreign claims. |
| 7 | Per-module dependency hash and proof cache | Adopt, as a content-addressed solver cache | Key on the canonical text of the assertions sent to the solver plus solver identity and limits, not on a dependency graph of hashes. Exact invalidation then needs no analysis: a changed callee contract changes an assertion text. Only proved (`unsat`) answers are stored, so a stale or corrupt entry can at worst repeat an earlier proof of the identical query. Opt-in and reported as a trust point (section 7). |
| 8 | Proof hint replay (F* `.hints`) | Hold | No measured unstable proof in the repository motivates it, hints need upkeep, and the solver still runs. Revisit when a Q bundle records a proof that flips between runs. |
| 9 | Explicit report of trust assumptions | Adopt | Packages make it normal to compile code one did not write; the user must be able to see `trusted rust fn`, foreign declarations, unchecked flags and cache use without reading every file (section 6). |
| 10 | Library set aligned to tool releases (Isabelle AFP) | Hold, std only | std is already bundled with the compiler (G8). There is no second curated library to align. |

## 3. Manifest

A package is a directory containing `pruv.json`. JSON is chosen because both compilers already parse it
(Python `json`, Rust `serde_json`); TOML would need a new parser on Python 3.9 and a new crate.

```json
{
  "name": "lines",
  "version": "0.1.0",
  "root": "lines.pruv",
  "dependencies": {
    "json": { "path": "../json", "version": "0.1" },
    "lex": { "path": "../lex", "version": "0.1" },
    "parse": { "path": "../parse", "version": "0.1" }
  }
}
```

Rules (both compilers, same diagnostics):

1. UTF-8 JSON object. Keys `name`, `version`, `root` are required; `dependencies` is optional (missing = `{}`), and so is
   `raw_entries` (rule 7). Any other
   key, a duplicate key, or a wrong type is `pkg/manifest_invalid` naming the key.
2. `name`: `[a-z][a-z0-9_]*`, no `__`, not starting with `pruv_`, not `std`, not `crate`, not a reserved name.
3. `version`: `MAJOR.MINOR.PATCH`, each a decimal without leading zeros, each at most 2^31 - 1. No pre-release or
   build suffix.
4. `root`: a relative path with `/` separators, no `..` segment, ending in `.pruv`, naming an existing file inside the
   package directory. Child modules of the root follow G4 section 2 relative to the root's directory.
5. `dependencies`: object from mount name to entry. Mount names follow module-name rules (G4 section 2) and are not
   `std`. An entry has exactly `path` (relative, `/` separators, `..` allowed, names a directory containing
   `pruv.json`) and `version` (a requirement, section 5).
6. The manifest file is never written by the compiler.
7. `raw_entries` (optional, program package only): how the generated raw host entries are exposed, `"crate"`
   (`pub(crate)` behind a host adapter), `"unsafe"` (a documented `pub unsafe fn`) or `"c"` (`"crate"` plus, in LLVM
   bindings, the C handle adapter `pruv_c`). A raw entry takes arbitrary
   buffers, so a public safe raw entry is never an option: `"pub"`, `"public"` and `"safe"` are rejected with their own
   message, any other value with `expected "crate", "unsafe" or "c"`, a non-string with `expected a string`, and the key in a
   dependency manifest with `only the program package chooses raw entry visibility` (all `pkg/manifest_invalid`).
   Missing = today's output. The frontend records the choice (`Program.raw_entries`); both Rust codegens and the
   bindings apply it (SPEC.md "Raw entries").

CLI: `--manifest PATH` names the program's own manifest. The positional input must be the same file as that manifest's
`root` (canonical file identity), otherwise a usage error `--manifest root does not match the input file`. `--manifest`
and `--lib` together are a usage error. Without `--manifest` nothing in this document applies and every current output
is unchanged.

## 4. Packages in the program

### 4.1 Loading

1. Load the program manifest, then resolve dependencies depth-first in key order. Each dependency directory is
   canonicalized; its manifest is read once per canonical directory.
2. The package graph must be acyclic: `pkg/dependency_cycle`, listing the names on the cycle in order.
3. In any package root file (the program root is the root of the program's own package), `mod NAME;` resolves as:
   - `NAME` is a key of that package's `dependencies` and no local `NAME.pruv` exists: mount that package.
   - local file exists and not a dependency key: the ordinary G4 local module.
   - both: `pkg/mount_conflict` (same message shape as `parse/lib_module_conflict`).
   - neither: the existing `parse/module_file` error; the hint also says `or add NAME to dependencies`.
   `mod NAME;` in a non-root module never resolves to a dependency.
4. Every dependency key must be mounted by exactly one `mod` in that package's root: an unmounted key is
   `pkg/unused_dependency`. This keeps "declared" equal to "loaded and proved".
5. `mod std;` keeps its G8 meaning only in the program root. In a dependency's root it is `pkg/std_in_dependency`
   (deferred, section 9).

### 4.2 Names

1. Inside a package, `crate` denotes that package's root. A dependency mounted as `mod json;` is reached as
   `crate::json::item` from any module of the mounting package, exactly as a local child module would be.
2. A package sees only its own modules and the packages it mounts. It never sees its consumer, its siblings or its
   dependencies' dependencies. There is no re-export; a consumer that calls `json` directly mounts `json` itself.
3. G4 visibility applies at package boundaries unchanged: only `pub` items of a mounted package's modules are usable.
4. Host entries (`--rust-bindings`, native entry, checked host wrappers) are exactly the program root's, as in G4.
   A dependency root's `pub fn` is an ordinary public Pruv function.

### 4.3 Identity

1. Package identity is the manifest `name`. A program contains at most one package per name. Two canonical directories
   with the same name, or one name reached with two different `version`s, is `pkg/identity_conflict` listing both
   display paths and versions.
2. A package mounted by several packages (a diamond, e.g. the program and `lines` both mount `json`) is loaded,
   checked, proved and emitted once. Its nominal types are one type everywhere: a `crate::json::Value` produced by
   `lines` is the program's `crate::json::Value`. Mount names may differ (`mod js;` with key `js` pointing at package
   `json`); identity does not.
3. The program's own package keeps today's identities, display paths and generated names byte for byte, so adding a
   manifest with no dependencies changes no output except the trust report (section 6).
4. Declaration identity of a dependency item is `(package name, module path inside the package, item name)`.
   Diagnostics, traces and contract panic text spell it `@NAME::module::item` (`@json::parse_value`). The `@` keeps it
   distinct from consumer paths and is never valid source syntax.
5. Display path of a dependency file is `@pkg/NAME/<path relative to the package directory>`
   (`@pkg/json/json.pruv`). No machine path appears in any deterministic output.
6. Symbol allocation (G4 section 6) gains one kind pair for dependency items: `pruv_p_f_` and `pruv_p_t_`, followed by
   the same length-delimited component encoding with the package name as the first component. Program-package items
   keep `pruv_m_f_` / `pruv_m_t_` and root source spellings. G3 specialization keys include the package name as part of
   the declaration identity.

### 4.4 Proof and emission

Nothing about proof changes: every definition of every loaded package is verified on every compile (unless the proof
cache of section 7 is enabled), calls across packages use the G4 call rule, a failing or unknown proof in any package
fails the compile with the ordinary stage and code and the dependency's display path. `--no-verify`, `--trust-callers`
and `--foreign-checks` apply program-wide as today. Output is one Rust file; foreign manifests keep every used trusted
declaration including those in dependencies.

## 5. Versions

1. A requirement is `MAJOR`, `MAJOR.MINOR` or `MAJOR.MINOR.PATCH` and means "at least this, same compatibility line".
   The compatibility line is the major when it is at least 1, otherwise `0.MINOR` (so `0.1` does not accept `0.2.0`).
   Missing parts are 0.
2. With path sources the version is whatever the dependency manifest says. Every requirement on a name must be satisfied
   by it, otherwise `pkg/version_unsatisfied` listing each requiring package, its requirement, and the found version.
3. Rule fixed for later source kinds with several available versions: per name, select the highest minimum among all
   requirements reachable in the selected graph (Go MVS), never a newer version than some requirement asks for;
   requirements from different compatibility lines are `pkg/version_unsatisfied`, never two copies.
4. Compatibility is a promise by the author, not checked. The design records which contract changes break consumers:
   strengthening requires, weakening ensures, removing or renaming a public item.
   A checker is deferred (section 9).

## 6. Trust report

`--trust-report PATH` writes a JSON file. Apart from the `compiler` object it is the same bytes from both compilers for
the same input and flags. It is
written for every compile that reaches the end of checking, including failing proofs, so a user can see what a failed
compile would have trusted. It is allowed with and without `--manifest` (the program then has one package, named `""`
when there is no manifest).

```json
{
  "format": 1,
  "compiler": { "impl": "rs", "version": "<compiler version>", "solver": "<full Z3 version>" },
  "flags": { "verify": true, "trust_callers": false, "foreign_checks": "requires", "infer": false,
             "rust_extern": [], "rust_search": [], "proof_cache": false },
  "packages": [
    {
      "name": "jstr", "version": "0.1.0", "display": "@pkg/jstr",
      "sha256": "<hex over the files loaded from this package>",
      "trusted": [
        { "kind": "trusted_rust_fn", "item": "@jstr::utf8_to_string",
          "file": "@pkg/jstr/jstr.pruv", "line": 2, "reachable": true }
      ],
      "catalog": [ { "op": "map_updated", "type_args": ["..."] } ]
    }
  ],
  "proof_cache": { "hits": 0, "misses": 0, "stores": 0 }
}
```

1. `packages` is sorted by name; the program package is first. A package with nothing trusted still appears, with
   `"trusted": []`, so the report doubles as the list of exact sources the result depends on.
2. `sha256` is over the files loaded from that package in load order, each as `<display path>\0<byte length>\0<bytes>`.
   Rust gets SHA-256 from the `sha2` crate (one new dependency); Python from `hashlib`.
3. Trust points, from the survey in section 1.1, are a closed list:
   - per package, `trusted`: one entry per `trusted rust fn`, kind `trusted_rust_fn`, with item, file, line, and the
     `reachable` value the foreign manifest already computes; sorted by file then line.
   - per package, `catalog`: the built-in catalog operations (collections, `File`, `Process`, `Net`, `Loop`) used by
     that package's code, as `{op, type_args}` exactly as the foreign manifest's `catalog[]`, sorted.
   - program-wide, `flags`: `verify` (false under `--no-verify`), `trust_callers`, `foreign_checks`, `infer`,
     `rust_extern` and `rust_search` (the values exactly as given on the command line, in flag order), `proof_cache`.
   - program-wide, `compiler`: implementation, compiler version and full solver version. Builtins and catalog models
     are part of the compiler, so this object names that trusted base; builtin uses are not listed one by one.
   Adding an unproved construct to the language later must add a kind; G4b-2 adds a fixture that fails when a trust
   construct in either parser or catalog has no report case.
4. Relation to the foreign manifest: `pruv-foreign-v1` is unchanged and still written only for Rust source output.
   The trust report reuses the same collection code (so the two never disagree), adds package, version, hash, flag and
   compiler fields, and is available for every backend.
5. Only items that are loaded count; there is no new transitive "uses" analysis beyond the existing `reachable`. A
   loaded trusted function is listed even if nothing calls it, matching the rule that every loaded definition is part
   of the program.
6. `proof_cache` counts are 0 when the cache is off.

Implementation decisions fixed in G4b-2:

7. When: after verification finishes (proved or not) and before the compile returns its proof diagnostics or emits.
   A compile that stops earlier (usage, manifest, parse, check errors) writes no report. If the report's in-memory
   collection (rule 8) raises a language error, that error is the compile's result and no report is written; the same
   error would stop Rust-source output.
8. Collection: the report runs the Rust-source generator in memory once (mono, then `gen_rust` with `verified` equal to
   the `verify` flag), whatever the backend and whatever the proof outcome, and keeps only its trust data. The
   generator records, next to its global first-use catalog, a per-package set of `{op, type_args}`: every
   `catalog_helper` call adds the entry to the package of the function being emitted (no dedup across packages). A
   function's package is its declaration's package, so a mono instance of a dependency generic belongs to the
   dependency. `reachable` is the existing `called` set.
9. Package of a trusted function or emitted function: identity `@NAME::...` belongs to package `NAME`, anything else to
   the program package. `item` is the identity (`crate::m::f`, `@jstr::utf8_to_string`; the plain name in a legacy
   single-file program). `file` is the file's display path, `line` the plain line.
10. Packages: every package in the graph. The program package has `display` `""`; a dependency has `@pkg/NAME`.
    Without `--manifest`: one package `{"name": "", "version": "", "display": ""}`.
11. Hash input: the files of a package in module load order (root-first depth-first, a diamond package once), each
    read again as raw bytes from the path the loader opened. A legacy single-file program hashes its one input file
    under its basename. The bundled `@std/std.pruv` is not hashed: it belongs to the compiler, named by
    `compiler.version`. A report path equal to the input or to an output path (`-o`, `--rust-bindings`, `--also-llvm`,
    `OUT.foreign.json`) is a usage error (exit 2).
12. `compiler.version` is the `pruvc` crate version (`CARGO_PKG_VERSION`, currently `0.0.1`); Python has the same
    constant. `compiler.solver` is the full Z3 version string. `flags.rust_extern` / `rust_search` are the raw flag
    values (`NAME=PATH`, `DIR`) in command-line order.
13. Format: keys sorted, two-space indent, non-ASCII kept, `\n` at the end (the foreign manifest's printer).
    `catalog` is sorted by `(op, type_args)` and deduplicated within a package.

## 7. Proof cache

`--proof-cache DIR` enables a local, content-addressed cache of solver answers. Off by default, so the G8 policy
"every compile re-proves" stays the default behavior.

1. Key: SHA-256 over `<compiler id>\0<full solver version>\0<key text>`. The compiler id is the implementation
   (`py` or `rs`) and its version string, plus the compiler code identity for Rust. The solver version is `z3.get_full_version()` / `Z3_get_full_version`. The
   key text starts with the `set-option` lines for timeout, rlimit and seed that the trace records for the attempt,
   followed by one digest per solver assertion (rule 9). The options are therefore part of the key, so an inference
   attempt (500 ms, rlimit 100000, seed 0) and a verification attempt (60000 ms) of the same formula have different
   keys. Nothing else (file paths, package names, definition names) is in the key. The design first used the trace's
   SMT2 text (`sol.sexpr()`) as the key text; G4b-3 measured rendering it on every attempt at 3 to 13 times the
   cache-off compile time on larger programs, so the key text became the per-assertion form of rule 9.
2. On a cache hit the compiler uses the stored answer instead of calling the solver. Only `unsat` answers (the
   obligation is proved) are stored. `sat` (counterexample) and unknown are never stored, so failure output, models
   and inference search on failures always come from a live solver.
3. Rust uses local append-only logs in `DIR/pruv-store-1`. The 16-byte header is
   `pruv-store 1 Q\n\0` (F for functions). Each record has marker 0xA5, ASCII kind, little-endian u16
   payload length, 32-byte key, payload (empty for queries), and the first eight SHA-256 bytes of those fields.
   Readers stop at the first incomplete or invalid record. Writers take an exclusive lock on a separate
   `lock` file, merge concurrent writes, truncate invalid tails and append buffered records per function.
   Network filesystems are unsupported. Python keeps its legacy prefix directories, ignored by Rust.
4. Applies to every solver call, including invariant inference and G9 measure obligations, because it sits at the
   one check call per attempt (section 1.1: `verify.py:1164`, `PROOF/obligation.rs:419`). A hit records the attempt in
   the trace with its usual fields and `"cached": true`. Unknown, timeout, `canceled` and errors are never success and
   never stored.
5. Soundness argument: a hit returns `unsat` only when every assertion of the query has the same canonical SMT-LIB
   text (rule 9), in the same order, as a query that the same solver once answered `unsat` with the same options.
   That text declares every sort (datatypes with their constructors), function and constant the assertion uses, so
   equal canonical texts are the same formulas up to the names of `let` bindings, a renaming of bound variables and a
   renaming of fresh constants. The key records, for each assertion, the query-wide number of each fresh name it
   declares, so equal keys rename free fresh constants consistently over the whole query (one bijection, sharing
   between assertions kept); a bound variable is local to its assertion. Unsatisfiability does not depend on those
   names. The trust that remains is in SHA-256, in Z3's printer (`Z3_benchmark_to_smtlib_string`) and in the
   cache directory's integrity (anyone who can write `DIR` can insert answers). That is why use is reported
   (section 6) and why entries carry no data the solver did not produce.
6. Rust rotates `q.<generation>.log` above 64 MiB and `fn.<generation>.log` above 8 MiB.
   Only the latest two generations are read. Hits in the previous generation migrate to the current one.
   Cleanup is best effort. Deleting the cache between runs is safe.
7. Key texts must be deterministic for the same input for hits to happen. A nondeterministic key costs a saving; it
   never gives an unsound result. Z3 output depends on context state in three ways, and rule 9 removes each one:
   - Z3 names `let` bindings after internal AST ids, which shift with what the context created before.
   - Z3 numbers fresh constants (`k!14`) and fresh bound variables (`j!q14`, `t!dk3`) with context-wide counters.
     In Python the counter also moves during solver calls, so it differs between a compile that calls the solver
     and one that hits.
   - The printer binds a subterm with `let` when its reference count is above one. That count includes other live
     terms and the solver's own references, on both compilers (Rust's non-reference-counted context still counts
     internal references), so it also differs between a compile that calls the solver and one that hits.

   G4b-3 measured cold then warm compiles of four larger programs (json, mcp and two import roots). Every attempt that a
   cold compile stored was a hit in the warm compile, on both compilers, and the warm compile stored nothing.
8. Building the key costs time on every attempt. If G4b-3 measures that the cache-on cold compile is slower than
   cache-off by more than 10 percent on a larger program, that is recorded and the decision on option 7 is
   revisited before G4b-Q.

   Revisited in G4b-Q: option 7 and the per-assertion key stay as they are. Over two
   measurement runs the cold compile is 13 to 33 percent slower than cache off (rs) and 10 to 34 percent (py); the warm
   compile is 29 to 56 percent faster (rs) and 2 to 23 percent (py). The cold cost is paid only by compiles that turn
   the cache on, which is off by default, and it is repaid by the first warm compile of every program with the Rust compiler and by the
   first to eighth warm compile with the Python compiler. A cheaper key (for example reusing assertion digests between attempts of one obligation) is deferred
   (section 9); it would change only the cost, not the key's meaning.

Implementation decisions fixed in G4b-3:

9. Compiler id: `py <version>` or `rs <version>\0<code identity>`. Rust uses the module cache identity
   and disables lookup and storage when it is unavailable. The initial query options identify the complete
   fixed retry policy for that compiler. Keys eligible for the portfolio append `; retries 1 2\n` after the assertion digests. A trace may report a later seed when a retry decides the query.
   The key is the lowercase hex SHA-256 of `<compiler id>\0<solver>\0<key text>` (UTF-8). The key text is the
   `set-option` head of the trace text, with one line each for timeout, then rlimit and random_seed when set.

   After the head comes one line per solver assertion, in order. Python uses the objects passed to `Solver.add`, as
   Bool; Rust uses `Z3_solver_get_assertions`. Each line is built like this:
   - Start with the lowercase hex SHA-256 of the assertion's canonical text.
   - For each fresh name of the assertion, in local order, add a space and the name's query number. The query
     number counts first appearance over the whole query, in assertion order, starting at 1.
   - End with a newline.

   The assertion's text is `Z3_benchmark_to_smtlib_string(ctx, "benchmark generated from python API", "",
   "unknown", "", 0, [], a)` printed in a scratch context: both compilers first copy the assertion with `translate`
   (`Z3_translate`) into a reference-counted context that holds nothing else and print the copy, so `let` sharing
   reflects only the formula (rule 7). The copy is released right after printing; the scratch context lives for the
   compile.

   To make the text canonical, first split it into SMT-LIB lexemes:
   - a quoted symbol `|...|`;
   - a string literal `"..."` (`""` reads as two adjacent literals);
   - a `;` comment up to the newline;
   - an atom: a run of bytes other than whitespace, `(`, `)`, `|`, `"` and `;`.

   An unclosed quote or literal runs to the end of the text. Then renumber by first appearance, with one counter
   each:
   - Let names are the atoms `?x<digits>` and `$x<digits>`. They become `?x1`, `$x2`, and so on; the sigil is kept.
   - Fresh names are atoms or quoted symbols whose symbol is `<prefix>!<lowercase letters><digits>` with a nonempty
     prefix, split at the last `!`. They become `<prefix>!<letters>1`, `<prefix>!<letters>2`, and so on; the
     prefix, the letters and the quoting are kept.

   The query numbers on the line are those of the fresh names and let-form names that first appear before the
   `assert` command (the atom `assert` right after a `(` that starts a line; the printer starts every command on a
   line, and a declared symbol `assert` is never there), that is in the declarations (free constants, functions,
   sorts), in local first-appearance order. A fresh name first seen after it is a bound variable, and a let-form name
   first seen after it is a let name; neither gets a query number. So two assertions share a declared symbol in the
   key exactly when they share it in the query, whatever the symbol's name (a Pruv-generated name never has the let
   form, but a declared `?x7` would still be numbered across the query).
   Each distinct assertion is rendered once per function verifier: Python remembers it by object, Rust by AST id.
   The trace text is unchanged and is rendered only when tracing.
10. A Rust query hit requires a matching checksummed key or a pending live proof from this run.
    Query logs load on demand. I/O or lock errors silently drop writes. Readers need no lock.
    Treat the directory as trusted. Anyone with write access can forge proof records.
11. Counts, program-wide, in the trust report `proof_cache` object: `hits` (attempts answered from an entry),
    `misses` (attempts with the cache on that called the solver, including errors) and `stores` (entries written).
    All three are 0 when the cache is off; `flags.proof_cache` is true when `--proof-cache` is given (the path is not
    in the report). `misses` is what shows "no solver call" for a warm compile of a manifest program.
12. Trace: a hit attempt has its usual fields (`result` `unsat`, `status` `proved`, `reason_unknown` null, the query
    text) plus `"cached": true`; the key is absent on every other attempt, so traces without the cache are unchanged.
    The trace tools (`tests/diff_py_adapter.py`, `pruv-trace-dump`) take `--proof-cache DIR`. Cold/warm trace identity
    compares traces with `cached` removed.
13. `--no-verify` makes no solver calls, so the cache is not touched. The cache never changes diagnostics, inference
    results or generated code; it only replaces calls whose answer would be `unsat` again.

### 7.8 Module proof records (`--module-cache DIR`)

`--module-cache DIR` (off by default, independent of `--proof-cache`) lets a module proved once be skipped by any
later compile, of any root, that loads it with the same inputs.

1. Unit: one module (a `.pruv` file of the program, std included). A record says "every function of this module
   verified with no error under exactly the inputs in the key". Used only in explicit-module mode, with verification
   on, and when neither a proof trace nor an inferred-facts report is requested (those need every attempt).
2. Key: SHA-256 over `<prefix><key text>`. Prefix: Python `py <version>\0<code id>\0<full z3 version>\0`, code id =
   SHA-256 over the names and bytes of `pruvc/*.py`, `pruvc/data/*` and `stdlib/*` (hashed at the start of `main`; if
   any of them cannot be listed or read there is no code id); Rust `rs <crate version>\0<code id>\0<full z3 version>\0`.
   On Linux the code id is the SHA-256 of the running executable read through `/proc/self/exe` at the start of
   `main`, with no code id when it cannot be read, was modified after the process started, or changed (mtime, length,
   inode) while being hashed. On other targets the path of the executable can be replaced before it is re-opened, so
   the code id is `build:` plus a build-time SHA-256 (`crates/pruv-proof/build.rs`) of every file under
   `pruvc-rs/crates`, `pruvc-rs/{Cargo.toml,Cargo.lock,rust-toolchain.toml}`, `stdlib/`, `pruvc/runtime.c`, the
   `rustc -vV` output and the target, profile and rustflags variables; cargo reruns the script when any of them
   changes. Without a code id the cache is not used: every module is a miss and nothing is stored. The two
   compilers never share records.
3. Key text, one line each: `pruv-module-proof 2` in Rust (1 in Python), `explicit <0|1>`, Rust `g9model <0|1>`, `infer <0|1>`, `g9 <off | canonical JSON of the
   G9 metadata entries that mention an item of the closure>`, `module <pkg>\0<path>`, then for every module of the
   closure, in index order, `dep <pkg>\0<path>\0<sha256 of the file bytes>\0<rdigest>`. rdigest is the SHA-256 of what
   every name in that module resolved to, so the same files under swapped package aliases give another key.
4. Closure: the module plus every module reachable through reference edges. Edges are collected after name
   resolution and before contract/template expansion: any resolved identity (call, type, constructor, variant, struct
   literal, type argument, quantifier sort) of an item of module A that belongs to module B adds A -> B, including an
   identity nested inside a type (`Option<crate::types::Flag>`, tuple and function types). Extra edges are allowed.
5. Record: file `DIR/<first 2 hex>/<key hex>` with exactly the bytes `pruv-module-proof 1\nproved\n`, written to
   `DIR/<xx>/.tmp.<pid>.<n>` (created exclusively; an existing file of that name drops the store) and renamed. A record is written only when the module's functions added no error
   (unknown and timeout are errors). A lookup reads at most the record length plus one byte and hits only on those
   exact bytes; anything else (missing, short, other
   content, unreadable) is a miss and the module is proved again. OS errors on store drop the store silently.
6. A hit skips only that module's function verifiers. Loading, resolution, checks, G2, global model generation and code
   generation run as without the flag; generated code is byte-identical. Errors in any other module still reject.
   The guarantee is logical: the module's obligations were proved under these inputs. Under `--infer` a hit also skips
   the inference attempts, so an inference timeout that a fresh run could report is not reported. In the Rust library
   API a module plan built for one program is consumed by the first verification that receives it (also when a trace
   or report turns records off for that call); a second use verifies everything.
7. Trust report: with the flag, `flags.module_cache` is `true` and a top-level `"module_cache": {"hits", "misses",
   "stores"}` counts modules. Without the flag neither key is present, so reports stay byte-identical.
8. Test: `tests/g4b/check_module_cache.py` (row `g4b_proof/module_cache`, both compilers): cold/warm reuse with
   identical output, changed callee `ensures`, changed imported body, swapped aliases, a module named only inside a
   generic type argument, corrupt records, a failing single file never recorded, report shape.

### 7.9 Rust function proof records

With `--proof-cache DIR`, a module hit takes precedence, then a function hit, then query reuse.
A function record holds its UTF-8 name for inspection and certifies successful verification with zero
errors. The SHA-256 key covers the compiler and solver identity, inference and explicit mode, G9 metadata
and model activation, and the full post-check function. It follows references through type declarations
and function interfaces, including single-return callback bodies, resizing and field length facts,
sort-key use and recursive groups. Source lines in the same file are relative to the declaring item.
Changing a hidden body alone can reuse callers. A prior success may hide a fresh timeout.

Tracing and `--show-inferred` disable function and module records. Query counters cover only attempts
actually made. With the proof cache flag the Rust trust report adds `function_cache` with `hits`,
`misses` and `stores` (successful writes excluding promotions). Python retains its previous report.

## 8. Batches

Each stage ships in both compilers.

### G4b-1: manifests, package namespaces, identity, version check

Scope: sections 3, 4, 5 in both compilers; `--manifest`; the new `pkg/*` diagnostics; symbol kinds `pruv_p_*`.

Migration: `bench/l3/lib/NAME.pruv` become seven packages `bench/l3/pkgs/NAME/{pruv.json,NAME.pruv}` whose roots add
`mod` lines for their dependencies (graph in section 1.1). Item bodies are unchanged. The program roots under `bench/l3/`
get a `pruv.json` and drop the `mod` lines for modules they only needed
transitively. `bench/l3/lib/` and `--lib` stay (the `g4_frontend/lib` row keeps covering `--lib`) until
they are retired; the programs stop using it.

Done when:
- `tests/g4b/check_pkg.py` passes on both compilers (`--rs PATH` as in `tests/g4/check_lib.py`).
- Generated Rust for every existing test row is byte-identical (no manifest in any existing row).
- A program with a manifest and no dependencies produces the same Rust as without the manifest.
- All `bench/l3` tests pass on the package layout with unchanged runtime results.
- `diff_compilers.py` / `diff_rust.py` compare manifest programs (saved cases copy the package directories).

Tests (`tests/g4b/check_pkg.py`, run_all row `g4b_frontend/pkg`, plus proof rows where a case needs the solver):
manifest key/type errors; bad name, version, root, path; `--manifest` with `--lib`; root mismatch; dependency mount;
mount alias (key differs from name); unused dependency; mount conflict with a local file; missing module hint;
dependency cycle of two and three packages; identity conflict (same name, two directories; same name, two versions);
version unsatisfied, including `0.1` vs `0.2.0`; diamond (program and `lines` both mount `json`) loaded once with one
`Value` type proved to flow between them; a dependency's private item not reachable; a dependency not reachable from a
package that did not mount it; failing proof in a dependency reports `@pkg/NAME/...`; `mod std;` in a dependency root;
`pruv_p_*` names stable under renaming the mount key.

### G4b-2: trust report

Scope: section 6. First step fixes the closed list of trust kinds from the survey in section 1.1.

Done when:
- `--trust-report` output, without the `compiler` object, is byte-identical between the compilers on every case of the
  test file.
- Every trust construct in section 6 rule 3 has at least one case; the completeness fixture fails if a construct is
  removed from the report code.
- The `bench/l3/mcp` report has `@jstr::utf8_to_string` as the only `trusted` entry of its dependencies (the
  program package has its own `crate::command_missing`), and the union of its packages' `catalog` entries equals the
  `Process`, `Loop` and collection operations of its foreign manifest.

Tests (`tests/g4b/check_trust.py`, row `g4b_frontend/trust`): one case per trust kind; each flag in `flags`; report
written for a failing proof; no-manifest program; package sorting and `sha256` (changing one byte of one dependency
changes only that package's hash); determinism across two runs and across the compilers.

### G4b-3: proof cache

Scope: section 7.

Done when:
- A second compile of each larger program with a warm cache makes no solver call for obligations proved in the first, and the
  generated Rust, diagnostics and trace are byte-identical to a cold compile.
- Changing one callee `ensures` in a dependency causes a live solver call for exactly the queries that mention it, and
  a now-false obligation fails as before.
- A corrupted, truncated or unreadable entry is a miss.
- The trust report counts hits and stores.

Tests (`tests/g4b/check_cache.py`, row `g4b_proof/cache`): cold/warm identity; contract change invalidation; failing
and unknown obligations never stored; corrupt entry; read-only `DIR` (compile succeeds, no stores); two concurrent
compiles into one `DIR`; keys differ between the two compilers and between solver option changes.

### G4b-Q: stress, mutants, measurement

Q-only work: fuzz manifests and package graphs (random DAGs, diamonds, aliases, cycles) against both
compilers; mutants of the resolver (drop the cycle check, the identity check, the version-line check, the unused check)
must each be caught by a test; mutants of the cache (store `sat`, drop the solver options from the key) must be caught;
measure cold vs warm compile time and hit rate for every larger program.

Done in G4b-Q: `bench/g4b/fuzz_pkg.py` (random package graphs, py/rs agreement plus an
expected-diagnostic oracle), `bench/g4b/faults/check.py` (seven faults per compiler, every one caught by
`tests/g4b/check_pkg.py` or `tests/g4b/check_cache.py`), and measurements of off, cold, warm and
second cold runs per program and compiler.

## 9. Deferred

- Git, archive and registry sources, the lock file that pins them (option 5), and MVS selection over several
  available versions (section 5 rule 3 fixes its semantics).
- `mod std;` in dependency roots: needs std to become a shared bundled package without changing the generated names of
  existing std programs.
- A contract-compatibility checker between two versions of a package.
- Proof hints (option 8), pre-verified bundles (option 6), curated library sets (option 10).
- Re-exports, `use`, opaque types (unchanged from G4 section 15).
- Retiring `--lib`.
- A cheaper proof-cache key (section 7 rule 8).

Raw query bytes are not deterministic (section 7 rule 7 lists why), but
the canonical key text is: two cold compiles into two fresh directories wrote the same key set on all four programs
and both compilers, and the warm compile hit every stored answer (hit rate above 99.9 percent; the remaining misses
are the `sat` and unknown attempts, which are never stored). The real saving is in rule 8 above.
