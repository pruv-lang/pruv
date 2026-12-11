# Pane split picker placement

`invalid_anchor` tests disabled and zero dimensions. `picker_left` right-aligns
the picker, limits it to the available viewport, and applies the minimum margin
last. `picker_top` offsets the anchor's bottom. Each scalar kernel has constant
cost, no allocation, and an exact contract over finite DOM inputs.

The host owns rectangle access, DOM and focus effects, the popover handle, and
resize/close ordering. It reads disabled, width and height in short-circuit
order. An invalid anchor reaches the host's close callback before the picker
width can be read. The initial placement can call an empty close handler,
so the post-open reposition is required.

Run `python3 -B run.py --lair /path/to/lair --show-entries` with a release
Pruv compiler. The runner pins the complete source, calls the exported picker
with synthetic DOM and popover objects, and compares the effects with and
without the native scalar results. `--lair-copy` checks the same pin in a staged
source tree. The fixtures use seed `0x51e17a1e`.

After generated functions pass the structure check, use
`--smoke-after-shape --rounds 6` on quiet Linux to measure prepared scalar
calls, allocations, peak heap growth and process RSS.
