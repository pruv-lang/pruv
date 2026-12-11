# LMAP-AEQ · Attachment selection and lookup

This standalone benchmark covers the send path's attachment selection and the remote upload lookup from Lair `fc7754176`. The judge hashes whole blobs and evaluates `src/backend/attachment-pick.ts:11–19,22–25,28,31–38`, `src/backend/requests/common.ts:71`, and `src/shared/i18n/wire.ts:31–34,187–195`.

```bash
python3 bench/l3/attachpick/run.py --lair-copy /path/to/lair-copy
```

The copy contains the files under their original `src/` paths. Without it, the judge reads the pinned Git blobs from `LAIR_REPO` or `~/Projects/lair`. The default suite includes fixed controls, 20,000 seeded cases, and nine mutations of the executed TypeScript cuts. The driver uses the release Rust compiler with proofs enabled and links each backend against the same Rust harness.

Each attachment retains `id`, optional `uploadId`, and a nested `scene.ms` for observing copy independence. Other file and scene metadata and payloads are outside this projection. Repeated IDs can refer to distinct ordered records. Linked records model the staged map's independent attachment objects, as do persisted queue and turn rows. Empty arrays represent the absent pending, queue or attachment fields that the cut reads as empty; the judge still exercises the absent fields in TypeScript. A missing linked key remains distinguishable from a key mapped to an empty array. The fixture adapter preserves the raw string values and the distinction between strings and other input types.

The complete comparison checks selected records before and after mutating the first nested scene, error key and fallback, and the post-call projected input. For uploads it checks the full matched record. For remote lookup it checks invalid input, a missing session, and a present session with or without an attachment ID. The harness renders tagged Rust outcomes using the pinned wire strings.

## Borrowed lookup result

`uploaded_attachment` returns an optional reference into the session. Pruv's borrowed views and their entry ABI do not allow `Option<ref Attachment> from(session)` (SPEC R-6g-11 and R-6f-7). Compile `borrowed-result.pruv` on either backend to reproduce `type/borrow_signature`. The full functions `uploaded_attachment` and `find_upload` remain in hand Rust. Both Pruv lanes compare all selection cases and independently compare the in-list search, raw UUID gate and valid upload normalization on their relevant fixtures. The full lookup fixtures are counted as excluded on those lanes. Performance is gated on closing AEQ-G1.
