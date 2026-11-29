#include "p12g_enum.h"
#include <assert.h>
#include <string.h>

int64_t pruv_abi_read(const Packet *);
int64_t pruv_abi_overlap(uint8_t *, int64_t, const Packet *);
int64_t pruv_abi_discard(Packet *);
void pruv_abi_keep(Packet *, int64_t, Packet *);
void pruv_abi_make(int64_t, Packet *);

int main(int argc, char **argv) {
    Packet p, out;
    if (argc > 1) {
        if (!strcmp(argv[1], "nested") || !strcmp(argv[1], "item_bool")) {
            pruv_abi_make(Packet_Items, &p);
            pruv_element_Item *item = p.payload.Items.f_rows.data;
            if (!strcmp(argv[1], "nested")) item->f_title.len = -1;
            else item->f_flag = 2;
            pruv_abi_keep(&p, 1, &out);
            return 1;
        }
        if (!strcmp(argv[1], "requires")) {
            pruv_abi_make(Packet_Items, &p);
            pruv_abi_keep(&p, 0, &out);
            return 1;
        }
        pruv_abi_make(Packet_Text, &p);
        pruv_owned_v1 *text = &p.payload.Text.f_s;
        if (!strcmp(argv[1], "tag")) { p.tag = -1; text->data = NULL; }
        if (!strcmp(argv[1], "descriptor")) text->len = text->cap + 1;
        if (!strcmp(argv[1], "utf8")) *(uint8_t *)text->data = 255;
        if (!strcmp(argv[1], "bool")) { p.tag = Packet_Scalar; p.payload.Scalar.f_flag = 2; }
        if (!strcmp(argv[1], "overlap")) {
            text->len = 0;
            pruv_abi_overlap(text->data, 1, &p);
        }
        pruv_abi_keep(&p, 1, &out);
        return 1;
    }
    const int64_t expected[] = {0, 2, 2, 1, 1, 1, 4, 37};
    for (int64_t k = Packet_Empty; k <= Packet_Scalar; ++k) {
        pruv_abi_make(k, &p);
        assert(p.tag == k && pruv_abi_read(&p) == expected[k]);
        switch (k) {
        case Packet_Text: assert(!memcmp(p.payload.Text.f_s.data, "ok", 2)); break;
        case Packet_Bytes: assert(((uint8_t *)p.payload.Bytes.f_b.data)[1] == 71); break;
        case Packet_Numbers: assert(*(int64_t *)p.payload.Numbers.f_v.data == 23); break;
        case Packet_Flags: assert(*(uint8_t *)p.payload.Flags.f_v.data == 1); break;
        case Packet_Items: {
            pruv_element_Item *item = p.payload.Items.f_rows.data;
            assert(item->f_code == 511 && item->f_flag && !memcmp(item->f_title.data, "row", 3));
            break;
        }
        case Packet_Record: assert(!memcmp(p.payload.Record.f_row.f_title.data, "item", 4)); break;
        }
        pruv_abi_keep(&p, 1, &out);
        assert(out.tag == k && pruv_abi_read(&out) == expected[k]);
        Packet_free(&out);
        pruv_abi_make(k, &p);
        assert(pruv_abi_discard(&p) == expected[k]);
    }
    return 0;
}
