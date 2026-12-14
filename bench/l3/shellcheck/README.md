# Shell delegation shadow

Run `PRUVC_RS=/path/to/release/pruvc python3 bench/l3/shellcheck/run.py` (Node with native TS support,
Rust, LLVM 22, LAIR_REPO default ~/Projects/lair). The runner archives ff223ee4f, checks the
judged source hash and imports the untouched module. Use --lair-copy DIR for that archive
or --only cases to omit timing. No fixture is executed as a command.

The starting point is ../shelldeleg, including its test harness. This version handles JS whitespace
(including BOM, excluding NEL) and Unicode lowercasing in both implementations. The judge uses only
Lair output. The caller supplies the registered names, which configure_shell_scripts normalizes
into keys. shell_scripts keeps the first spelling. shell_delegation_target returns an optional
Hit, shell_delegation_mark an optional name after removing function definitions. Both take the
platform as a Windows flag. The input text bound is 2^30 UTF-8 bytes.

The default seed 1 gives 13,655 cases, including nested scripts, malformed commands, Linux and
Windows, blank names, Korean, case expansion and long text. Expect zero differences on Rust and
LLVM. work/hashes.json records each SHA-256 over the return tag and UTF-8 hex payload.
The runner checks 86 functions and 8 types in declaration order, field names, loop counts,
vector construction, preallocation and lowercasing per function. The hand reference uses
borrowed byte slices for byte scans and &str for text. Pruv str supports both. Empty String
initializers allocate nothing, including the resets expressed by mem::take in Rust.
