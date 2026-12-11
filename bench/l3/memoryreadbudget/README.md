# Memory import read accounting (LMAP-ALB)

`projected_read` is one constant-time addition of unsigned word-size counts.
The host checks path, file kind, stat size, then the tool quota before asking
for the projection. It allows equality and records the stat charge before
reading. Read errors, growth and invalid UTF-8 leave the charge in place.
Only valid reads count toward the tool's file quota. Paths, trust decisions,
I/O, text decoding and import conversion stay in the host.

```sh
python3 bench/l3/memoryreadbudget/run.py --lair /path/to/lair
python3 bench/l3/memoryreadbudget/run.py --lair-copy /path/to/pinned/tree --bench 6
```

Both modes validate the complete memory and rules source blobs. The judge
runs the pinned `addFile` and `takeFile` against scripted file operations.
The optional smoke run measures prepared scalar pairs independently of I/O
and decoding, and observes each result.
