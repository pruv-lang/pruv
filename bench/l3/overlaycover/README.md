# Browser overlay coverage (LMAP-AGW)

The fixture host owns the DOM query and its ordered snapshot, bounding-rectangle
reads, style resolution through the owning document with a window fallback,
and CSS opacity conversion to a number. The decision selects the pinned overlay
query, scans the snapshot in order, checks dimensions before requesting style,
and stops at the first visible rectangle whose overlap exceeds one CSS pixel
on both axes. No secondary geometry collection is required. The scan is
O(n) time and O(1) extra space after the shared query snapshot.

| Function | Independent hand Rust shape | Pruv boundary |
|---|---|---|
| `visible_rect` | Input is a borrowed native fixture element; geometry is returned by value in an `Option`. Read the bounding rectangle first and style only if both dimensions qualify. Style reads short-circuit in source order. | The element and style view would need opaque borrowed host bindings. |
| `covered` | The read-only document returns one ordered opaque snapshot traversal. Test the horizontal overlap before the vertical overlap and return on the first hit. | The borrowed native query result has no binding under SPEC R-6p-19. |

`opaque_probe.pruv` isolates the attempted borrowed query result. R-6p-19
admits a trusted host view of `ref str`. R-6d-4 host records require exposed fields
and are Rust-backend-only. The hand functions retain their native borrowed shape.
The fixture provides already-matched query rows and valid computed CSS decimal
opacity strings. Unrelated DOM selection machinery and full-view visibility are
outside the comparison.

Run `python3 bench/l3/overlaycover/run.py` on PC Linux, with `LAIR_REPO` for Git mode
or `--lair-copy PATH` for the pinned file copy. The judge hashes the complete source
before extracting `OVERLAYS`, `visibleRect` and `covered`. It compares the return
and each ordered observation, including short-circuit style property reads.
