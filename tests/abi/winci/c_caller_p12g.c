#include "../../../pruvc/pruv_owned.h"
#include <assert.h>
#include <string.h>

int64_t pruv_abi_sum(const pruv_owned_v1 *);
int64_t pruv_abi_fold(const pruv_owned_v1 *);
int64_t pruv_abi_bits(const pruv_owned_v1 *);
int64_t pruv_abi_checked_bits(const pruv_owned_v1 *);
int64_t pruv_abi_checked(pruv_owned_v1 *, pruv_owned_v1 *);
void pruv_abi_keep(pruv_owned_v1 *, pruv_owned_v1 *);
void pruv_abi_made(pruv_owned_v1 *);

int main(int argc, char **argv) {
    pruv_owned_v1 empty = {0};
    if (argc > 1 && !strcmp(argv[1], "bool")) {
        unsigned char bytes[] = {0, 2};
        pruv_owned_v1 bad = {bytes, 2, 2};
        pruv_abi_checked_bits(&bad);
        return 1;
    }
#ifdef TEST_NESTED
    if (argc > 1 && !strcmp(argv[1], "nested")) {
        extern int64_t pruv_abi_nested(pruv_owned_v1 *, int64_t);
        pruv_owned_v1 a = {pruv_owned_alloc_v1(1, 8, 8), 1, 1};
        *(int64_t *)a.data = 5;
        pruv_abi_nested(&a, 0);
        return 1;
    }
#endif
#ifdef TEST_ORDER
    if (argc > 1 && !strcmp(argv[1], "order")) {
        /* R-6p-12: the second descriptor is checked before the bool bytes of the first */
        extern int64_t pruv_abi_order(pruv_owned_v1 *, pruv_owned_v1 *);
        pruv_owned_v1 b = {pruv_owned_alloc_v1(2, 1, 1), 2, 2};
        ((unsigned char *)b.data)[1] = 2;
        pruv_owned_v1 a = {pruv_owned_alloc_v1(1, 8, 8), 2, 1};
        pruv_abi_order(&b, &a);
        return 1;
    }
#endif
    if (argc > 1) {
        pruv_owned_v1 a = {pruv_owned_alloc_v1(1, 8, 8), 0, 1};
        pruv_owned_v1 b = {pruv_owned_alloc_v1(1, 1, 1), 0, 1};
        if (!strcmp(argv[1], "second")) b.len = 2;
        if (!strcmp(argv[1], "takebool")) { b.len = 1; ((unsigned char *)b.data)[0] = 2; }
        pruv_abi_checked(&a, &b);
        return 1;
    }
    assert(pruv_abi_fold(&empty) == 0);
    assert(pruv_abi_bits(&empty) == 0);
    pruv_owned_v1 out;
    pruv_abi_keep(&empty, &out);
    assert(!out.data && !out.len && !out.cap);
    unsigned char flags[] = {1, 0, 1, 1};
    pruv_owned_v1 bits = {flags, 4, 4};
    assert(pruv_abi_bits(&bits) == 11);
    int64_t *values = pruv_owned_alloc_v1(5, 8, 8);
    values[0] = 2; values[1] = 1; values[2] = 4;
    pruv_owned_v1 v = {values, 3, 5};
    assert(pruv_abi_fold(&v) == 14);
    assert(pruv_abi_sum(&v) == 7);
    pruv_abi_keep(&v, &out);
    assert(out.data == values && out.len == 3 && out.cap == 5);
    pruv_owned_free_v1(out.data, out.cap, 8, 8);
    pruv_abi_made(&out);
    assert(out.len == 1 && ((int64_t *)out.data)[0] == 73);
    pruv_owned_free_v1(out.data, out.cap, 8, 8);
    return 0;
}
