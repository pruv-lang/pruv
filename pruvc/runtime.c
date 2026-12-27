/*
 * Pruv runtime support for the LLVM backend (pruvc --backend llvm). C11.
 *   clang -O2 -std=c11 -c runtime.c                      (malloc/free)
 *   clang -O2 -std=c11 -DPRUV_RUST_ALLOCATOR -c runtime.c (Rust allocator)
 *
 * Allocation modes:
 *   default              malloc/free.
 *   -DPRUV_RUST_ALLOCATOR arrays are allocated/freed by the Rust bindings via
 *                        extern pruv_host_alloc(len) / pruv_host_free(data, len)
 *                        (called only when len > 0), so a returned array can be
 *                        adopted by Rust Vec::from_raw_parts. This mode also
 *                        defines the no-op pruv_runtime_rust_allocator_v1, which
 *                        the bindings reference so that linking the wrong
 *                        runtime fails.
 * pruv_alloc(len, 0) does not run a fill loop: calloc(len, 8) by default, or
 * extern pruv_host_alloc_zeroed(len) in -DPRUV_RUST_ALLOCATOR mode.
 * Allocation failure or len*8 overflow: pruv_panic_arith("allocation failed").
 *
 * -DPRUV_COUNT_ALLOCS (testing; combinable with either mode): counts successful
 * allocations (len > 0) and pruv_free calls with a non-null pointer, and prints
 * "pruv-alloc-balance: <allocs> <frees>" to stderr at exit (an atexit handler
 * registered by a constructor, so the line appears even with no allocations).
 *
 * Message convention: every panic (in -DPRUV_RUST_ALLOCATOR mode first calls
 * extern pruv_host_flush(), which flushes Rust's stdout) does fflush(stdout),
 * writes the message plus a newline to stderr, then exit(101). Messages match
 * the Rust backend:
 *   pruv: index out of bounds: <i> (len <len>)
 *   pruv: arithmetic error: <detail>
 *   pruv: requires violated: <fn>: <expr>
 *   pruv: requires undefined: <detail>
 * print functions flush stdout after every call.
 *
 * v2 (u8 arrays, G2): pruv_alloc_u8(len, value), pruv_copy_v2(src, len, size,
 * align) and pruv_free_v2(data, len, size, align) handle element sizes 1, 4, 8
 * (size == align). In -DPRUV_RUST_ALLOCATOR mode they call the extern v2 host
 * helpers pruv_host_alloc_v2 / pruv_host_alloc_zeroed_v2 / pruv_host_free_v2 /
 * pruv_host_realloc_v2 (pruv_shrink_v2) and
 * the runtime defines the no-op marker pruv_runtime_rust_allocator_v2, which
 * the bindings reference; a v1 runtime with v2 bindings, or v1 bindings with
 * this runtime, fails to link. The v1 helpers and marker are unchanged.
 * pruv_panic_elem(v, range) prints
 *   pruv: element out of range: <v> (<range>)
 * and exits 101 like the other panics.
 * pruv_panic_repr(v, what) (G2) prints
 *   pruv: invalid representation: <v> (<what>)
 * and exits 101; pruv_check_bool(data, len) (G2) calls it for the first byte
 * of a [bool] array that is not 0 or 1 (raw ABI entry check).
 * Owned ABI v1 (pruv_owned.h): check validates the descriptor without touching data.
 * Alloc/free use the capacity in elements and identical layouts, bypass the cache,
 * and count each nonempty allocation/free. Empty buffers have a null pointer.
 * G9 (docs/G9_SPEC.md 7, 13): recursive-type nodes use a separate allocator pair,
 * pruv_node_alloc_v1(size, align) / pruv_node_free_v1(ptr, size, align), and the link
 * marker pruv_runtime_nodes_v1 (a no-op function the generated module references). The G2 v2
 * buffer ABI above is unchanged. A node is one zero-initialized object of `size` bytes with
 * alignment `align` (a power of two, at most 16); a zero-sized node still allocates one byte.
 * An invalid layout or an allocation failure is pruv_panic_arith("allocation failed").
 * Default mode: calloc/free. -DPRUV_RUST_ALLOCATOR: the node is allocated and freed through
 * the existing generated host helpers pruv_host_alloc_zeroed_v2 / pruv_host_free_v2 with the
 * layout (len 1, size max(size, 1), align), so allocation and free use identical layouts and
 * a Rust-allocated node is never released by C free (or the reverse). Reusing the v2 host
 * helpers keeps every generated bindings file (also those of programs without nodes) linkable
 * with this runtime. Under -DPRUV_COUNT_ALLOCS node allocations and frees go into the SAME
 * counters as buffers, so the "pruv-alloc-balance" line covers nodes.
 * str (G2): pruv_str_boundary(data, len, i) is the UTF-8 character boundary test (i == 0 or i == len, else 0 < i < len and data[i] is not a continuation byte); pruv_substr(data, len, lo, hi) checks the range then both boundaries ("pruv: string slice out of bounds: lo..hi (len n)" / "pruv: UTF-8 boundary error: lo..hi (len n)", exit 101) and returns a fresh copy (v2 layout 1,1); pruv_check_utf8(data, len) rejects a negative len (pruv_panic_repr(len, "str length")), NULL data with len > 0 (pruv_panic_repr(len, "str NULL data")) and ill-formed UTF-8 (Unicode Table 3-7) with pruv_panic_repr(offset, "str UTF-8, byte offset").
 */
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Mirror of pruvc/pruv_owned.h (kept inline so runtime.c builds on its own; tests/abi/check_owned_abi.py
 * compiles a caller that includes the header against this file). */
#define PRUV_OWNED_ABI_V1 1
typedef struct { void *data; int64_t len; int64_t cap; } pruv_owned_v1;

int64_t *pruv_alloc(int64_t len, int64_t value);
int64_t *pruv_copy(const int64_t *src, int64_t len);
void pruv_free(int64_t *data, int64_t len);
void pruv_print_i64(int64_t v);
void pruv_print_u64(int64_t v);
void pruv_print_bool(int64_t v);
_Noreturn void pruv_panic_oob(int64_t i, int64_t len);
_Noreturn void pruv_panic_arith(const char *detail);
_Noreturn void pruv_panic_requires(const char *fn, const char *expr);
_Noreturn void pruv_panic_undefined(const char *detail);
void *pruv_alloc_u8(int64_t len, int64_t value);
void *pruv_copy_v2(const void *src, int64_t len, int64_t size, int64_t align);
void pruv_fill_v2(void *p, int64_t len, int64_t value, int64_t size);
void pruv_free_v2(void *data, int64_t len, int64_t size, int64_t align);
_Noreturn void pruv_panic_elem(int64_t v, const char *range);
_Noreturn void pruv_panic_repr(int64_t v, const char *what);
void pruv_check_bool(const uint8_t *data, int64_t len);
_Noreturn void pruv_panic_slice(const char *what, int64_t lo, int64_t hi, int64_t len);
_Noreturn void pruv_panic_utf8(int64_t len);
int32_t pruv_str_boundary(const uint8_t *data, int64_t len, int64_t i);
void *pruv_substr(const uint8_t *data, int64_t len, int64_t lo, int64_t hi);
void pruv_check_utf8(const uint8_t *data, int64_t len);
void pruv_runtime_nodes_v1(void);
void *pruv_node_alloc_v1(int64_t size, int64_t align);
void *pruv_node_realloc_v1(void *ptr, int64_t old_size, int64_t new_size, int64_t align);
void pruv_node_free_v1(void *ptr, int64_t size, int64_t align);

#ifdef PRUV_RUST_ALLOCATOR
extern int64_t *pruv_host_alloc(int64_t len);
extern void pruv_host_free(int64_t *data, int64_t len);
extern int64_t *pruv_host_alloc_zeroed(int64_t len);
extern void pruv_host_flush(void);
void pruv_runtime_rust_allocator_v1(void) {}
extern void *pruv_host_alloc_v2(int64_t len, int64_t size, int64_t align);
extern void *pruv_host_alloc_zeroed_v2(int64_t len, int64_t size, int64_t align);
extern void pruv_host_free_v2(void *data, int64_t len, int64_t size, int64_t align);
extern void *pruv_host_realloc_v2(void *data, int64_t len, int64_t m, int64_t size, int64_t align);
void pruv_runtime_rust_allocator_v2(void) {}
#define PRUV_HOST_FLUSH() pruv_host_flush()
#else
#define PRUV_HOST_FLUSH() ((void)0)
#endif

/* R-6e-10d: the LLVM string and native Vec stop (pruv_string_stop in the generated IR) flushes host
 * output here first, as every panic below does, then writes its own message with write(2). */
void pruv_stop_flush_v1(void) {
    PRUV_HOST_FLUSH();
    fflush(NULL);
}

_Noreturn void pruv_panic_oob(int64_t i, int64_t len) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fprintf(stderr, "pruv: index out of bounds: %" PRId64 " (len %" PRId64 ")\n", i, len);
    exit(101);
}

_Noreturn void pruv_panic_arith(const char *detail) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fprintf(stderr, "pruv: arithmetic error: %s\n", detail);
    exit(101);
}

_Noreturn void pruv_panic_requires(const char *fn, const char *expr) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fprintf(stderr, "pruv: requires violated: %s: %s\n", fn, expr);
    exit(101);
}

/* Native vectors use the same bounds failure messages as G6 vec_get. */
_Noreturn void pruv_panic_vec_get_v1(int64_t checked) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fputs(checked ? "pruv: foreign requires violated: vec_get: 0 <= i && i < len(v)\n"
                  : "pruv: invalid representation: index\n", stderr);
    exit(101);
}

_Noreturn void pruv_panic_vec_push_v1(int64_t budget_exceeded) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fputs(budget_exceeded ? "pruv: foreign contract undefined: vec_push: budget\n"
                         : "pruv: foreign requires violated: vec_push: len(v) < 2^40\n", stderr);
    exit(101);
}

_Noreturn void pruv_panic_undefined(const char *detail) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fprintf(stderr, "pruv: requires undefined: %s\n", detail);
    exit(101);
}

_Noreturn void pruv_panic_elem(int64_t v, const char *range) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fprintf(stderr, "pruv: element out of range: %" PRId64 " (%s)\n", v, range);
    exit(101);
}

/* G2 */
_Noreturn void pruv_panic_repr(int64_t v, const char *what) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fprintf(stderr, "pruv: invalid representation: %" PRId64 " (%s)\n", v, what);
    exit(101);
}

_Noreturn void pruv_panic_slice(const char *what, int64_t lo, int64_t hi, int64_t len) {
    PRUV_HOST_FLUSH();
    fflush(stdout);
    fprintf(stderr, "pruv: %s: %" PRId64 "..%" PRId64 " (len %" PRId64 ")\n", what, lo, hi, len);
    exit(101);
}

#ifdef PRUV_COUNT_ALLOCS
static long long pruv_n_allocs = 0;
static long long pruv_n_frees = 0;
static void pruv_report_balance(void) {
    fprintf(stderr, "pruv-alloc-balance: %lld %lld\n", pruv_n_allocs, pruv_n_frees);
}
/* registered at load time so the line is printed even with zero allocations */
__attribute__((constructor)) static void pruv_register_balance(void) {
    atexit(pruv_report_balance);
}
#endif

const int64_t pruv_owned_abi_version = PRUV_OWNED_ABI_V1;

static void owned_layout(int64_t size, int64_t align) {
    if (size < 1 || align < 1 || align > 16 || (align & (align - 1)) || size % align)
        pruv_panic_arith("invalid element layout");
}

static void owned_capacity(int64_t cap) {
    if (cap < 0 || cap > (INT64_C(1) << 40))
        pruv_panic_repr(cap, "cap of owned buffer");
}

static void owned_bytes(int64_t cap, int64_t size) {
    if (cap > INT64_MAX / size)
        pruv_panic_repr(cap, "byte size of owned buffer");
}

void *pruv_owned_alloc_v1(int64_t cap, int64_t size, int64_t align) {
    owned_layout(size, align);
    owned_capacity(cap);
    owned_bytes(cap, size);
    if (!cap) return NULL;
#ifdef PRUV_RUST_ALLOCATOR
    void *p = pruv_host_alloc_v2(cap, size, align);
#else
    void *p = malloc((size_t)(cap * size));
#endif
    if (!p) pruv_panic_arith("allocation failed");
#ifdef PRUV_COUNT_ALLOCS
    __atomic_fetch_add(&pruv_n_allocs, 1, __ATOMIC_RELAXED);
#endif
    return p;
}

void pruv_owned_free_v1(void *data, int64_t cap, int64_t size, int64_t align) {
    if (!data && !cap) return;
#ifdef PRUV_RUST_ALLOCATOR
    pruv_host_free_v2(data, cap, size, align);
#else
    (void)size;
    (void)align;
    free(data);
#endif
#ifdef PRUV_COUNT_ALLOCS
    __atomic_fetch_add(&pruv_n_frees, 1, __ATOMIC_RELAXED);
#endif
}

void pruv_owned_check_v1(const pruv_owned_v1 *d, int64_t size, int64_t align) {
    owned_layout(size, align);
    if (d->len < 0) pruv_panic_repr(d->len, "len of owned buffer");
    owned_capacity(d->cap);
    if (d->len > d->cap) pruv_panic_repr(d->len, "len of owned buffer");
    owned_bytes(d->cap, size);
    if ((!d->cap && d->data) || (d->cap && !d->data) || (uintptr_t)d->data % align)
        pruv_panic_repr((int64_t)(intptr_t)d->data, "data of owned buffer");
}

/* nested String / [u8] buffers of the owned Vec<record> inputs of one tuple entry. A stream is one
 * String / [u8] field of one record vector: field0 is the address of that field in element 0, element i is at
 * field0 + i * stride, its data / cap words are at +0 / +16 (the { data, len, cap } layout). Returns 1 when a
 * buffer of one component overlaps a buffer of a different component of which at least one is taken, or when such a
 * pair involves an invalid buffer (negative capacity, or an address range that wraps) - the exact set of inputs
 * the old per-pair @pruv_overlap loops rejected. A component's bounding range rules most inputs out in one linear
 * pass; only intersecting ranges sort the (start, end) pairs and sweep them once (O(N log N)). */
typedef struct { const unsigned char *field0; int64_t n, stride, comp, take; } pruv_nested_stream_v1;
typedef struct { uint64_t start, end; int64_t comp; } pruv_nested_iv;

static int pruv_nested_cmp(const void *a, const void *b) {
    uint64_t x = ((const pruv_nested_iv *)a)->start, y = ((const pruv_nested_iv *)b)->start;
    return x < y ? -1 : x > y;
}

int pruv_nested_overlap_v1(const pruv_nested_stream_v1 *s, int64_t k) {
    int64_t nc = 0, total = 0;
    for (int64_t t = 0; t < k; t++) {
        if (s[t].comp < 0) return 1;
        if (s[t].comp >= nc) nc = s[t].comp + 1;
    }
    /* per-component state; components are the owned Vec<record> inputs of one entry (a handful) */
    uint64_t lo_stack[64] = {0}, hi_stack[64] = {0}, maxend_stack[64] = {0};
    int has_stack[64] = {0}, bad_stack[64] = {0}, take_stack[64] = {0};
    uint64_t *lo = lo_stack, *hi = hi_stack, *maxend = maxend_stack;
    int *has = has_stack, *bad = bad_stack, *take = take_stack;
    void *heap = 0;
    if (nc > 64) {
        size_t n = (size_t)nc;
        heap = calloc(n, 3 * sizeof(uint64_t) + 3 * sizeof(int));
        if (!heap) pruv_panic_arith("allocation failed");
        lo = (uint64_t *)heap; hi = lo + n; maxend = hi + n;
        has = (int *)(maxend + n); bad = has + n; take = bad + n;
    }
    int result = 0;
    for (int64_t t = 0; t < k; t++) {
        int64_t c = s[t].comp;
        take[c] = take[c] || s[t].take != 0;
        if (s[t].n <= 0) continue;
        has[c] = 1;
        total += s[t].n;
        for (int64_t i = 0; i < s[t].n; i++) {
            const unsigned char *e = s[t].field0 + i * s[t].stride;
            uintptr_t d; int64_t cap;
            memcpy(&d, e, sizeof d);
            memcpy(&cap, e + 16, sizeof cap);
            if (cap < 0 || (uint64_t)cap > UINTPTR_MAX - (uint64_t)d) { bad[c] = 1; continue; }
            if (cap == 0) continue;
            uint64_t a = (uint64_t)d, b = a + (uint64_t)cap;
            if (!lo[c] && !hi[c]) { lo[c] = a; hi[c] = b; continue; }
            if (a < lo[c]) lo[c] = a;
            if (b > hi[c]) hi[c] = b;
        }
    }
    int need = 0;
    for (int64_t c = 0; c < nc; c++) for (int64_t d = c + 1; d < nc; d++) {
        if (!(take[c] || take[d]) || !has[c] || !has[d]) continue;
        if (bad[c] || bad[d]) { result = 1; goto out; }
        if (hi[c] && hi[d] && lo[c] < hi[d] && lo[d] < hi[c]) need = 1;
    }
    if (!need) goto out;
    pruv_nested_iv *iv = (pruv_nested_iv *)malloc((size_t)total * sizeof *iv);
    if (!iv) pruv_panic_arith("allocation failed");
    int64_t m = 0;
    for (int64_t t = 0; t < k; t++) for (int64_t i = 0; i < s[t].n; i++) {
        const unsigned char *e = s[t].field0 + i * s[t].stride;
        uintptr_t d; int64_t cap;
        memcpy(&d, e, sizeof d);
        memcpy(&cap, e + 16, sizeof cap);
        if (cap <= 0) continue;
        iv[m].start = (uint64_t)d; iv[m].end = (uint64_t)d + (uint64_t)cap; iv[m].comp = s[t].comp; m++;
    }
    qsort(iv, (size_t)m, sizeof *iv, pruv_nested_cmp);
    int hit = 0;
    for (int64_t i = 0; i < m && !hit; i++) {
        int64_t c = iv[i].comp;
        for (int64_t d = 0; d < nc; d++)
            if (d != c && (take[c] || take[d]) && maxend[d] > iv[i].start) { hit = 1; break; }
        if (iv[i].end > maxend[c]) maxend[c] = iv[i].end;
    }
    free(iv);
    result = hit;
out:
    free(heap);
    return result;
}

/* allocation overlap check of a record entry (R-6p-21). The entry walks its validated descriptor tree once
 * and pushes every owned region (kind 0) and every inout region (kind 1) here; pruv_region_check_v1 sorts the
 * regions by start once and sweeps them (O(N log N)), then frees the list. It rejects exactly what the old
 * all-pairs @pruv_overlap replay rejected: two owned regions that overlap, an owned region that overlaps an inout
 * region, or a region with a negative / wrapping extent that has a partner (inout regions are not compared with
 * each other here; the flat inout checks cover them). A region of zero bytes never overlaps. ctx is
 * { v, n, cap, bad_owned, bad_inout } (five zeroed words). */
typedef struct { uint64_t start, end; int64_t kind; } pruv_region_iv;
typedef struct { pruv_region_iv *v; int64_t n, cap, bad_owned, bad_inout; } pruv_region_ctx;

void pruv_region_push_v1(pruv_region_ctx *c, const void *p, int64_t cap, int64_t size, int64_t kind) {
    uint64_t start = (uint64_t)(uintptr_t)p;
    uint64_t bytes = (uint64_t)cap * (uint64_t)size;
    if (cap < 0 || size < 0 || (size && (uint64_t)cap > UINT64_MAX / (uint64_t)size)
            || bytes > UINTPTR_MAX - start) { if (kind) c->bad_inout++; else c->bad_owned++; return; }
    if (c->n == c->cap) {
        int64_t cap2 = c->cap ? c->cap * 2 : 64;
        pruv_region_iv *v = (pruv_region_iv *)realloc(c->v, (size_t)cap2 * sizeof *v);
        if (!v) pruv_panic_arith("allocation failed");
        c->v = v; c->cap = cap2;
    }
    c->v[c->n].start = start; c->v[c->n].end = start + bytes; c->v[c->n].kind = kind;
    c->n++;
}

static int pruv_region_cmp(const void *a, const void *b) {
    uint64_t x = ((const pruv_region_iv *)a)->start, y = ((const pruv_region_iv *)b)->start;
    return x < y ? -1 : x > y;
}

int pruv_region_check_v1(pruv_region_ctx *c) {
    int64_t n = c->n, owned = 0;
    pruv_region_iv *v = c->v;
    for (int64_t i = 0; i < n; i++) owned += v[i].kind == 0;
    int64_t total_owned = owned + c->bad_owned, total_inout = n - owned + c->bad_inout;
    /* an invalid region rejects when it has a partner: another region (owned side) or an owned region (inout side) */
    int hit = (c->bad_owned && total_owned + total_inout >= 2) || (c->bad_inout && total_owned >= 1);
    if (!hit && n > 1) {
        int sorted = 1;
        for (int64_t i = 1; i < n; i++) if (v[i].start < v[i - 1].start) { sorted = 0; break; }
        if (!sorted) qsort(v, (size_t)n, sizeof *v, pruv_region_cmp);
        uint64_t maxown = 0, maxio = 0;
        for (int64_t i = 0; i < n && !hit; i++) {
            if (v[i].end == v[i].start) continue;
            if (v[i].kind == 0) {
                if (maxown > v[i].start || maxio > v[i].start) hit = 1;
                if (v[i].end > maxown) maxown = v[i].end;
            } else {
                if (maxown > v[i].start) hit = 1;
                if (v[i].end > maxio) maxio = v[i].end;
            }
        }
    }
    free(v);
    c->v = 0; c->n = c->cap = c->bad_owned = c->bad_inout = 0;
    return hit;
}

static int64_t *pruv_raw_alloc(int64_t len, int zeroed) {
    /* len > 0 here */
    if ((uint64_t)len > (uint64_t)INT64_MAX / 8u) pruv_panic_arith("allocation failed");
#ifdef PRUV_RUST_ALLOCATOR
    int64_t *p = zeroed ? pruv_host_alloc_zeroed(len) : pruv_host_alloc(len);
#else
    int64_t *p = zeroed ? (int64_t *)calloc((size_t)len, 8u)
                        : (int64_t *)malloc((size_t)len * 8u);
#endif
    if (!p) pruv_panic_arith("allocation failed");
#ifdef PRUV_COUNT_ALLOCS
    __atomic_fetch_add(&pruv_n_allocs, 1, __ATOMIC_RELAXED);
#endif
    return p;
}

/* A small per-thread cache of freed blocks. pruv_free / pruv_free_v2 park a block of at most
 * PRUV_FC_MAX_BYTES bytes here (up to PRUV_FC_SLOTS per 8-byte size class, PRUV_FC_BUDGET bytes per thread)
 * instead of releasing it, and pruv_raw_alloc_v3 / pruv_raw_alloc_zeroed_v3 hand back a parked block with the
 * same byte count and alignment (zeroed for the _zeroed entry). A block keeps the layout it was allocated with,
 * so a reused block may still be adopted by Rust (Vec::from_raw_parts) or freed by the host with that layout.
 * Under -DPRUV_COUNT_ALLOCS a reuse counts as an allocation and a parked free as a free, so the balance line
 * is unchanged. A `par` / `par for` worker releases its cache before it ends (pruv_thread_release_v1); a host
 * thread that ends keeps its parked blocks (at most PRUV_FC_BUDGET bytes per thread). */
#define PRUV_FC_MAX_BYTES 1024
#define PRUV_FC_SLOTS 4
#define PRUV_FC_BUDGET 65536
typedef struct {
    void *p[PRUV_FC_SLOTS];
    uint32_t bytes[PRUV_FC_SLOTS];
    uint32_t align[PRUV_FC_SLOTS];
    int n;
} pruv_fc_class;
static _Thread_local pruv_fc_class pruv_fc[PRUV_FC_MAX_BYTES / 8];
static _Thread_local uint64_t pruv_fc_parked;

static inline void *pruv_fc_take(uint64_t bytes, int64_t align) {
    if (bytes == 0 || bytes > PRUV_FC_MAX_BYTES) return NULL;
    pruv_fc_class *c = &pruv_fc[(bytes - 1) >> 3];
    for (int i = c->n - 1; i >= 0; i--) {
        if (c->bytes[i] == (uint32_t)bytes && c->align[i] == (uint32_t)align) {
            void *p = c->p[i];
            c->n--;
            c->p[i] = c->p[c->n];
            c->bytes[i] = c->bytes[c->n];
            c->align[i] = c->align[c->n];
            pruv_fc_parked -= bytes;
#ifdef PRUV_COUNT_ALLOCS
            __atomic_fetch_add(&pruv_n_allocs, 1, __ATOMIC_RELAXED);
#endif
            return p;
        }
    }
    return NULL;
}

/* returns 1 if the block was parked (the caller must not release it) */
static inline int pruv_fc_park(void *p, uint64_t bytes, int64_t align) {
    if (bytes == 0 || bytes > PRUV_FC_MAX_BYTES || pruv_fc_parked + bytes > PRUV_FC_BUDGET) return 0;
    pruv_fc_class *c = &pruv_fc[(bytes - 1) >> 3];
    if (c->n >= PRUV_FC_SLOTS) return 0;
    c->p[c->n] = p;
    c->bytes[c->n] = (uint32_t)bytes;
    c->align[c->n] = (uint32_t)align;
    c->n++;
    pruv_fc_parked += bytes;
    return 1;
}

/* Releases what this thread parked; those blocks are already counted as freed. */
void pruv_thread_release_v1(void) {
    for (int k = 0; k < PRUV_FC_MAX_BYTES / 8; k++) {
        pruv_fc_class *c = &pruv_fc[k];
        while (c->n > 0) {
            c->n--;
#ifdef PRUV_RUST_ALLOCATOR
            pruv_host_free_v2(c->p[c->n], 1, c->bytes[c->n], c->align[c->n]);
#else
            free(c->p[c->n]);
#endif
        }
    }
    pruv_fc_parked = 0;
}

int64_t *pruv_alloc(int64_t len, int64_t value) {
    if (len <= 0) return NULL;
    if (value == 0) return pruv_raw_alloc(len, 1);
    int64_t *p = pruv_raw_alloc(len, 0);
    for (int64_t k = 0; k < len; k++) p[k] = value;
    return p;
}

int64_t *pruv_copy(const int64_t *src, int64_t len) {
    if (len <= 0) return NULL;
    int64_t *p = pruv_raw_alloc(len, 0);
    memcpy(p, src, (size_t)len * 8u);
    return p;
}

void pruv_free(int64_t *data, int64_t len) {
#ifdef PRUV_COUNT_ALLOCS
    if (data) __atomic_fetch_add(&pruv_n_frees, 1, __ATOMIC_RELAXED);
#endif
    if (!data || len <= 0) return;
    if ((uint64_t)len <= PRUV_FC_MAX_BYTES && pruv_fc_park(data, (uint64_t)len * 8u, 8)) return;
#ifdef PRUV_RUST_ALLOCATOR
    pruv_host_free(data, len);
#else
    (void)len;
    free(data);
#endif
}

#define PRUV_MAX_LEN ((uint64_t)1 << 40)

static int pruv_layout_ok(int64_t size, int64_t align) {
    return (size == 1 && align == 1) || (size == 2 && align == 2) || (size == 4 && align == 4) || (size == 8 && align == 8);
}

/* The allocator call shared by pruv_raw_alloc_v2 and the _v3 entry points: len > 0, len <= PRUV_MAX_LEN and
 * (size, align) is a valid layout here; never returns NULL. On a 64-bit target len * size cannot overflow, so the
 * SIZE_MAX check is compiled only for narrower targets. */
static inline void *pruv_sys_alloc_v2(int64_t len, int64_t size, int64_t align, int zeroed) {
#if SIZE_MAX < UINT64_MAX
    if ((uint64_t)len > (uint64_t)SIZE_MAX / (uint64_t)size) pruv_panic_arith("allocation failed");
#endif
#ifdef PRUV_RUST_ALLOCATOR
    /* the host helpers call handle_alloc_error instead of returning NULL */
    void *p = zeroed ? pruv_host_alloc_zeroed_v2(len, size, align) : pruv_host_alloc_v2(len, size, align);
#else
    (void)align;
    void *p = zeroed ? calloc((size_t)len, (size_t)size) : malloc((size_t)len * (size_t)size);
    if (!p) pruv_panic_arith("allocation failed");
#endif
#ifdef PRUV_COUNT_ALLOCS
    __atomic_fetch_add(&pruv_n_allocs, 1, __ATOMIC_RELAXED);
#endif
    return p;
}

static void *pruv_raw_alloc_v2(int64_t len, int64_t size, int64_t align, int zeroed) {
    /* len > 0 here; every check comes before the multiplication */
    if (!pruv_layout_ok(size, align)) pruv_panic_arith("invalid element layout");
    if ((uint64_t)len > PRUV_MAX_LEN) pruv_panic_arith("allocation failed");
    return pruv_sys_alloc_v2(len, size, align, zeroed);
}

/* The allocator entry points of the module's inline pruv_alloc / pruv_copy / pruv_alloc_u8 / pruv_copy_v2
 * (llvmgen DECLS). The caller has already returned NULL for len <= 0 and panicked for a len above the runtime's
 * bound (INT64_MAX / 8 for 8-byte elements, PRUV_MAX_LEN otherwise), and passes a constant valid layout. */
void *pruv_raw_alloc_v3(int64_t len, int64_t size, int64_t align) {
    if ((uint64_t)len <= PRUV_FC_MAX_BYTES) {
        void *c = pruv_fc_take((uint64_t)len * (uint64_t)size, align);
        if (c) return c;
    }
    return pruv_sys_alloc_v2(len, size, align, 0);
}

void *pruv_raw_alloc_zeroed_v3(int64_t len, int64_t size, int64_t align) {
    if ((uint64_t)len <= PRUV_FC_MAX_BYTES) {
        void *c = pruv_fc_take((uint64_t)len * (uint64_t)size, align);
        if (c) return memset(c, 0, (size_t)len * (size_t)size);
    }
    return pruv_sys_alloc_v2(len, size, align, 1);
}

void *pruv_alloc_u8(int64_t len, int64_t value) {
    /* value is already in 0..=255: proved (proof mode) or checked by the caller (safe mode) */
    if (len <= 0) return NULL;
    if (value == 0) return pruv_raw_alloc_v2(len, 1, 1, 1);
    uint8_t *p = (uint8_t *)pruv_raw_alloc_v2(len, 1, 1, 0);
    memset(p, (int)(uint8_t)value, (size_t)len);
    return p;
}

/* Verified refined i64 values; fill with their low storage-width bits. */
void *pruv_alloc_narrow(int64_t len, int64_t value, int64_t size, int64_t align) {
    if (size != 1 && size != 2 && size != 4) pruv_panic_arith("invalid element layout");
    if (len <= 0) return NULL;
    void *p = pruv_raw_alloc_v2(len, size, align, value == 0);
    if (value == 0) return p;
    if (size == 1) memset(p, (int)(uint8_t)value, (size_t)len);
    else if (size == 2) {
        for (int64_t i = 0; i < len; i++) ((uint16_t *)p)[i] = (uint16_t)value;
    } else {
        for (int64_t i = 0; i < len; i++) ((uint32_t *)p)[i] = (uint32_t)value;
    }
    return p;
}

/* fill a stack array of len elements of `size` bytes (1, 2, 4 or 8) with the low `size` bytes of value.
 * No allocation, so it is never counted by pruv-alloc-balance. */
void pruv_fill_v2(void *p, int64_t len, int64_t value, int64_t size) {
    if (size != 1 && size != 2 && size != 4 && size != 8) pruv_panic_arith("invalid element layout");
    if (len <= 0) return;
    if (size == 1) memset(p, (int)(uint8_t)value, (size_t)len);
    else if (size == 2) {
        for (int64_t i = 0; i < len; i++) ((uint16_t *)p)[i] = (uint16_t)value;
    } else if (size == 4) {
        for (int64_t i = 0; i < len; i++) ((uint32_t *)p)[i] = (uint32_t)value;
    } else {
        for (int64_t i = 0; i < len; i++) ((int64_t *)p)[i] = value;
    }
}

void *pruv_copy_v2(const void *src, int64_t len, int64_t size, int64_t align) {
    if (len <= 0) return NULL;
    void *p = pruv_raw_alloc_v2(len, size, align, 0);
    memcpy(p, src, (size_t)len * (size_t)size);
    return p;
}

void pruv_free_v2(void *data, int64_t len, int64_t size, int64_t align) {
#ifdef PRUV_COUNT_ALLOCS
    if (data) __atomic_fetch_add(&pruv_n_frees, 1, __ATOMIC_RELAXED);
#endif
    if (!data || len <= 0) return;
    if ((uint64_t)len <= PRUV_FC_MAX_BYTES && (uint64_t)size <= 8 && pruv_fc_park(data, (uint64_t)len * (uint64_t)size, align)) return;
#ifdef PRUV_RUST_ALLOCATOR
    pruv_host_free_v2(data, len, size, align);
#else
    (void)len;
    (void)size;
    (void)align;
    free(data);
#endif
}

/* normalizes a block to m elements. In the LLVM backend the module keeps the allocated
 * element count (cap) next to the len. Callers: a moved `truncate(x, m)` calls
 * pruv_shrink_v2(data, cap, nc, size, align) with nc = m when more than half of the cap is unused and nc = cap
 * otherwise (kept as is); the external ABI wrappers call it as pruv_shrink_v2(data, cap, len, size, align)
 * before handing the buffer to the host, which frees with the exact length. Here `len` is the allocated
 * element count (cap). Returns a block of
 * m elements holding the first m elements of data (layout size/align), so the later pruv_free_v2 /
 * pruv_free with length m uses the block's real layout. m == len keeps data; m == 0 frees it and returns NULL.
 * Default mode: realloc; a failed shrinking realloc is pruv_panic_arith("allocation failed") (the LLVM
 * truncate move records m as the new cap, so the block must really have m elements). -DPRUV_RUST_ALLOCATOR: the host
 * helper pruv_host_realloc_v2 (std::alloc::realloc with the block's own layout). */
void *pruv_shrink_v2(void *data, int64_t len, int64_t m, int64_t size, int64_t align) {
    if (!data || m >= len) return data;
    if (m <= 0) {
        pruv_free_v2(data, len, size, align);
        return NULL;
    }
#ifdef PRUV_RUST_ALLOCATOR
    return pruv_host_realloc_v2(data, len, m, size, align);
#else
    (void)align;
    void *p = realloc(data, (size_t)m * (size_t)size);
    if (!p) pruv_panic_arith("allocation failed");
    return p;
#endif
}

/* Grows an array block in place without initializing the new capacity. The module passes the block (data), its
 * allocated element count (cap), the new capacity n and the element layout (size, align). Callers ensure
 * n > cap, n >= 1 and a valid layout. Resize uses n <= PRUV_MAX_LEN. Reserve and push use capacities of up to
 * 2 * PRUV_MAX_LEN without increasing the logical length past PRUV_MAX_LEN. A NULL block or cap <= 0
 * (an empty array) is a plain pruv_raw_alloc_v3. Otherwise the block is realloc'ed and the old block is gone, so the
 * old and new blocks are never live together. A block that came from the per-thread free cache keeps its exact
 * byte layout (cap * size bytes, align), so realloc with cap is correct for it too. Under -DPRUV_COUNT_ALLOCS a
 * realloc of a non-NULL block is neither an allocation nor a free, so the balance line is unchanged.
 * Default mode: realloc (NULL is an allocation failure). -DPRUV_RUST_ALLOCATOR: the host helper
 * pruv_host_realloc_v2 (std::alloc::realloc with the block's own layout cap * size / align). */
void *pruv_regrow_v2(void *data, int64_t cap, int64_t n, int64_t size, int64_t align) {
    if (!data || cap <= 0) return pruv_raw_alloc_v3(n, size, align);
#ifdef PRUV_RUST_ALLOCATOR
    return pruv_host_realloc_v2(data, cap, n, size, align);
#else
    (void)align;
    void *p = realloc(data, (size_t)n * (size_t)size);
    if (!p) pruv_panic_arith("allocation failed");
    return p;
#endif
}

/* G9: node allocator (recursive-type nodes), see the header comment */
void pruv_runtime_nodes_v1(void) {}

static int pruv_node_layout_ok(int64_t size, int64_t align) {
    if (size < 0 || align <= 0 || align > 16 || (align & (align - 1)) != 0) return 0;
    if ((uint64_t)size > (uint64_t)INT64_MAX - (uint64_t)align) return 0; /* size + padding must not overflow */
    if ((uint64_t)size > (uint64_t)SIZE_MAX) return 0;
    return 1;
}

void *pruv_node_alloc_v1(int64_t size, int64_t align) {
    if (!pruv_node_layout_ok(size, align)) pruv_panic_arith("allocation failed");
    int64_t bytes = size > 0 ? size : 1; /* a zero-sized node still gets one byte */
#ifdef PRUV_RUST_ALLOCATOR
    void *p = pruv_host_alloc_zeroed_v2(1, bytes, align);
#else
    void *p = calloc(1, (size_t)bytes);
#endif
    if (!p) pruv_panic_arith("allocation failed");
#ifdef PRUV_COUNT_ALLOCS
    __atomic_fetch_add(&pruv_n_allocs, 1, __ATOMIC_RELAXED);
#endif
    return p;
}

void *pruv_node_realloc_v1(void *ptr, int64_t old_size, int64_t new_size, int64_t align) {
    if (!pruv_node_layout_ok(new_size, align)) pruv_panic_arith("allocation failed");
    int64_t bytes = new_size > 0 ? new_size : 1;
    if (!ptr) return pruv_sys_alloc_v2(1, bytes, align, 0);
    if (!pruv_node_layout_ok(old_size, align)) pruv_panic_arith("allocation failed");
    /* a zero-sized block still holds one byte (pruv_node_alloc_v1), so it is resized, not replaced */
    int64_t old_bytes = old_size > 0 ? old_size : 1;
#ifdef PRUV_RUST_ALLOCATOR
    /* The host API multiplies each count by a common size. Count bytes so both
     * layouts match node alloc/free even when the new size is not a multiple. */
    void *p = pruv_host_realloc_v2(ptr, old_bytes, bytes, 1, align);
#else
    void *p = realloc(ptr, (size_t)bytes);
#endif
    if (!p) pruv_panic_arith("allocation failed");
    return p;
}

void pruv_node_free_v1(void *ptr, int64_t size, int64_t align) {
#ifdef PRUV_COUNT_ALLOCS
    if (ptr) __atomic_fetch_add(&pruv_n_frees, 1, __ATOMIC_RELAXED);
#endif
    if (!ptr) return;
#ifdef PRUV_RUST_ALLOCATOR
    pruv_host_free_v2(ptr, 1, size > 0 ? size : 1, align);
#else
    (void)size;
    (void)align;
    free(ptr);
#endif
}

/* G2 */
void pruv_check_bool(const uint8_t *data, int64_t len) {
    if (data == NULL || len <= 0)
        return;
    for (int64_t k = 0; k < len; k++)
        if (data[k] > 1)
            pruv_panic_repr((int64_t)data[k], "bool 0..=1");
}

_Noreturn void pruv_panic_utf8(int64_t len) {
    fprintf(stderr, "pruv: invalid UTF-8 (len %" PRId64 ")\n", len);
    exit(101);
}

int32_t pruv_str_boundary(const uint8_t *data, int64_t len, int64_t i) {
    if (i == 0 || i == len)
        return 1;
    if (i < 0 || i > len)
        return 0;
    return (data[i] & 0xC0) != 0x80;
}

void *pruv_substr(const uint8_t *data, int64_t len, int64_t lo, int64_t hi) {
    if (!(lo >= 0 && lo <= hi && hi <= len))
        pruv_panic_slice("string slice out of bounds", lo, hi, len);
    if (!(pruv_str_boundary(data, len, lo) && pruv_str_boundary(data, len, hi)))
        pruv_panic_slice("UTF-8 boundary error", lo, hi, len);
    if (hi == lo)
        return NULL;
    return pruv_copy_v2(data + lo, hi - lo, 1, 1);
}

void pruv_check_utf8(const uint8_t *data, int64_t len) {
    if (len < 0)
        pruv_panic_repr(len, "str length");
    if (len == 0)
        return;
    if (data == NULL)
        pruv_panic_repr(len, "str NULL data");
    int64_t k = 0;
    while (k < len) {
        uint8_t b = data[k];
        int64_t need = 0;
        uint8_t lo = 0x80, hi = 0xBF;
        if (b < 0x80) {
            k++;
            continue;
        } else if (b >= 0xC2 && b <= 0xDF) {
            need = 1;
        } else if (b == 0xE0) {
            need = 2;
            lo = 0xA0;
        } else if ((b >= 0xE1 && b <= 0xEC) || b == 0xEE || b == 0xEF) {
            need = 2;
        } else if (b == 0xED) {
            need = 2;
            hi = 0x9F;
        } else if (b == 0xF0) {
            need = 3;
            lo = 0x90;
        } else if (b >= 0xF1 && b <= 0xF3) {
            need = 3;
        } else if (b == 0xF4) {
            need = 3;
            hi = 0x8F;
        } else {
            pruv_panic_repr(k, "str UTF-8, byte offset");
        }
        if (len - k <= need)
            pruv_panic_repr(k, "str UTF-8, byte offset");
        if (data[k + 1] < lo || data[k + 1] > hi)
            pruv_panic_repr(k, "str UTF-8, byte offset");
        for (int64_t j = 2; j <= need; j++)
            if ((data[k + j] & 0xC0) != 0x80)
                pruv_panic_repr(k, "str UTF-8, byte offset");
        k += need + 1;
    }
}

void pruv_print_i64(int64_t v) {
    printf("%" PRId64 "\n", v);
    fflush(stdout);
}

/* pruvc-rs: u64/usize values travel as i64 bits in IR; print them unsigned */
void pruv_print_u64(int64_t v) {
    printf("%" PRIu64 "\n", (uint64_t)v);
    fflush(stdout);
}

void pruv_print_bool(int64_t v) {
    fputs(v ? "true\n" : "false\n", stdout);
    fflush(stdout);
}
