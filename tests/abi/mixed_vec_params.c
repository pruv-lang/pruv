#include "mixed.h"
#include <assert.h>
#include <string.h>

void pruv_abi_keep(pruv_owned_v1 *, const pruv_owned_v1 *, pruv_owned_v1 *);
void pruv_abi_reverse(const pruv_owned_v1 *, pruv_owned_v1 *, pruv_owned_v1 *);
void pruv_abi_keep_ids(pruv_owned_v1 *, pruv_owned_v1 *, int64_t, pruv_owned_v1 *);

int64_t pruv_abi_with_inout(pruv_owned_v1 *, const pruv_owned_v1 *, uint8_t *, int64_t);

int main(int argc, char **argv) {
    const char *mode = argc == 2 ? argv[1] : "";
    pruv_owned_v1 rows = {pruv_owned_alloc_v1(2, sizeof(pruv_element_Row), 8), 1, 2};
    pruv_element_Row *row = rows.data;
    row->f_id = (pruv_owned_v1){pruv_owned_alloc_v1(16, 1, 1), 3, 16};
    memcpy(row->f_id.data, "red", 3);
    row->f_n = 17;
    pruv_owned_v1 ids = {pruv_owned_alloc_v1(2, sizeof(pruv_owned_v1), 8), 1, 2};
    pruv_owned_v1 *id = ids.data;
    *id = (pruv_owned_v1){pruv_owned_alloc_v1(8, 1, 1), 4, 8};
    memcpy(id->data, "blue", 4);
    pruv_owned_v1 result;
    if (!strcmp(mode, "requires")) {
        pruv_abi_keep_ids(&rows, &ids, 0, &result);
    } else if (!strcmp(mode, "overlap")) {
        // The initialized strings are disjoint. Only their capacities intersect.
        id->data = (char *)row->f_id.data + 8;
        memcpy(id->data, "blue", 4);
        pruv_abi_keep(&rows, &ids, &result);
    } else if (!strcmp(mode, "inout")) {
        pruv_abi_with_inout(&rows, &ids, (uint8_t *)id->data + 6, 1);
    } else if (!strcmp(mode, "result")) {
        pruv_abi_keep(&rows, &ids, (pruv_owned_v1 *)ids.data + 1);
    } else if (!strcmp(mode, "utf8") || !strcmp(mode, "ids_first")) {
        *(unsigned char *)id->data = 0xff;
        if (!strcmp(mode, "ids_first")) rows.len = -1;
        pruv_abi_reverse(&ids, &rows, &result);
    } else if (!strcmp(mode, "rows_first")) {
        *(unsigned char *)row->f_id.data = 0xff;
        ids.len = -1;
        pruv_abi_keep(&rows, &ids, &result);
    } else {
        pruv_abi_keep(&rows, &ids, &result);
        assert(result.data == row && result.len == 1 && result.cap == 2);
        assert(row->f_n == 17 && !memcmp(row->f_id.data, "red", 3));
        pruv_element_Row_free(result);
        assert(!memcmp(id->data, "blue", 4));
        pruv_owned_free_v1(id->data, id->cap, 1, 1);
        pruv_owned_free_v1(ids.data, ids.cap, sizeof(*id), 8);
    }
    return 0;
}
