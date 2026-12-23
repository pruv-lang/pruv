#include <stdint.h>
#include <string.h>

extern void pruv_abi_pack(int8_t x, uint8_t y, int64_t b, int64_t *out);
extern int64_t pruv_abi_direct(const int64_t *words);
extern int64_t pruv_abi_nested(const int64_t *words);
extern void pruv_abi_widen(const int64_t *words, int64_t *out);
extern int64_t pruv_abi_opt(const int64_t *words);

int main(int argc, char **argv) {
    if (argc == 2) {
        const int64_t bad[] = {-1, 2};
        if (strcmp(argv[1], "direct") == 0) pruv_abi_direct(bad);
        else if (strcmp(argv[1], "nested") == 0) pruv_abi_nested(bad);
        else if (strcmp(argv[1], "opt") == 0) {
            const int64_t some_bad[] = {1, 5, 2};
            pruv_abi_opt(some_bad);
        }
        return 1;
    }
    int64_t out[3];
    pruv_abi_pack(-128, 255, 1, out);
    if (out[0] != -128 || out[1] != 255 || out[2] != 1) return 1;
    /* Words with bits above the declared width: read truncated, written extended, order kept. */
    const int64_t wide[] = {0x1ff, 0x10002, 0x180000000LL};
    int64_t wout[3];
    pruv_abi_widen(wide, wout);
    if (wout[0] != -1 || wout[1] != 2 || wout[2] != INT32_MIN) return 1;
    /* Option<(i64, bool)> is {tag, n, b}: the bool word is checked only when the payload is active. */
    const int64_t some_ok[] = {1, 9, 1}, none_dirty[] = {0, 5, 7};
    if (pruv_abi_opt(some_ok) != 9 || pruv_abi_opt(none_dirty) != -1) return 1;
    const int64_t valid[] = {42, 1};
    return pruv_abi_direct(valid) == 42 && pruv_abi_nested(valid) == 42 ? 0 : 1;
}
