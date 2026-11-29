#include "p12g_svec.h"
#include <assert.h>
#include <string.h>

typedef pruv_element_Item Item;
int64_t pruv_abi_length(const pruv_owned_v1 *);
int64_t pruv_abi_number(const pruv_owned_v1 *, int64_t);
int64_t pruv_abi_flagged(const pruv_owned_v1 *, int64_t);
int64_t pruv_abi_first_title(const pruv_owned_v1 *, int64_t);
int64_t pruv_abi_byte_at(const pruv_owned_v1 *, int64_t);
int64_t pruv_abi_checked(pruv_owned_v1 *, const pruv_owned_v1 *);
void pruv_abi_keep(pruv_owned_v1 *, pruv_owned_v1 *);
void pruv_abi_made(pruv_owned_v1 *);

static pruv_owned_v1 byte(unsigned char x) {
    pruv_owned_v1 v = {pruv_owned_alloc_v1(1, 1, 1), 1, 1};
    *(unsigned char *)v.data = x;
    return v;
}
int main(int argc, char **argv) {
    pruv_owned_v1 empty = {0}, out;
    pruv_owned_v1 v = {pruv_owned_alloc_v1(2, sizeof(Item), _Alignof(Item)), 2, 2};
    Item *p = v.data;
    p[0] = (Item){12, 1, byte('A'), byte(17)};
    p[1] = (Item){34, 0, byte('B'), byte(18)};
    if (argc > 1) {
        if (!strcmp(argv[1], "bool")) p[1].f_flag = 2;
        if (!strcmp(argv[1], "nested")) p[1].f_bytes.len = 2;
        if (!strcmp(argv[1], "utf8")) *(unsigned char *)p[1].f_title.data = 0xff;
        if (!strcmp(argv[1], "second")) { p[0].f_flag = 2; empty.len = 1; }
        pruv_abi_checked(&v, &empty);
        return 1;
    }
    assert(pruv_abi_length(&empty) == 0 && pruv_abi_length(&v) == 2);
    assert(pruv_abi_number(&v, 0) == 12 && pruv_abi_number(&v, 1) == 34);
    assert(pruv_abi_flagged(&v, 0) && !pruv_abi_flagged(&v, 1));
    assert(pruv_abi_first_title(&v, 0) && !pruv_abi_first_title(&v, 1));
    assert(pruv_abi_byte_at(&v, 0) == 17 && pruv_abi_byte_at(&v, 1) == 18);
    pruv_abi_keep(&v, &out);
    assert(out.data == p && out.len == 2 && out.cap == 2);
    pruv_element_Item_free(out);
    pruv_abi_made(&out);
    p = out.data;
    assert(out.len == 1 && p->f_n == 14 && p->f_flag == 1);
    assert(p->f_title.len == 2 && !memcmp(p->f_title.data, "ok", 2));
    assert(p->f_bytes.len == 1 && *(unsigned char *)p->f_bytes.data == 73);
    pruv_element_Item_free(out);
}
