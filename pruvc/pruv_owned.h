#ifndef PRUV_OWNED_H
#define PRUV_OWNED_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

#define PRUV_OWNED_ABI_V1 1
typedef struct { void *data; int64_t len; int64_t cap; } pruv_owned_v1;
extern const int64_t pruv_owned_abi_version;
void *pruv_owned_alloc_v1(int64_t cap, int64_t size, int64_t align);
void pruv_owned_free_v1(void *data, int64_t cap, int64_t size, int64_t align);
void pruv_owned_check_v1(const pruv_owned_v1 *d, int64_t size, int64_t align);

#ifdef __cplusplus
}
#endif
#endif
