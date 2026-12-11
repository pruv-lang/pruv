# Assignment token recognition (LMAP-AGL)

The host supplies one whole token. The checked behavior recognizes an ASCII letter or underscore, followed by zero or more ASCII letters, underscores or digits, followed by `=`. The value after the first equals can contain any UTF-16 units, or be empty. Tokenization and caller decisions stay on the host.

The independent Rust baseline borrows the complete token, locates its first equals with `position`, borrows the name prefix and splits off the first unit, then validates the tail with short-circuiting `all`. It returns a boolean without allocating or copying. Work is linear up to the delimiter, or up to the full token when it is absent.

```sh
python3 bench/l3/assignmentword/run.py --lair /path/to/lair
python3 bench/l3/assignmentword/run.py --lair-copy /path/to/pinned/source-tree --check-gaps
```

Supply Node.js with TypeScript stripping support and an optimized Rust compiler. The runner hashes the complete original file before feeding the verbatim declaration to Node's type stripper. It compares the boolean result on fixed witnesses and 20,000 seeded cases. `--check-gaps` also checks the release compiler's negative results with both backends.

Pruv's R-6q-4 iteration syntax is scoped to loop heads. The hand `position` and `all` expressions and the borrowed `split_first` shape are retained in the draft and probes. The draft's contract characterizes valid assignments. No generated executions or timing are counted while these shapes are blocked.
