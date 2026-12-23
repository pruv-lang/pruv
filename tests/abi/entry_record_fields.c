#include "fields.h"
#include <assert.h>
#include <stdint.h>
#include <string.h>

void pruv_abi_envelope(pruv_element_Envelope *);
int64_t pruv_abi_discard(pruv_element_Envelope *);
int64_t pruv_abi_gate_read(const pruv_element_Gate *);
int64_t pruv_abi_gate_pair(pruv_element_Gate *, const pruv_element_Gate *);
void pruv_abi_gate_keep(pruv_element_Gate *, int64_t out[5]);
void pruv_abi_change(int64_t, pruv_element_Change *);

int main(int argc, char **argv) {
    if (argc > 1 && !strncmp(argv[1], "gate_", 5)) {
        pruv_element_Gate a = {0, 0, {pruv_owned_alloc_v1(40, 1, 1), 1, 40}};
        if (!strcmp(argv[1], "gate_descriptor")) {
            a.f_spoken.len = 41;
            pruv_abi_gate_read(&a);
        } else if (!strcmp(argv[1], "gate_overlap")) {
            pruv_element_Gate b = a;
            pruv_abi_gate_pair(&a, &b);
        } else {
            pruv_abi_gate_keep(&a, a.f_spoken.data);
        }
        return 1;
    }
    pruv_element_Envelope e = {0};
    e.f_n = 23;
    memset(&e.f_msg.payload, 0xff, sizeof e.f_msg.payload);
    assert(pruv_abi_discard(&e) == 23);
    e.f_msg.tag = 1;
    e.f_msg.payload.tag = Message_Text;
    pruv_owned_v1 text = {pruv_owned_alloc_v1(1, 1, 1), 1, 1};
    *(uint8_t *)text.data = 'x';
    e.f_msg.payload.payload.Text.f_s = text;
    if (argc > 1) {
        e.f_msg.payload.tag = 99;
        e.f_msg.payload.payload.Text.f_s.len = -1;
        if (!strcmp(argv[1], "option")) e.f_msg.tag = 2;
        if (!strcmp(argv[1], "descriptor")) e.f_msg.payload.tag = Message_Text;
        pruv_abi_discard(&e);
        return 1;
    }
    assert(pruv_abi_discard(&e) == 23);

    pruv_abi_envelope(&e);
    assert(e.f_msg.tag == 1 && e.f_msg.payload.tag == Message_Text);
    assert(e.f_msg.payload.payload.Text.f_s.len == 5);
    assert(!memcmp(e.f_msg.payload.payload.Text.f_s.data, "owned", 5));
    pruv_element_Envelope_free_fields(&e);
    pruv_element_Envelope_free_fields(&e);

    pruv_element_Gate g = {7, 9, {pruv_owned_alloc_v1(3, 1, 1), 2, 3}};
    memcpy(g.f_spoken.data, "\xff\x01", 2);
    assert(pruv_abi_gate_read(&g) == 2);
    int64_t out[5];
    pruv_abi_gate_keep(&g, out);
    assert(out[0] == 7 && out[1] == 9 && out[3] == 2 && out[4] == 3);
    assert(!memcmp((void *)(uintptr_t)out[2], "\xff\x01", 2));
    pruv_owned_free_v1((void *)(uintptr_t)out[2], out[4], 1, 1);

    pruv_element_Change change;
    pruv_abi_change(13, &change);
    assert(change.f_ok && change.f_target.f_n == 13);
    assert(change.f_target.f_name.len == 3 && !memcmp(change.f_target.f_name.data, "abc", 3));
    pruv_element_Change_free_fields(&change);
    return 0;
}
