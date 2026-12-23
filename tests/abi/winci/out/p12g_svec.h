#pragma once
#include <stddef.h>
#include "pruv_owned.h"
#define PRUV_LAYOUT 2
typedef struct {
    int64_t f_n;
    uint8_t f_flag;
    pruv_owned_v1 f_title;
    pruv_owned_v1 f_bytes;
} pruv_element_Item;
_Static_assert(sizeof(pruv_element_Item) == 64 && _Alignof(pruv_element_Item) == 8, "element layout");
static inline void pruv_element_Item_free_fields(pruv_element_Item *p) {
    (void)p;
    pruv_owned_free_v1((p->f_title).data, (p->f_title).cap, 1, 1);
    (p->f_title) = (pruv_owned_v1){0};
    pruv_owned_free_v1((p->f_bytes).data, (p->f_bytes).cap, 1, 1);
    (p->f_bytes) = (pruv_owned_v1){0};
}
static inline void pruv_element_Item_free(pruv_owned_v1 v) {
    pruv_element_Item *p = (pruv_element_Item *)v.data;
    for (int64_t i = 0; i < v.len; ++i) pruv_element_Item_free_fields(p + i);
    pruv_owned_free_v1(v.data, v.cap, 64, 8);
}
