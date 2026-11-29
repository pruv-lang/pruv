#pragma once
#include "pruv_owned.h"
typedef struct {
    uint8_t f_flag;
    pruv_owned_v1 f_title;
    uint16_t f_code;
} pruv_element_Item;
_Static_assert(sizeof(pruv_element_Item) == 40 && _Alignof(pruv_element_Item) == 8, "element layout");
static inline void pruv_element_Item_free_fields(pruv_element_Item *p) {
    (void)p;
    pruv_owned_free_v1(p->f_title.data, p->f_title.cap, 1, 1);
    p->f_title = (pruv_owned_v1){0};
}
static inline void pruv_element_Item_free(pruv_owned_v1 v) {
    pruv_element_Item *p = (pruv_element_Item *)v.data;
    for (int64_t i = 0; i < v.len; ++i) {
        pruv_owned_free_v1(p[i].f_title.data, p[i].f_title.cap, 1, 1);
    }
    pruv_owned_free_v1(v.data, v.cap, 40, 8);
}
typedef struct {
    int64_t tag;
    union {
        struct {
            pruv_owned_v1 f_s;
        } Text;
        struct {
            pruv_owned_v1 f_b;
        } Bytes;
        struct {
            pruv_owned_v1 f_v;
        } Numbers;
        struct {
            pruv_owned_v1 f_v;
        } Flags;
        struct {
            pruv_owned_v1 f_rows;
        } Items;
        struct {
            pruv_element_Item f_row;
        } Record;
        struct {
            int64_t f_n;
            uint8_t f_flag;
        } Scalar;
    } payload;
} Packet;
_Static_assert(sizeof(Packet) == 48, "enum layout");
#define Packet_Empty INT64_C(0)
#define Packet_Text INT64_C(1)
#define Packet_Bytes INT64_C(2)
#define Packet_Numbers INT64_C(3)
#define Packet_Flags INT64_C(4)
#define Packet_Items INT64_C(5)
#define Packet_Record INT64_C(6)
#define Packet_Scalar INT64_C(7)
static inline void Packet_free(Packet *p) {
    switch (p->tag) {
    case Packet_Empty:
        break;
    case Packet_Text:
        pruv_owned_free_v1(p->payload.Text.f_s.data, p->payload.Text.f_s.cap, 1, 1);
        p->payload.Text.f_s = (pruv_owned_v1){0};
        break;
    case Packet_Bytes:
        pruv_owned_free_v1(p->payload.Bytes.f_b.data, p->payload.Bytes.f_b.cap, 1, 1);
        p->payload.Bytes.f_b = (pruv_owned_v1){0};
        break;
    case Packet_Numbers:
        pruv_owned_free_v1(p->payload.Numbers.f_v.data, p->payload.Numbers.f_v.cap, 8, 8);
        p->payload.Numbers.f_v = (pruv_owned_v1){0};
        break;
    case Packet_Flags:
        pruv_owned_free_v1(p->payload.Flags.f_v.data, p->payload.Flags.f_v.cap, 1, 1);
        p->payload.Flags.f_v = (pruv_owned_v1){0};
        break;
    case Packet_Items:
        pruv_element_Item_free(p->payload.Items.f_rows);
        p->payload.Items.f_rows = (pruv_owned_v1){0};
        break;
    case Packet_Record:
        pruv_element_Item_free_fields(&p->payload.Record.f_row);
        break;
    case Packet_Scalar:
        break;
    }
}
