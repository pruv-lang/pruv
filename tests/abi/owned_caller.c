#include "../../pruvc/pruv_owned.h"
#include <assert.h>
#include <stdlib.h>
#include <string.h>

_Noreturn void pruv_panic_requires(const char *fn, const char *expr);

static pruv_owned_v1 buffer(void) {
    return (pruv_owned_v1){pruv_owned_alloc_v1(2, 16, 16), 0, 2};
}

static void release(pruv_owned_v1 d) {
    pruv_owned_free_v1(d.data, d.cap, 16, 16);
}

static pruv_owned_v1 published;
static void expect_unpublished(void) {
    assert(!published.data && !published.len && !published.cap);
}

static void take_two(pruv_owned_v1 a, pruv_owned_v1 b, const char *mode) {
    pruv_owned_check_v1(&a, 16, 16);
    pruv_owned_check_v1(&b, 16, 16);
    if (!strcmp(mode, "requires")) {
        release(a);
        release(b);
        pruv_panic_requires("take_two", "ready");
    }
    pruv_owned_v1 result = buffer();
    memset(result.data, 42, 16);
    result.len = 1;
    release(a);
    release(b);
    if (!strcmp(mode, "partial")) {
        release(result);
        pruv_panic_requires("take_two", "complete");
    }
    published = result;
}

int main(int argc, char **argv) {
    assert(argc == 2);
    const char *mode = argv[1];
    const int64_t limit = INT64_C(1) << 40;
    pruv_owned_v1 d = {0};
    int64_t size = 16;
    if (!strcmp(mode, "version")) return pruv_owned_abi_version != PRUV_OWNED_ABI_V1;
    if (!strcmp(mode, "empty_alloc")) {
        d.data = pruv_owned_alloc_v1(0, 16, 16);
        assert(!d.data);
        release(d);
        return 0;
    }
    if (!strcmp(mode, "balanced")) {
        d = buffer();
        pruv_owned_check_v1(&d, 16, 16);
        release(d);
        return 0;
    }
    if (!strcmp(mode, "second") || !strcmp(mode, "requires") ||
        !strcmp(mode, "partial") || !strcmp(mode, "success")) {
        pruv_owned_v1 a = buffer(), b = buffer();
        if (!strcmp(mode, "second")) b.len = 3;
        if (strcmp(mode, "success")) atexit(expect_unpublished);
        take_two(a, b, mode);
        pruv_owned_check_v1(&published, 16, 16);
        assert(published.len == 1 && ((unsigned char *)published.data)[0] == 42);
        release(published);
        return 0;
    }
    if (!strcmp(mode, "alloc_overflow")) pruv_owned_alloc_v1(limit, 1 << 24, 16);
    else if (!strcmp(mode, "alloc_cap")) pruv_owned_alloc_v1(-1, 16, 16);
    else if (!strcmp(mode, "layout")) pruv_owned_alloc_v1(0, 3, 2);
    else if (!strcmp(mode, "negative_len")) d.len = -1;
    else if (!strcmp(mode, "len")) d.len = 1;
    else if (!strcmp(mode, "cap")) d.cap = limit + 1;
    else if (!strcmp(mode, "overflow")) { d.cap = limit; size = 1 << 24; }
    else if (!strcmp(mode, "misaligned")) { d.cap = 1; d.data = (void *)(uintptr_t)17; }
    else if (!strcmp(mode, "nonnull_empty")) d.data = (void *)(uintptr_t)16;
    else if (!strcmp(mode, "null")) d.cap = 1;
    else if (!strcmp(mode, "limit")) { d.cap = limit; d.data = (void *)(uintptr_t)16; }
    else if (strcmp(mode, "empty")) return 2;
    pruv_owned_check_v1(&d, size, 16);
    return 0;
}
