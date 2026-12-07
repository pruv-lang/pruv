#include "p12g_tuple.h"
#include <assert.h>
#include <stdlib.h>
#include <string.h>

typedef Pruv__tup_6_string_3_i64 Text;
typedef Pruv__tup_9_array__u8_10_vec_li64_r Pair;
typedef Pruv__tup_6_string_4_bool Flag;
typedef Pruv__tup_10_vec_lRow_r_11_vec_lbool_r Rows;
void pruv_abi_keep_rows(Rows *, Rows *);
void pruv_abi_make_text(Text *);
void pruv_abi_keep_text(Text *, Text *);
int64_t pruv_abi_read_text(const Text *);
void pruv_abi_keep_pair(Pair *, int64_t, Pair *);
int64_t pruv_abi_read_pair(const Pair *);
int64_t pruv_abi_read_flag(const Flag *);
int64_t pruv_abi_overlap(uint8_t *, int64_t, const Pair *);

int64_t pruv_abi_cross(Pair *, const pruv_owned_v1 *);
int64_t pruv_abi_two_rows(const pruv_owned_v1 *);
int64_t pruv_abi_state_alias(pruv_element_State *, const Text *);
int64_t pruv_abi_enum_alias(const Payload *, Text *);
int64_t pruv_abi_inspect(const int64_t *);
void pruv_abi_make_mixed(int64_t *);

int64_t pruv_abi_separate(pruv_owned_v1 *, pruv_owned_v1 *);

static Pair out;
static unsigned char marker[sizeof(out)];
static void check_untouched(void) {
    assert(!memcmp(&out, marker, sizeof(out)));
}

int main(int argc, char **argv) {
    const char *mode = argc > 1 ? argv[1] : "";
    Text text, moved;
    if (!strcmp(mode, "separate")) {
        pruv_abi_make_text(&text);
        pruv_owned_v1 second = text.f_0;
        pruv_abi_separate(&text.f_0, &second);
        return 1;
    }
    if (!strcmp(mode, "mixed")) {
        int64_t words[] = {31, -7, 23, 1, (intptr_t)"test", 4, 4};
        assert(pruv_abi_inspect(words) == 4);
        pruv_abi_make_mixed(words);
        assert(words[0] == -12 && words[1] == 44 && words[2] == 19 && words[3] == 0);
        assert(words[5] == 3 && words[6] >= 3 && !memcmp((void *)(intptr_t)words[4], "mix", 3));
        pruv_owned_free_v1((void *)(intptr_t)words[4], words[6], 1, 1);
        return 0;
    }
    if (!strcmp(mode, "state") || !strcmp(mode, "enum")) {
        pruv_abi_make_text(&text);
        if (!strcmp(mode, "state")) {
            pruv_element_State st = {text.f_0};
            pruv_abi_state_alias(&st, &text);
        } else {
            Payload e = {.tag = Payload_Text, .payload.Text.f_s = text.f_0};
            pruv_abi_enum_alias(&e, &text);
        }
        return 1;
    }
    if (!strcmp(mode, "inner")) {
        pruv_owned_v1 vecs[2], label = {pruv_owned_alloc_v1(1,1,1), 1, 1};
        *(char *)label.data = 'a';
        for (int i = 0; i < 2; ++i) {
            vecs[i] = (pruv_owned_v1){pruv_owned_alloc_v1(1,sizeof(pruv_element_Row),8), 1, 1};
            *(pruv_element_Row *)vecs[i].data = (pruv_element_Row){1, label};
        }
        pruv_abi_two_rows(vecs);
        return 1;
    }
    // GAPFIX-3C: nested labels of the two taken row vectors overlap at different starts (both component orders)
    if (!strcmp(mode, "inner_fwd") || !strcmp(mode, "inner_rev")) {
        pruv_owned_v1 vecs[2], blk = {pruv_owned_alloc_v1(8,1,1), 8, 8};
        memset(blk.data, 'a', 8);
        int rev = !strcmp(mode, "inner_rev");
        for (int i = 0; i < 2; ++i) {
            vecs[i] = (pruv_owned_v1){pruv_owned_alloc_v1(1,sizeof(pruv_element_Row),8), 1, 1};
            int low = (i == 0) != rev;
            *(pruv_element_Row *)vecs[i].data = (pruv_element_Row){1, {(char *)blk.data + (low ? 0 : 2), 4, 4}};
        }
        pruv_abi_two_rows(vecs);
        return 1;
    }
    // GAPFIX-3C: many rows with disjoint labels interleaved between the two vectors are accepted
    if (!strcmp(mode, "large")) {
        enum { N = 20000 };
        pruv_owned_v1 vecs[2];
        for (int i = 0; i < 2; ++i) vecs[i] = (pruv_owned_v1){pruv_owned_alloc_v1(N,sizeof(pruv_element_Row),8), N, N};
        for (int k = 0; k < N; ++k) for (int i = 0; i < 2; ++i) {
            pruv_owned_v1 label = {pruv_owned_alloc_v1(1,1,1), 1, 1};
            *(char *)label.data = 'a';
            ((pruv_element_Row *)vecs[i].data)[k] = (pruv_element_Row){1, label};
        }
        assert(pruv_abi_two_rows(vecs) == N);
        return 0;
    }
    if (!strncmp(mode, "row_", 4)) {
        Rows rows = {{pruv_owned_alloc_v1(1,sizeof(pruv_element_Row),8), 1, 1},
                     {pruv_owned_alloc_v1(2,1,1), 1, 2}}, result;
        pruv_element_Row *item = rows.f_0.data;
        item->f_valid = 1;
        item->f_label = (pruv_owned_v1){rows.f_1.data, 1, 1};
        *(uint8_t *)rows.f_1.data = !strcmp(mode,"row_bool") ? 2 : 1;
        if (!strcmp(mode,"row_descriptor")) {
            item->f_valid = 2;
            item->f_label.len = -1;
        }
        if (!strcmp(mode, "row_free")) {
            item->f_label.data = pruv_owned_alloc_v1(1,1,1);
            *(char *)item->f_label.data = 'b';
            pruv_abi_keep_rows(&rows, &result);
            Pruv__tup_10_vec_lRow_r_11_vec_lbool_r_free(&result);
            assert(!result.f_0.data && !result.f_0.len && !result.f_0.cap);
            assert(!result.f_1.data && !result.f_1.len && !result.f_1.cap);
            return 0;
        }
        pruv_abi_keep_rows(&rows, &result);
        return 1;
    }
    if (!strcmp(mode,"utf8") || !strcmp(mode,"bool")) {
        pruv_abi_make_text(&text);
        if (!strcmp(mode,"utf8")) {
            *(uint8_t *)text.f_0.data = 255;
            pruv_abi_read_text(&text);
        } else {
            Flag flag = {text.f_0, 2};
            pruv_abi_read_flag(&flag);
        }
        return 1;
    }
    Pair p = {{pruv_owned_alloc_v1(4,1,1), 1, 4}, {pruv_owned_alloc_v1(2,8,8), 2, 2}};
    *(uint8_t *)p.f_0.data = 9;
    memcpy(p.f_1.data, (int64_t[]){17, 88}, 16);
    pruv_owned_v1 saved[] = {p.f_0, p.f_1};
    if (!strcmp(mode,"read_alias")) {
        Pair alias = {p.f_1, p.f_1};
        assert(pruv_abi_read_pair(&alias) == 2);
        Pruv__tup_9_array__u8_10_vec_li64_r_free(&p);
        return 0;
    }
    if (!strcmp(mode,"cross")) {
        pruv_abi_cross(&p, &p.f_0);
        return 1;
    }
    if (!strcmp(mode,"requires")) {
        memset(marker, 0xa5, sizeof(marker));
        memcpy(&out, marker, sizeof(out));
        assert(atexit(check_untouched) == 0);
    }
    if (!strcmp(mode,"same")) p.f_0.data = p.f_1.data;
    if (!strcmp(mode,"second")) p.f_1.len = 3;
    if (!strcmp(mode,"inout")) {
        pruv_abi_overlap((uint8_t *)p.f_0.data + 3, 1, &p);
        return 1;
    }
    if (argc == 1) assert(pruv_abi_read_pair(&p) == 2);
    pruv_abi_keep_pair(&p, strcmp(mode,"requires") != 0, &out);
    assert(argc == 1 && out.f_0.data == saved[0].data && out.f_1.data == saved[1].data
           && out.f_0.cap == saved[0].cap && out.f_1.cap == saved[1].cap);
    assert(*(uint8_t *)out.f_0.data == 9 && ((int64_t *)out.f_1.data)[1] == 88);
    Pruv__tup_9_array__u8_10_vec_li64_r_free(&out);
    pruv_abi_make_text(&text);
    assert(pruv_abi_read_text(&text) == 5);
    pruv_abi_keep_text(&text, &moved);
    assert(moved.f_1 == 17 && moved.f_0.len == 5 && !memcmp(moved.f_0.data, "caf\xc3\xa9", 5));
    Pruv__tup_6_string_3_i64_free(&moved);
    Pair empty = {0};
    pruv_abi_keep_pair(&empty, 1, &out);
    assert(pruv_abi_read_pair(&out) == 0);
    Pruv__tup_9_array__u8_10_vec_li64_r_free(&out);
    return 0;
}
