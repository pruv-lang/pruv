# Google client JSON

The oracle runs the unchanged parser cut at Lair `fc7754176` against invented
raw JSON fixtures. It verifies the whole source file's SHA-256 before slicing.
Node 26 provides the type stripper and JSON decoder.

```sh
python3 bench/l3/googleclientjson/run.py --lair-repo /path/to/lair
python3 bench/l3/googleclientjson/run.py --lair-copy /path/to/pinned/source/tree
```

The test adapter decodes the same raw string once for the native harness and
sends a tagged tree. Failed JSON has its own tag. Successful values preserve
the JSON type, property presence, last duplicate key, array order, JavaScript
double values and UTF-16 code units, including escaped unpaired surrogates.
The complete hand decision receives that tree and returns the error or
all success fields. The compiled Rust and LLVM lanes check ID and secret
string rules on all string payloads independently of their path in the tree.
See `gaps/` for the precise limitations blocking the complete compiled decision.
Performance requires whole-function structural parity.
