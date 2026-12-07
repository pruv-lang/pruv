#include "p12g_option.h"
#include <assert.h>
#include <stdint.h>
#include <string.h>

int64_t pruv_abi_read(const pruv_element_Event *);
int64_t pruv_abi_read_rows(const pruv_owned_v1 *);
int64_t pruv_abi_discard(pruv_element_Event *);
int64_t pruv_abi_overlap(uint8_t *, int64_t, const pruv_element_Event *);
void pruv_abi_keep(pruv_element_Event *, pruv_element_Event *);

int main(int argc, char **argv) {
    pruv_element_Event e = {0}, out;
    e.f_kind.tag = EventKind_Empty;
    e.f_note.payload = (pruv_owned_v1){(void *)(uintptr_t)1, -1, -1};
    assert(pruv_abi_read(&e) == 0);
    pruv_element_Event_free_fields(&e);
    assert(pruv_abi_discard(&e) == 0);
    e.f_note.tag = 1;
    e.f_note.payload = (pruv_owned_v1){pruv_owned_alloc_v1(1, 1, 1), 1, 1};
    *(uint8_t *)e.f_note.payload.data = 'x';
    e.f_latest.tag = 1;
    e.f_latest.payload.f_ids = (pruv_owned_v1){pruv_owned_alloc_v1(2, 8, 8), 0, 2};
    e.f_flag = (pruv_option_bool){1, 1};
    if (argc > 1) {
        if (!strcmp(argv[1], "row_utf8") || !strcmp(argv[1], "row_descriptor")) {
            pruv_owned_v1 rows = {&e, 1, 1};
            if (!strcmp(argv[1], "row_utf8")) *(uint8_t *)e.f_note.payload.data = 0xff;
            else e.f_note.payload.len = 2;
            pruv_abi_read_rows(&rows);
            return 1;
        }
        if (!strcmp(argv[1], "enum")) {
            e.f_kind.tag = 256;
            e.f_note.payload.len = -1; /* A tag failure precedes even an earlier descriptor load. */
        }
        if (!strcmp(argv[1], "option")) e.f_note.tag = 2;
        if (!strcmp(argv[1], "bool")) e.f_flag.payload = 2;
        if (!strcmp(argv[1], "overlap")) {
            pruv_abi_overlap((uint8_t *)e.f_latest.payload.f_ids.data + 8, 1, &e);
            return 1;
        }
        pruv_abi_discard(&e);
        return 1;
    }
    pruv_abi_keep(&e, &out);
    assert(out.f_note.tag == 1 && out.f_latest.tag == 1 && out.f_flag.payload == 1);
    pruv_element_Event_free_fields(&out);
    pruv_element_Event_free_fields(&out);
    return 0;
}
