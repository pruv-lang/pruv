#include "p12g_state.h"
#include <assert.h>
#include <stdlib.h>
#include <string.h>

typedef pruv_element_State State;
int64_t pruv_abi_update(State *);
int64_t pruv_abi_read(State *, const uint8_t *, int64_t);
int64_t pruv_abi_other(State *, uint8_t *, int64_t);
int64_t pruv_abi_checked(State *, pruv_owned_v1 *, const uint8_t *, int64_t);
int64_t pruv_abi_records(State *, const pruv_owned_v1 *);

/* Only the runtime object is compiled with its free functions renamed. */
void runtime_node_free(void *, int64_t, int64_t);
void runtime_owned_free(void *, int64_t, int64_t, int64_t);
typedef struct { uintptr_t address; int64_t cap; } Free;
static Free frees[3];
static size_t nfree;
static Free allocation(pruv_owned_v1 d) { return (Free){(uintptr_t)d.data, d.cap}; }
static void record(void *p, int64_t cap) {
    if (p) {
        assert(nfree < 3);
        frees[nfree++] = (Free){(uintptr_t)p, cap};
    }
}
void pruv_node_free_v1(void *p, int64_t bytes, int64_t align) {
    record(p, bytes); /* All owned fields here have one-byte elements. */
    runtime_node_free(p, bytes, align);
}
void pruv_owned_free_v1(void *p, int64_t cap, int64_t size, int64_t align) {
    record(p, cap);
    runtime_owned_free(p, cap, size, align);
}
static int matches(size_t i, Free d) {
    return frees[i].address == d.address && frees[i].cap == d.cap;
}

static State st, before;
static Free taken;
static const State *watched;
static uint8_t title_bytes[8], bytes_byte;
static void unchanged(void) {
    assert(nfree == (taken.address ? 1u : 0u));
    if (taken.address) assert(matches(0, taken));
    assert(watched->f_tag == before.f_tag && watched->f_delta == before.f_delta &&
           watched->f_count == before.f_count && watched->f_ready == before.f_ready &&
           watched->f_n == before.f_n);
    assert(watched->f_title.data == before.f_title.data && watched->f_title.len == before.f_title.len &&
           watched->f_title.cap == before.f_title.cap &&
           !memcmp(watched->f_title.data, title_bytes, (size_t)before.f_title.cap));
    assert(watched->f_bytes.data == before.f_bytes.data && watched->f_bytes.len == before.f_bytes.len &&
           watched->f_bytes.cap == before.f_bytes.cap && *(uint8_t *)watched->f_bytes.data == bytes_byte);
}
/* Both callers supply one initialized byte in each state buffer. */
void watch_failure(const State *state, const pruv_owned_v1 *expected_free) {
    watched = state;
    before = *state;
    assert(state->f_title.cap > 0 && (size_t)state->f_title.cap <= sizeof(title_bytes));
    memcpy(title_bytes, state->f_title.data, (size_t)state->f_title.cap);
    bytes_byte = *(uint8_t *)state->f_bytes.data;
    if (expected_free) taken = allocation(*expected_free);
    assert(atexit(unchanged) == 0);
}
int main(int argc, char **argv) {
    st = (State){.f_tag = 1, .f_delta = 2, .f_count = 3, .f_n = 3, .f_ready = 1,
                 .f_title = {pruv_owned_alloc_v1(8, 1, 1), 1, 8},
                 .f_bytes = {pruv_owned_alloc_v1(1, 1, 1), 1, 1}};
    memset(st.f_title.data, 'x', (size_t)st.f_title.cap);
    *(uint8_t *)st.f_bytes.data = 173;
    if (argc > 1) {
        const char *mode = argv[1];
        if (!strcmp(mode, "null")) pruv_abi_update(NULL);
        if (!strcmp(mode, "bool") || !strcmp(mode, "descriptor_bool")) st.f_ready = 2;
        if (!strcmp(mode, "nested") || !strcmp(mode, "descriptor_bool")) st.f_bytes.len = 2;
        if (!strcmp(mode, "utf8") || !strcmp(mode, "utf8_overlap")) *(uint8_t *)st.f_title.data = 255;
        if (!strcmp(mode, "requires") || !strcmp(mode, "trusted") ||
            !strcmp(mode, "overlap_requires") || !strcmp(mode, "descriptor_bool")) {
            pruv_owned_v1 v = {pruv_owned_alloc_v1(1, 1, 1), 1, 1};
            *(uint8_t *)v.data = 'z';
            int overlap = !strcmp(mode, "overlap_requires");
            if (strcmp(mode, "trusted")) watch_failure(&st, !strcmp(mode, "requires") ? &v : NULL);
            assert(pruv_abi_checked(&st, &v, overlap ? st.f_title.data : NULL, overlap) == 1);
            assert(st.f_n == 9);
            pruv_element_State_free_fields(&st);
            return 0;
        }
        watch_failure(&st, NULL);
        if (!strcmp(mode, "region") || !strcmp(mode, "utf8_overlap")) pruv_abi_read(&st, (uint8_t *)&st, 1);
        if (!strcmp(mode, "spare")) pruv_abi_other(&st, (uint8_t *)st.f_title.data + 7, 1);
        if (!strcmp(mode, "element")) {
            pruv_element_Item item = {{(uint8_t *)st.f_title.data + 7, 0, 1}};
            pruv_owned_v1 v = {&item, 1, 1};
            pruv_abi_records(&st, &v);
        }
        pruv_abi_update(&st);
        return 1;
    }
    Free old = allocation(st.f_title), bytes = allocation(st.f_bytes);
    assert(pruv_abi_update(&st) == 19 && st.f_n == 19);
    assert(st.f_tag == 241 && st.f_delta == -2049 && st.f_count == 305419896 && !st.f_ready);
    assert(nfree == 1 && matches(0, old));
    assert(st.f_title.len == 12 && !memcmp(st.f_title.data, "longer title", 12));
    assert(st.f_bytes.len == 1 && *(uint8_t *)st.f_bytes.data == 173);
    Free replacement = allocation(st.f_title);
    pruv_element_State_free_fields(&st);
    assert(nfree == 3 && ((matches(1, replacement) && matches(2, bytes)) ||
                          (matches(2, replacement) && matches(1, bytes))));
    return 0;
}
