#include "pruv_owned.h"
#include <assert.h>
#include <stdint.h>
#include <string.h>

/* R-6f-23: `{ int64_t tag; pruv_owned_v1 value; }`, an inactive (None) descriptor is written as zero */
typedef struct { int64_t tag; pruv_owned_v1 value; } opt_vec;
void pruv_abi_words(int64_t, opt_vec *);
void pruv_abi_inspect(int64_t tag, const pruv_owned_v1 *view, opt_vec *out);
void pruv_abi_idx(int64_t, opt_vec *);
typedef struct { pruv_owned_v1 ids; } ids_rec;
void pruv_abi_ids_head(const ids_rec *, opt_vec *);

static void free_words(opt_vec *o) {
    pruv_owned_v1 *items = o->value.data;
    for (int64_t i = 0; i < o->value.len; i++) pruv_owned_free_v1(items[i].data, items[i].cap, 1, 1);
    pruv_owned_free_v1(o->value.data, o->value.cap, 24, 8);
}

int main(int argc, char **argv) {
    if (argc > 1 && !strcmp(argv[1], "tag")) {
        opt_vec out;
        pruv_abi_inspect(2, NULL, &out);
        return 0;
    }
    if (argc > 1 && !strcmp(argv[1], "text_overlap")) {
        opt_vec out;
        memset(&out, 0, sizeof out);
        pruv_owned_v1 text = { &out, 1, 1 };
        pruv_owned_v1 view = { &text, 1, 1 };
        pruv_abi_inspect(1, &view, &out);
        return 0;
    }
    if (argc > 1) {
        /* R-6f-23 overlap scan: the record argument's buffer is the result slot itself -> exit 101 */
        static opt_vec slot;
        int64_t *words = (int64_t *)&slot;
        words[0] = 7;
        ids_rec r = { { words, 1, 4 } };
        pruv_abi_ids_head(&r, &slot);
        return 0;
    }
    opt_vec o;
    memset(&o, 0x5a, sizeof o);
    pruv_abi_inspect(0, NULL, &o);
    assert(o.tag == 0 && o.value.data == NULL && o.value.len == 0 && o.value.cap == 0);
    pruv_abi_words(-1, &o);
    assert(o.tag == 0 && o.value.data == NULL && o.value.len == 0 && o.value.cap == 0);
    pruv_abi_words(0, &o);
    assert(o.tag == 1 && o.value.len == 0);
    free_words(&o);
    pruv_abi_words(3, &o);
    assert(o.tag == 1 && o.value.len == 3 && o.value.cap > o.value.len);  /* len < cap: free by cap */
    pruv_owned_v1 *items = o.value.data;
    for (int i = 0; i < 3; i++) assert(items[i].len == 4 && !memcmp(items[i].data, "word", 4));
    free_words(&o);
    memset(&o, 0x5a, sizeof o);
    pruv_abi_idx(101, &o);
    assert(o.tag == 0 && o.value.data == NULL && o.value.len == 0 && o.value.cap == 0);
    pruv_abi_idx(5, &o);
    assert(o.tag == 1 && o.value.len == 5 && o.value.cap >= 5 && ((uint64_t *)o.value.data)[4] == UINT64_MAX);
    pruv_owned_free_v1(o.value.data, o.value.cap, 8, 8);
    int64_t seven[2] = { 7, 8 };
    ids_rec r = { { seven, 2, 2 } };
    pruv_abi_ids_head(&r, &o);  /* disjoint: Some([7]) */
    assert(o.tag == 1 && o.value.len == 1 && ((int64_t *)o.value.data)[0] == 7);
    pruv_owned_free_v1(o.value.data, o.value.cap, 8, 8);
    return 0;
}
