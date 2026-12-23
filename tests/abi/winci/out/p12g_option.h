#pragma once
#include <stddef.h>
#include "pruv_owned.h"
#define PRUV_LAYOUT 2
typedef struct {
    int64_t tag;
    union {
        struct {
            pruv_owned_v1 f_s;
        } Text;
    } payload;
} EventKind;
_Static_assert(sizeof(EventKind) == 32, "enum layout");
static inline void EventKind_free(EventKind *p) {
    switch (p->tag) {
    case 0:
        break;
    case 1:
        pruv_owned_free_v1((p->payload.Text.f_s).data, (p->payload.Text.f_s).cap, 1, 1);
        (p->payload.Text.f_s) = (pruv_owned_v1){0};
        break;
    }
}
#define EventKind_Empty INT64_C(0)
#define EventKind_Text INT64_C(1)
typedef uint8_t Status;
#define Status_New INT64_C(0)
#define Status_Seen INT64_C(1)
typedef struct { uint8_t tag; int64_t payload; } pruv_option_i64;
_Static_assert(sizeof(pruv_option_i64) == 16 && offsetof(pruv_option_i64, payload) == 8, "option layout");
static inline void pruv_option_i64_free(pruv_option_i64 *p) {
    if (p->tag == 1) {
    }
    p->tag = 0;
}
typedef struct {
    pruv_owned_v1 f_ids;
} pruv_element_Inner;
_Static_assert(sizeof(pruv_element_Inner) == 24 && _Alignof(pruv_element_Inner) == 8, "element layout");
static inline void pruv_element_Inner_free_fields(pruv_element_Inner *p) {
    (void)p;
    pruv_owned_free_v1((p->f_ids).data, (p->f_ids).cap, 8, 8);
    (p->f_ids) = (pruv_owned_v1){0};
}
static inline void pruv_element_Inner_free(pruv_owned_v1 v) {
    pruv_element_Inner *p = (pruv_element_Inner *)v.data;
    for (int64_t i = 0; i < v.len; ++i) pruv_element_Inner_free_fields(p + i);
    pruv_owned_free_v1(v.data, v.cap, 24, 8);
}
typedef struct { uint8_t tag; pruv_element_Inner payload; } pruv_option_Inner;
_Static_assert(sizeof(pruv_option_Inner) == 32 && offsetof(pruv_option_Inner, payload) == 8, "option layout");
static inline void pruv_option_Inner_free(pruv_option_Inner *p) {
    if (p->tag == 1) {
        pruv_element_Inner_free_fields(&(p->payload));
    }
    p->tag = 0;
}
typedef struct { uint8_t tag; pruv_owned_v1 payload; } pruv_option_string;
_Static_assert(sizeof(pruv_option_string) == 32 && offsetof(pruv_option_string, payload) == 8, "option layout");
static inline void pruv_option_string_free(pruv_option_string *p) {
    if (p->tag == 1) {
        pruv_owned_free_v1((p->payload).data, (p->payload).cap, 1, 1);
        (p->payload) = (pruv_owned_v1){0};
    }
    p->tag = 0;
}
typedef struct { uint8_t tag; uint8_t payload; } pruv_option_bool;
_Static_assert(sizeof(pruv_option_bool) == 2 && offsetof(pruv_option_bool, payload) == 1, "option layout");
static inline void pruv_option_bool_free(pruv_option_bool *p) {
    if (p->tag == 1) {
    }
    p->tag = 0;
}
typedef struct {
    EventKind f_kind;
    Status f_status;
    pruv_option_i64 f_at_ms;
    pruv_owned_v1 f_key;
    pruv_owned_v1 f_ids;
    pruv_option_Inner f_latest;
    pruv_option_string f_note;
    pruv_option_bool f_flag;
    pruv_owned_v1 f_bits;
    pruv_owned_v1 f_labels;
    pruv_owned_v1 f_items;
} pruv_element_Event;
_Static_assert(sizeof(pruv_element_Event) == 248 && _Alignof(pruv_element_Event) == 8, "element layout");
static inline void pruv_element_Event_free_fields(pruv_element_Event *p) {
    (void)p;
    EventKind_free(&(p->f_kind));
    pruv_option_i64_free(&(p->f_at_ms));
    pruv_owned_free_v1((p->f_key).data, (p->f_key).cap, 1, 1);
    (p->f_key) = (pruv_owned_v1){0};
    pruv_owned_free_v1((p->f_ids).data, (p->f_ids).cap, 8, 8);
    (p->f_ids) = (pruv_owned_v1){0};
    pruv_option_Inner_free(&(p->f_latest));
    pruv_option_string_free(&(p->f_note));
    pruv_option_bool_free(&(p->f_flag));
    pruv_owned_free_v1((p->f_bits).data, (p->f_bits).cap, 1, 1);
    (p->f_bits) = (pruv_owned_v1){0};
    for (int64_t i = 0; i < (p->f_labels).len; ++i) {
        pruv_owned_v1 *item = (pruv_owned_v1 *)(p->f_labels).data + i;
        pruv_owned_free_v1(item->data, item->cap, 1, 1);
    }
    pruv_owned_free_v1((p->f_labels).data, (p->f_labels).cap, 24, 8);
    (p->f_labels) = (pruv_owned_v1){0};
    pruv_element_Inner_free((p->f_items));
    (p->f_items) = (pruv_owned_v1){0};
}
static inline void pruv_element_Event_free(pruv_owned_v1 v) {
    pruv_element_Event *p = (pruv_element_Event *)v.data;
    for (int64_t i = 0; i < v.len; ++i) pruv_element_Event_free_fields(p + i);
    pruv_owned_free_v1(v.data, v.cap, 248, 8);
}
