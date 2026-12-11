# LMAP-AFI Scene byte-range response

The judge pins Lair `fc7754176:src/desktop/theme/scene-protocol.ts` and hashes the entire source before extracting `byteRange` (69–75) and `serveByteRange` (78–91). Line 108 calls the response helper for a non-entry scene asset. File lookup, entry HTML, scheme registration and stream I/O are host responsibilities.

Each case constructs a real `Request` and sends its normalized Range text, presence, HEAD flag and file size to the other lanes. JavaScript trims NBSP from a Request header, unlike the existing `mediarange` ASCII grammar. Both numeric walks cap decimal values at 2^53. Every supported file size is at most 2^53−1, so a cap hit has the same range outcome as any larger double, including infinity.

The hand response decision records status, header overlays, inclusive endpoints and handle action. The host formats headers and combines them with the base using the same case-sensitive property overwrite followed by case-insensitive header handling as the pinned response. A recording handle captures close, full stream or inclusive bounded stream. The judge compares body presence and headers including absence.

```sh
python3 bench/l3/sceneresponse/run.py
python3 bench/l3/sceneresponse/run.py --lair-copy /path/to/pinned/lair
```

The runner uses a release compiler with proofs enabled. Set `PRUVC_RS` or `LAIR_REPO` to override the default paths. The 32 fixed witnesses and 20,000 seeded cases compare the parser across JavaScript, hand Rust, Pruv Rust and Pruv LLVM, and the full response across JavaScript and hand Rust. Four response mutants are killed by fixed cases. The hand response returns early from an arm of a value match. R-6w-5 requires an expression there, so the response function remains in hand Rust and the two generated response lanes have no cases. The runner has no timing mode while that gap remains.
