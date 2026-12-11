# Approval card parity

The cores normalize binary64 coordinates with a finite/non-positive check and a minimum (SPEC R-6z1-2). Normalization produces positive zero for either sign of zero and for non-finite inputs. The by-value Rect covers all four coordinates. The harness keeps the CSS and translation boundary.

For bytes below 2^53, the binary64 input and division by the unit's power of two are exact. The integer calculation applies the same rounding as TypeScript's `toFixed`: `(bytes * scale + divisor / 2) / divisor` for scale one (KB) or ten (MB and GB). The hand range assertion is represented by a Pruv precondition.

## Structure gap

LMAPPLAN218-G1 (SPEC R-6u-1). The hand `fill_summary` matches three booleans in six literal/wildcard tuple arms. Its Pruv body retains the existing decision tree. The following minimal source fails parsing at the first literal pattern with `expected identifier, found 'true'` on both backends.

```pruv
pub fn branch(a: bool, b: bool, c: bool) -> bool {
  match (a, b, c) {
    (true, true, _) => { return true; }
    (_, _, _) => { return false; }
  }
}
```

Result cases and mutants still exercise `fill_summary` on both the hand reference and the executable port (mutants use the Rust backend). This structure difference holds performance for the entire item.
