# LMAP-LZ · Issue source text

The reference is Lair `8bd72631:src/backend/issue-sources.ts`. The Pruv base is
`49c2c2b2c14a71d6e273a986131ab80a0a5ed670`. Both ports take valid UTF-8 and walk bytes with
`u8` values and `usize` offsets. The Node judge checks the pinned source lines before extracting
and running them with small stand-ins for HTTP replies and wire errors.

| Entries | Pinned Lair lines |
| --- | --- |
| `clean_str` | 25 |
| `cut_text`, `cut_truncated` | 10–11, 27–30 |
| `linear_key_ok`, `jira_key_ok` | 16–17 |
| `slice_units`, `token_stamp_ok`, `api_base_ok` | 35–57 |
| `email_ok` | 71 |
| `status_code`, `linear_error_code` | 120–126, 134–139 |
| `search_query`, `jql` | 13, 174, 261–263 |
| `jira_quote` | 257 |
| `cloud_id_ok`, `tenant_ok` | 238–239 |

The host checks value types, supplies field caps and defaults, applies Unicode lowercasing to the
cleaned Linear error type, and retains a stored email only when it is non-empty. HTTP and response
limits, JSON traversal, SHA-256, WHATWG URL validation (LMAPBE-G1), auth headers, summaries,
WireText and URI encoding also stay on the host. `status_code` returns 1/2/3/4 for
401/403/404/429 and 5 otherwise. Within the nonempty Linear errors branch,
`linear_error_code` uses 1/2/4 for authentication/forbidden/rate limit, 6 for shape, and
10 plus the status code for remaining status errors.

The split-pair walk follows `browserrun`. The lowercase hex test uses the same ASCII
predicate as `viewinput` with a `u8` argument. The `viewinput` UTF-16 fit test walks
individual bytes and provides a boolean. The text builders here also need the scalar endpoint
and a remaining unit budget, so they use a shared scalar walk.

## Run

Use a compiler built from the Pruv base and Clang compatible with its emitted IR. When the Lair
checkout is available, the runner can extract the pinned source into its own temporary directory.
Supply an explicit copy when the runner cannot access that checkout.

```sh
mkdir -p bench/l3/issuetext/lair-copy/src/backend
git -C /path/to/lair show 8bd72631:src/backend/issue-sources.ts \
  > bench/l3/issuetext/lair-copy/src/backend/issue-sources.ts
python3 bench/l3/issuetext/run.py --lair-copy bench/l3/issuetext/lair-copy
python3 bench/l3/issuetext/run.py --lair-copy bench/l3/issuetext/lair-copy --only perf --rounds 3
```

The default run compares hand Rust and generated Pruv to Node on rs/rust and rs/llvm,
then builds each mutant independently. `--only cases` skips mutants. `--only mutants`
checks the baseline before testing mutants. The smoke runner reports median ns/call and
allocation/reallocation events per call, alternating lane order across rounds. Each smoke output
is compared across lanes.

## Known differences

| Row | Boundary | Portable result |
| --- | --- | --- |
| KD-1 (LMAPKJ-C1) | A UTF-16 slice in `slice_units`, `clean_str` or `cut_text` stops after a high surrogate. | Drop the whole scalar. `cut_truncated` still reflects the full normalized UTF-16 length. |
| KD-2 (LMAPKJ-C1) | Shared search trimming slices after a high surrogate at unit 200. | Drop the scalar before the final trim and JQL classification. If the retained prefix is a Jira key, Lair emits the text form and the port emits the key form. |

The judge explicitly checks these `first-surrogate` rows. Email and trim use the complete
ECMAScript whitespace set, including FEFF and excluding U+0085. The Jira quote judge covers
each transformation class and all adjacent pairs. Control replacement, backslash doubling
and quote escaping act on distinct input classes, and the backslash introduced by quote escaping
is added after the original backslashes are doubled.

## Contracts

Contracts pin zero cuts, nonempty cuts with room for a scalar, the zero-limit truncation flag,
key acceptance for `A-1` and rejection for inputs shorter than three bytes, the token stamp
length and an all-digit stamp, both cloud ID length boundaries, status dispatch, selected Linear
error priorities, quote expansion length, and the full tenant gate. The builders enforce byte
length bounds below the compiler's string limit. All judged inputs are far below those bounds.

| Gap (LMAPKF-C1) | Covered by Node cases |
| --- | --- |
| `clean_str` | Exact identity for fitting control-free input and the full run-collapse rule. |
| `cut_text`, `cut_truncated`, `slice_units` | Full CRLF and UTF-16 unit semantics. |
| `email_ok`, `api_base_ok`, `search_query` | Positive and negative semantic cases. These entries have no postcondition. |
| `jql` | Exact text of all three forms. The contract checks a minimum length. |

## Results

These results are from the PC (Linux) using the compiler built from the recorded base. Each hand
and generated lane matched all 6,350 rows on both back ends (3,308 boundary, 2,992 random and
50 split-pair rows).

Each back end killed 13/13 mutants. Output checks caught clean after collapse, per-character
cleaning, missing NEL, retained CRLF, inclusive truncation, trailing newline in a key, Jira
underscore rejection, email limit 321 and uppercased JQL text. Proof caught status 428, the
Linear status-400 branch, re-escaping the inserted backslash and cloud-ID minimum 7.

| Back end | Smoke cell (smoke, PC Linux) | Hand ns | Pruv ns | Allocations hand/Pruv | Pruv/hand |
| --- | --- | ---: | ---: | ---: | ---: |
| rs/rust | clean_str L | 30,357.19 | 24,368.47 | 12/12 | 0.80× |
| rs/rust | cut_text L | 30,936.17 | 21,773.75 | 12/12 | 0.70× |
| rs/rust | jira_quote L | 24,394.32 | 20,347.07 | 12/12 | 0.83× |
| rs/rust | status_code tiny | 0.34 | 0.40 | 0/0 | 1.15× |
| rs/llvm | clean_str L | 30,388.19 | 31,626.26 | 12/12 | 1.04× |
| rs/llvm | cut_text L | 30,664.97 | 26,082.45 | 12/12 | 0.85× |
| rs/llvm | jira_quote L | 25,210.27 | 22,187.13 | 12/12 | 0.88× |
| rs/llvm | status_code tiny | 0.39 | 1.37 | 0/0 | 3.53× |

Cells above 1.0× are smoke only, owed to REMEAS-n: rs/rust status_code tiny 1.15×, rs/llvm
clean_str L 1.04× and rs/llvm status_code tiny 3.53×. The tiny cells are sub-nanosecond and
sensitive to call overhead (LMAPJE-P1, LMAPHB-P1 / LMAPHC-P1). Allocation counts match hand.
