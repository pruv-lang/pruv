#include "../../../pruvc/pruv_owned.h"
#include <assert.h>
#include <string.h>

int64_t pruv_abi_length(const pruv_owned_v1 *);
int64_t pruv_abi_matches_text(const pruv_owned_v1 *);
int64_t pruv_abi_checked(pruv_owned_v1 *, const pruv_owned_v1 *);
void pruv_abi_keep(pruv_owned_v1 *, pruv_owned_v1 *);
void pruv_abi_made(pruv_owned_v1 *);

int main(int argc, char **argv) {
    static const unsigned char text[] = "h\xc3\xa9llo\xe2\x86\x92";
    pruv_owned_v1 empty = {0}, out;
    pruv_owned_v1 input = {pruv_owned_alloc_v1(sizeof text, 1, 1), sizeof text - 1, sizeof text};
    memcpy(input.data, text, input.len);
    if (argc > 1) {
        const unsigned char invalid[][2] = {{0xc3, 0x28}, {0x80, 0}, {0xe2, 0x82}};
        static const unsigned char overlong[] = "ab\xc0\xaf", surrogate[] = "ab\xed\xa0\x80";
        if (!strcmp(argv[1], "second")) empty.len = 1;
        if (!strcmp(argv[1], "overlong") || !strcmp(argv[1], "surrogate")) {
            const unsigned char *bad = argv[1][0] == 'o' ? overlong : surrogate;
            pruv_owned_v1 other = {(void *)bad, strlen((const char *)bad), strlen((const char *)bad)};
            input.len = 0;
            pruv_abi_checked(&input, &other);
            return 1;
        }
        if (strcmp(argv[1], "requires")) {
            int index = !strcmp(argv[1], "lone") ? 1 : !strcmp(argv[1], "truncated") ? 2 : 0;
            memcpy(input.data, invalid[index], 2);
            input.len = index == 1 ? 1 : 2;
        }
        pruv_abi_checked(&input, &empty);
        return 1;
    }
    assert(pruv_abi_length(&empty) == 0);
    pruv_abi_keep(&empty, &out);
    assert(!out.data && !out.len && !out.cap);
    assert(pruv_abi_length(&input) == sizeof text - 1);
    assert(pruv_abi_matches_text(&input) && !pruv_abi_matches_text(&empty));
    void *original = input.data;
    pruv_abi_keep(&input, &out);
    assert(out.data == original && out.cap == sizeof text && out.len == sizeof text - 1);
    assert(!memcmp(out.data, text, out.len));
    pruv_owned_free_v1(out.data, out.cap, 1, 1);
    pruv_abi_made(&out);
    assert(out.len == sizeof text - 1 && !memcmp(out.data, text, out.len));
    pruv_owned_free_v1(out.data, out.cap, 1, 1);
    return 0;
}
