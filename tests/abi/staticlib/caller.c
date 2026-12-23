#include "lraw.h"
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc > 1 && !strcmp(argv[1], "fail"))
        return (int)lraw__pruv_abi_checked_rows(0);
    unsigned char bytes[35] = {'L','R','A','W',2,0,0,0,3,0,0,0,3};
    const void *data = bytes;
#ifdef __OBJC__
    NSData *input = [NSData dataWithBytesNoCopy:bytes length:sizeof bytes freeWhenDone:NO];
    data = input.bytes;
#endif
    printf("%" PRId64, lraw__pruv_abi_lraw_status(data, 34));
    printf(" %" PRId64, lraw__pruv_abi_lraw_status(data, 15));
    bytes[0] = 0;
    printf(" %" PRId64, lraw__pruv_abi_lraw_status(data, 34));
    bytes[0] = 'L';
    bytes[4] = 0;
    printf(" %" PRId64, lraw__pruv_abi_lraw_status(data, 34));
    bytes[4] = 2;
    bytes[12] = 2;
    printf(" %" PRId64, lraw__pruv_abi_lraw_status(data, 34));
    bytes[12] = 3;
    printf(" %" PRId64, lraw__pruv_abi_lraw_status(data, 33));
    printf(" %" PRId64, lraw__pruv_abi_lraw_status(data, 35));
    printf(" %" PRId64 "\n", lraw__pruv_abi_lraw_status(NULL, 0));
    int64_t header[5];
    lraw__pruv_abi_lraw_header(data, 34, header);
    for (int i = 0; i < 5; ++i) printf("%" PRId64 " ", header[i]);
    printf("%" PRId64 "\n", lraw__pruv_abi_vision_revision());
    struct { const char *data; int64_t len; } languages;
    lraw__pruv_abi_vision_languages(&languages);
    printf("%.*s\n", (int)languages.len, languages.data);
#ifdef EXTRA
    pruv_tagged_v1 pair = extra__pruv_abi_tagged(extra__pruv_abi_twice(21));
    printf("%" PRId64 " %" PRId64 " %u %" PRIu64 "\n", pair.tag, pair.value,
           (unsigned)extra__pruv_abi_narrow(65535), extra__pruv_abi_wide(UINT64_MAX));
#endif
    return 0;
}
