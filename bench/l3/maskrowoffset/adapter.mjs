// R-6p-5 models usize on 64-bit targets.
const usizeMax = (1n << 64n) - 1n;

export function maskByteOffset(core, y, width, edge) {
  const offset = (y * width + edge) * 4;
  if (!Number.isSafeInteger(y) || y < 0 ||
      !Number.isSafeInteger(width) || width < 0 ||
      !Number.isSafeInteger(edge) || edge < 0 ||
      Object.is(offset, -0)) return offset;

  // All intermediate results are nonnegative, so a safe result implies
  // the multiplication and addition were also exact.
  if (!Number.isSafeInteger(offset)) {
    const exact = (BigInt(y) * BigInt(width) + BigInt(edge)) * 4n;
    if (exact > usizeMax || BigInt(offset) !== exact) return offset;
  }
  return Number(core(y, width, edge));
}
