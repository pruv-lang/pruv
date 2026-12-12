#include "wide.h"
#include <assert.h>
#include <string.h>

uint64_t pruv_abi_total(const pruv_element_Entry *);
int32_t pruv_abi_choice(const Choice *);
void pruv_abi_next(const pruv_option_usize *, pruv_option_usize *);
void pruv_abi_keys(pruv_owned_v1 *);
void pruv_abi_keep(pruv_owned_v1 *, pruv_owned_v1 *);
uint32_t pruv_abi_second(const pruv_owned_v1 *);

void pruv_abi_echo_counts(const int64_t *, int64_t *);
void pruv_abi_checked_counts(int64_t, int64_t *);

static void check_sum_words(void) {
    // Noncanonical high input bits are truncated. Check all output bits before any Rust cast.
    int64_t input[] = {1, INT64_C(2147483648), -1};
    int64_t option[] = {-1, -1, -1};
    pruv_abi_echo_counts(input, option);
    assert(option[0] == 1 && option[1] == INT32_MIN && option[2] == UINT32_MAX);
    input[0] = 0;
    pruv_abi_echo_counts(input, option);
    assert(option[0] == 0 && option[1] == 0 && option[2] == 0);

    int64_t result[] = {-1, -1, -1, -1};
    pruv_abi_checked_counts(1, result);
    assert(result[0] == 1 && result[1] == INT32_MIN && result[2] == UINT32_MAX && result[3] == 0);
    pruv_abi_checked_counts(0, result);
    assert(result[0] == 0 && result[1] == 0 && result[2] == 0 && result[3] == -7);
}

int main(int argc, char **argv) {
    check_sum_words();
    pruv_element_Entry row = {{1, UINT64_MAX}};
    pruv_option_usize input = {1, UINT64_MAX}, out = {0};
    Choice choice = {.tag = Choice_Count, .payload.Count.f_n = {1, INT32_MIN}};
    if (argc > 1) {
        if (!strcmp(argv[1], "field")) row.f_total.tag = 2;
        if (!strcmp(argv[1], "param")) input.tag = 2;
        if (!strcmp(argv[1], "enum")) choice.payload.Count.f_n.tag = 2;
    }
    assert(pruv_abi_total(&row) == UINT64_MAX);
    assert(pruv_abi_choice(&choice) == INT32_MIN);
    pruv_abi_next(&input, &out);
    assert(out.tag == 1 && out.value == UINT64_MAX);
    input.tag = 0;
    pruv_abi_next(&input, &out);
    assert(out.tag == 0);

    _Alignas(8) uint32_t values[] = {0, 0, UINT32_MAX};
    pruv_owned_v1 read = {(void *)(values + 1), 2, 2};
    assert(pruv_abi_second(&read) == UINT32_MAX);
    pruv_owned_v1 keys, moved;
    pruv_abi_keys(&keys);
    assert(keys.len == 1 && *(uint64_t *)keys.data == UINT64_MAX);
    void *data = keys.data;
    pruv_abi_keep(&keys, &moved);
    assert(moved.data == data && moved.len == 1);
    pruv_owned_free_v1(moved.data, moved.cap, 8, 8);
    return 0;
}
