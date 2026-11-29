#include "p12g_tuple.h"
#include <assert.h>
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

int main(int argc, char **argv) {
    const char *mode = argc > 1 ? argv[1] : "";
    Text text, moved;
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
    Pair p = {{pruv_owned_alloc_v1(4,1,1), 1, 4}, {pruv_owned_alloc_v1(2,8,8), 2, 2}}, out;
    *(uint8_t *)p.f_0.data = 9;
    memcpy(p.f_1.data, (int64_t[]){17, 88}, 16);
    if (!strcmp(mode,"same")) p.f_0.data = p.f_1.data;
    if (!strcmp(mode,"second")) p.f_1.len = 3;
    if (!strcmp(mode,"inout")) {
        pruv_abi_overlap((uint8_t *)p.f_0.data + 3, 1, &p);
        return 1;
    }
    if (argc == 1) assert(pruv_abi_read_pair(&p) == 2);
    pruv_abi_keep_pair(&p, strcmp(mode,"requires") != 0, &out);
    assert(argc == 1 && out.f_0.data == p.f_0.data && out.f_1.data == p.f_1.data);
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
