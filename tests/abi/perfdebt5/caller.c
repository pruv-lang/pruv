/* PERFDEBT-5 staged raw C caller for growclamp.pruv and entrychk.pruv (Linux x86-64: the huge reserve is backed by
 * an MAP_NORESERVE mapping, so no memory is touched beyond the first element). */
#include "growclamp.h"
#include "entrychk.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>

void pruv_abi_rec_reserve(pruv_owned_v1 *out);
void pruv_abi_str_reserve(pruv_owned_v1 *out);
int64_t pruv_abi_rec_count(pruv_owned_v1 *v);
int64_t pruv_abi_str_count(pruv_owned_v1 *v);
int64_t pruv_abi_rows(pruv_owned_v1 *v);
int64_t pruv_abi_name_len(pruv_element_Named *r);
int64_t pruv_abi_got_len(pruv_element_Got *g);
int64_t pruv_abi_text_len(pruv_owned_v1 *s);
int64_t pruv_abi_two_takes(pruv_owned_v1 *a, pruv_owned_v1 *b);
void pruv_abi_tagged(pruv_owned_v1 *out);
int64_t pruv_abi_tag_count(pruv_owned_v1 *v);

/* runtime.c is compiled with -Dpruv_node_realloc_v1=perfdebt5_real_realloc_v1 */
void *perfdebt5_real_realloc_v1(void *p, int64_t old_size, int64_t new_size, int64_t align);
void *pruv_node_realloc_v1(void *p, int64_t old_size, int64_t new_size, int64_t align) {
    if (new_size < (INT64_C(1) << 32)) return perfdebt5_real_realloc_v1(p, old_size, new_size, align);
    void *q = mmap(NULL, (size_t)new_size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (q == MAP_FAILED) { fprintf(stderr, "perfdebt5: mmap %lld failed\n", (long long)new_size); exit(3); }
    if (p) memcpy(q, p, (size_t)old_size); /* old blocks here are one element; the small block is leaked */
    return q;
}

/* and with -Dpruv_regrow_v2=perfdebt5_real_regrow_v2 ([u8] blocks) */
void *perfdebt5_real_regrow_v2(void *data, int64_t cap, int64_t n, int64_t size, int64_t align);
void *pruv_regrow_v2(void *data, int64_t cap, int64_t n, int64_t size, int64_t align) {
    if (n * size < (INT64_C(1) << 32)) return perfdebt5_real_regrow_v2(data, cap, n, size, align);
    return pruv_node_realloc_v1(data, data ? cap * size : 0, n * size, align);
}

static pruv_owned_v1 text(const char *s, int64_t n) {
    pruv_owned_v1 d = {pruv_owned_alloc_v1(n, 1, 1), n, n};
    if (n) memcpy(d.data, s, (size_t)n);
    return d;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    const char *m = argv[1];
    static int64_t rows[4] __attribute__((aligned(16)));
    if (!strcmp(m, "rec_reserve") || !strcmp(m, "str_reserve")) {
        int rec = m[0] == 'r';
        pruv_owned_v1 v;
        if (rec) pruv_abi_rec_reserve(&v); else pruv_abi_str_reserve(&v);
        printf("cap %lld\n", (long long)v.cap);
        fflush(stdout);
        printf("count %lld\n", (long long)(rec ? pruv_abi_rec_count(&v) : pruv_abi_str_count(&v)));
        return 0;
    }
    if (!strcmp(m, "bad_cap")) { pruv_owned_v1 v = {rows, 1, (INT64_C(1) << 40) + 1}; pruv_abi_rows(&v); return 1; }
    if (!strcmp(m, "bad_len")) { pruv_owned_v1 v = {rows, 3, 2}; pruv_abi_rows(&v); return 1; }
    if (!strcmp(m, "good_rows")) { pruv_owned_v1 v = {rows, 2, 2}; printf("%lld\n", (long long)pruv_abi_rows(&v)); return 0; }
    if (!strcmp(m, "bad_name")) { pruv_element_Named r = {text("\xff", 1), 1}; pruv_abi_name_len(&r); return 1; }
    if (!strcmp(m, "good_name")) { pruv_element_Named r = {text("ok", 2), 1}; printf("%lld\n", (long long)pruv_abi_name_len(&r)); return 0; }
    if (!strcmp(m, "bad_got")) { pruv_element_Got g = {{1, text("a\xc3", 2)}}; pruv_abi_got_len(&g); return 1; }
    if (!strcmp(m, "good_got")) { pruv_element_Got g = {{1, text("\xc3\xa9", 2)}}; printf("%lld\n", (long long)pruv_abi_got_len(&g)); return 0; }
    if (!strcmp(m, "bad_text")) { pruv_owned_v1 s = text("\xed\xa0\x80", 3); pruv_abi_text_len(&s); return 1; }
    if (!strcmp(m, "good_text")) { pruv_owned_v1 s = text("abc", 3); printf("%lld\n", (long long)pruv_abi_text_len(&s)); return 0; }
    if (!strcmp(m, "same_empty_slot")) {
        /* S3: one empty descriptor passed for both take slots; must stay correct once take slots are noalias */
        pruv_owned_v1 e = {0};
        printf("%lld\n", (long long)pruv_abi_two_takes(&e, &e));
        return 0;
    }
    if (!strcmp(m, "tagged")) {
        /* review R1: inner String cap of a Pruv-built Vec<Tag> */
        pruv_owned_v1 v;
        pruv_abi_tagged(&v);
        printf("outer %lld inner %lld\n", (long long)v.cap, (long long)((pruv_owned_v1 *)v.data)->cap);
        fflush(stdout);
        printf("count %lld\n", (long long)pruv_abi_tag_count(&v));
        return 0;
    }
    if (!strcmp(m, "same_buffer")) {
        pruv_owned_v1 a = text("x", 1), b = a;
        pruv_abi_two_takes(&a, &b);
        return 1;
    }
    return 2;
}
