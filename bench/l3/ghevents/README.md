# GitHub event shadow

Source: src/backend/github-events.ts at ff223ee4f. This updates the existing
LMAP-QL port. Run `PRUVC_RS=/path/to/pruvc python3 bench/l3/ghevents/run.py`
with rustc and clang on PATH. Use LAIR_REPO or --lair-copy DIR to select the
archive source. --only cases skips timing. --only mutants is separate.

Expected with seed 1: **3199** TS = hand Rust = Pruv cases per backend.
The runner keeps per-case SHA-256 values in work/hashes-{rust,llvm}.json.
It runs unmodified TS ranges via Node. The generator supplies permission
answers and clock milliseconds, never credentials. Polling, caches and gh are
outside this pure module. Transport fixtures also contain date expectations
for Node assertions. Neither implementation receives parsed date fields or
formatted clock strings. The Pruv module uses ../lib/isotime.pruv via --lib,
and the hand uses ../isotime/hand/isotime.rs.

The cases cover every consumed poll, event, state and permission field,
missing optionals, empty and invalid dates, long Korean text, Unicode author
and label case, duplicates, drafts, seven- and ninety-day boundaries, window
limits, queue overflow and the 2000-key limit. Judge domain: GitHub ISO dates
(R-6k-1), current clock years 0000–9999, integer PR numbers, no ICU-sensitive
key ties. Byte comparison differs from localeCompare for some ties. No
substitute oracle is used.

| Function | Structure relative to hand Rust |
|---|---|
| needs_of, writes_allowed | 0, enum/boolean decisions, no allocation |
| merge_needs | One scan in Pruv versus three short-circuit scans over a slice |
| poll_query, pr_fields | One string builder versus formatted parts and join |
| repo_parts, part_ok | Indexed byte validation and tagged record versus split and Option |
| draft_key, key_of | Same owned text, push operations versus format |
| own, copy_event, copy_seen, pr_event, label_event | String and record copies, explicit in Pruv |
| lower_field, lowered_list, has_text, has_lower, known_has, verdict_of | Unicode lowercase, list and borrowed-set probes, indexed loops versus iterators |
| by_time, by_time_desc, sort_events, sort_events_desc, pr_number | Stable sort, parsed ISO time then number and binary key |
| on_pr, on_label, age_class, push_need, clamp_ms | Extracted match branches, accumulator and time guards |
| match_events, concat_events | Consumes State, copies aged candidates where hand moves them. Pending prefix drained in place. See gaps/consume.pruv and gaps/collate.pruv |
| merge_seen | Borrowed keys, cloned survivors and prefix drain, Vec read parameters versus slices, explicit loops |

Only writes_allowed is timed (nine alternating pairs). Match and merge
timings are withheld. No trusted product functions.
