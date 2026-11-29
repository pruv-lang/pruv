#include "pruv_owned.h"
#include <assert.h>
#include <string.h>
#include <stdlib.h>

/* Count the actual nonempty releases issued by the generated header. */
static int header_frees;
static void count_free(void *data, int64_t cap, int64_t size, int64_t align) {
    if (data) ++header_frees;
    pruv_owned_free_v1(data, cap, size, align);
}
#define pruv_owned_free_v1 count_free
#include "p12g_enum.h"
#undef pruv_owned_free_v1

int64_t pruv_abi_read(const Packet *);
int64_t pruv_abi_overlap(uint8_t *, int64_t, const Packet *);
int64_t pruv_abi_discard(Packet *);
int64_t pruv_abi_take_pair(Packet *, Packet *, int64_t);
void pruv_abi_keep(Packet *, int64_t, Packet *);
void pruv_abi_make(int64_t, Packet *);

int main(int argc, char **argv) {
    Packet p, out;
    const int expected_frees[] = {0, 1, 1, 1, 1, 2, 1, 0};
    if (argc == 3 && !strcmp(argv[1], "free")) {
        /* Each invocation starts with fresh runtime allocation counters. */
        pruv_abi_make(atoi(argv[2]), &p);
        Packet_free(&p);
        Packet_free(&p);
        return 0;
    }
    if (argc > 1) {
        const char *mode = argv[1];
        if (!strncmp(mode, "pair_", 5)) {
            Packet second;
            pruv_abi_make(Packet_Items, &p);
            pruv_abi_make(Packet_Record, &second);
            if (!strcmp(mode, "pair_invalid")) second.payload.Record.f_row.f_flag = 2;
            pruv_abi_take_pair(&p, &second, strcmp(mode, "pair_requires") != 0);
            return 1;
        }
        if (!strcmp(mode, "flags")) {
            pruv_abi_make(Packet_Flags, &p);
            *(uint8_t *)p.payload.Flags.f_v.data = 2;
            pruv_abi_keep(&p, 1, &out);
            return 1;
        }
        if (!strncmp(mode, "record_", 7)) {
            pruv_abi_make(Packet_Record, &p);
            pruv_element_Item *row = &p.payload.Record.f_row;
            if (!strcmp(mode, "record_descriptor") || !strcmp(mode, "record_both")) row->f_title.len = -1;
            if (!strcmp(mode, "record_bool") || !strcmp(mode, "record_both") ||
                !strcmp(mode, "record_bool_overlap")) row->f_flag = 2;
            if (!strcmp(mode, "record_utf8")) *(uint8_t *)row->f_title.data = 255;
            if (!strcmp(mode, "record_overlap") || !strcmp(mode, "record_bool_overlap"))
                pruv_abi_overlap(row->f_title.data, 1, &p);
            else pruv_abi_keep(&p, 1, &out);
            return 1;
        }
        if (!strcmp(mode, "item_overlap")) {
            pruv_abi_make(Packet_Items, &p);
            pruv_element_Item *row = p.payload.Items.f_rows.data;
            pruv_abi_overlap(row->f_title.data, 1, &p);
            return 1;
        }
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
        if (!strcmp(mode, "tag_high")) p.tag = Packet_Scalar + 1;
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
        void *text_data = k == Packet_Text ? p.payload.Text.f_s.data : NULL;
        pruv_abi_keep(&p, 1, &out);
        if (k == Packet_Text) assert(out.payload.Text.f_s.data == text_data);
        if (k == Packet_Record) assert(out.payload.Record.f_row.f_code == 513);
        if (k == Packet_Scalar) assert(out.payload.Scalar.f_n == 37 && out.payload.Scalar.f_flag == 1);
        assert(out.tag == k && pruv_abi_read(&out) == expected[k]);
        header_frees = 0;
        Packet_free(&out);
        assert(header_frees == expected_frees[k]);
        Packet_free(&out);
        assert(header_frees == expected_frees[k]);
        pruv_abi_make(k, &p);
        assert(pruv_abi_discard(&p) == expected[k]);
    }
    return 0;
}
