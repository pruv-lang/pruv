# Board clip midpoint timestamps

LMAP-AIO covers the ordered integer timestamps passed to the desktop clip
frame exchange. The JS adapter checks and clips the interval to the video
duration and maps nonnumeric or nonfinite counts to `None`. The core retains
the count floor, default of four and clamp to one through eight. Cleanup,
directory creation, frame decoding and the exchange stay in the host.

The hand baseline and Pruv candidate use one binary64 division, one forward
loop and one reserved owned timestamp vector. With a fixed nonnegative step,
the rounded midpoint sequence is nondecreasing, so comparing with the previous
rounded timestamp is sufficient to preserve the first occurrence of each
timestamp. The output contains one through eight values: the first timestamp
always differs from the absent previous timestamp, and each iteration adds at
most one. The cost is O(frames) time and O(frames) output storage. The round
compares the fraction with 0.5 before adding one to the integer floor. This
preserves the representable value just below a half-integer.

From the Pruv root, using a release compiler built at the checkout:

```sh
python3 bench/l3/clipmidpoints/run.py --oracle-only
python3 bench/l3/clipmidpoints/run.py --lair-copy /path/to/pinned/lair
```

Git mode defaults to `~/Projects/lair` or `LAIR_REPO`. Copy mode needs the
two complete blob files named in `judge.mjs`; it checks their SHA-256 before
extracting the lines. The default corpus contains 19 fixed and 20,000 seeded
cases and judges every timestamp. The runner reports blocked verified lanes
with a nonzero status. The range assertions bound the step
by 2^53, the scaled step by 2^56 and the rounded timestamp by 2^58.
The final cast is inside the signed 64-bit range (SPEC R-6z1-4/9).
