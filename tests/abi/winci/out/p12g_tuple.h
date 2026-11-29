#pragma once
#include "pruv_owned.h"
typedef struct {
    uint8_t f_valid;
    pruv_owned_v1 f_label;
} pruv_element_Row;
_Static_assert(sizeof(pruv_element_Row) == 32 && _Alignof(pruv_element_Row) == 8, "element layout");
static inline void pruv_element_Row_free(pruv_owned_v1 v) {
    pruv_element_Row *p = (pruv_element_Row *)v.data;
    for (int64_t i = 0; i < v.len; ++i) {
        pruv_owned_free_v1(p[i].f_label.data, p[i].f_label.cap, 1, 1);
    }
    pruv_owned_free_v1(v.data, v.cap, 32, 8);
}
typedef struct {
    pruv_owned_v1 f_0; /* word 0 */
    pruv_owned_v1 f_1; /* word 3 */
} Pruv__tup_10_vec_lRow_r_11_vec_lbool_r;
_Static_assert(sizeof(Pruv__tup_10_vec_lRow_r_11_vec_lbool_r) == 48, "tuple layout");
static inline void Pruv__tup_10_vec_lRow_r_11_vec_lbool_r_free(Pruv__tup_10_vec_lRow_r_11_vec_lbool_r *p) {
    pruv_element_Row_free(p->f_0);
    p->f_0 = (pruv_owned_v1){0};
    pruv_owned_free_v1(p->f_1.data, p->f_1.cap, 1, 1);
    p->f_1 = (pruv_owned_v1){0};
}
typedef struct {
    pruv_owned_v1 f_0; /* word 0 */
    pruv_owned_v1 f_1; /* word 3 */
} Pruv__tup_5_array_10_array__u16;
_Static_assert(sizeof(Pruv__tup_5_array_10_array__u16) == 48, "tuple layout");
static inline void Pruv__tup_5_array_10_array__u16_free(Pruv__tup_5_array_10_array__u16 *p) {
    pruv_owned_free_v1(p->f_0.data, p->f_0.cap, 8, 8);
    p->f_0 = (pruv_owned_v1){0};
    pruv_owned_free_v1(p->f_1.data, p->f_1.cap, 2, 2);
    p->f_1 = (pruv_owned_v1){0};
}
typedef struct {
    pruv_owned_v1 f_0; /* word 0 */
    int64_t f_1; /* word 3 */
} Pruv__tup_6_string_3_i64;
_Static_assert(sizeof(Pruv__tup_6_string_3_i64) == 32, "tuple layout");
static inline void Pruv__tup_6_string_3_i64_free(Pruv__tup_6_string_3_i64 *p) {
    pruv_owned_free_v1(p->f_0.data, p->f_0.cap, 1, 1);
    p->f_0 = (pruv_owned_v1){0};
}
typedef struct {
    pruv_owned_v1 f_0; /* word 0 */
    int64_t f_1; /* word 3 */
} Pruv__tup_6_string_4_bool;
_Static_assert(sizeof(Pruv__tup_6_string_4_bool) == 32, "tuple layout");
static inline void Pruv__tup_6_string_4_bool_free(Pruv__tup_6_string_4_bool *p) {
    pruv_owned_free_v1(p->f_0.data, p->f_0.cap, 1, 1);
    p->f_0 = (pruv_owned_v1){0};
}
typedef struct {
    pruv_owned_v1 f_0; /* word 0 */
    pruv_owned_v1 f_1; /* word 3 */
} Pruv__tup_9_array__u8_10_vec_li64_r;
_Static_assert(sizeof(Pruv__tup_9_array__u8_10_vec_li64_r) == 48, "tuple layout");
static inline void Pruv__tup_9_array__u8_10_vec_li64_r_free(Pruv__tup_9_array__u8_10_vec_li64_r *p) {
    pruv_owned_free_v1(p->f_0.data, p->f_0.cap, 1, 1);
    p->f_0 = (pruv_owned_v1){0};
    pruv_owned_free_v1(p->f_1.data, p->f_1.cap, 8, 8);
    p->f_1 = (pruv_owned_v1){0};
}
