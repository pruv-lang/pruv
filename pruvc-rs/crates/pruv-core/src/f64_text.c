// Reference implementation for f64_text.ll. libc runs in the C locale.
typedef __SIZE_TYPE__ size_t;
typedef unsigned long long u64;
typedef union { double value; u64 bits; } Binary64;
extern double strtod(const char *, char **);
extern int snprintf(char *, size_t, const char *, ...);
extern void *malloc(size_t);
extern void free(void *);
extern void pruv_panic_arith(const char *msg) __attribute__((noreturn));

static int pruv_f64_word(const char *s, size_t n, const char *word) {
    for (size_t i = 0; i < n; ++i)
        if ((s[i] | 32) != word[i]) return 0;
    return 1;
}

static size_t pruv_f64_digits(const char *s, size_t n, size_t i) {
    while (i < n && s[i] >= '0' && s[i] <= '9') ++i;
    return i;
}

_Bool pruv_f64_parse(const char *data, size_t len, double *out) {
    if (!len || len == (size_t)-1) return 0;
    size_t start = data[0] == '+' || data[0] == '-';
    size_t i = pruv_f64_digits(data, len, start);
    int any = i != start;
    if (i < len && data[i] == '.') {
        size_t frac = ++i;
        i = pruv_f64_digits(data, len, i);
        any |= i != frac;
    }
    if (any) {
        if (i < len && (data[i] | 32) == 'e') {
            ++i;
            if (i < len && (data[i] == '+' || data[i] == '-')) ++i;
            size_t exponent = i;
            i = pruv_f64_digits(data, len, i);
            if (i == exponent) return 0;
        }
        if (i != len) return 0;
    } else {
        const char *s = data + start;
        size_t n = len - start;
        if (!((n == 3 && (pruv_f64_word(s,n,"inf") || pruv_f64_word(s,n,"nan"))) ||
              (n == 8 && pruv_f64_word(s,n,"infinity")))) return 0;
    }
    char local[256];
    char *copy = len < sizeof local ? local : malloc(len + 1);
    if (!copy) pruv_panic_arith("allocation failed"); /* f64_text.ll: alloc.fail */
    for (i = 0; i < len; ++i) copy[i] = data[i];
    copy[len] = 0;
    *out = strtod(copy, 0);
    if (len >= sizeof local) free(copy);
    return 1;
}

// Rust rounds an exact decimal midpoint upward in magnitude. Compare
// the full decimal expansion only when the binary exponent permits a tie.
static int pruv_f64_lower_tie(double v, const char *digits, int p) {
    char exact[1100];
    snprintf(exact, sizeof exact, "%.1074e", v);
    for (int i = 0; i < p; ++i)
        if (digits[i] != exact[i + (i > 0)]) return 0;
    if (exact[p + 1] != '5') return 0;
    for (int i = p + 2; exact[i] != 'e'; ++i)
        if (exact[i] != '0') return 0;
    return 1;
}

size_t pruv_f64_display(double x, char *buf) {
    Binary64 b = {.value = x};
    u64 sign = b.bits >> 63;
    b.bits &= 0x7fffffffffffffffULL;
    int field = b.bits >> 52;
    u64 frac = b.bits & 0xfffffffffffffULL;
    if (field == 2047 && frac) {
        buf[0]='N'; buf[1]='a'; buf[2]='N'; return 3;
    }
    size_t n = 0;
    if (sign) buf[n++] = '-';
    if (field == 2047) {
        buf[n++]='i'; buf[n++]='n'; buf[n++]='f'; return n;
    }
    if (!b.bits) { buf[n++]='0'; return n; }
    u64 significand = field ? frac | (1ULL << 52) : frac;
    // A midpoint between multiples of 10^scale contains exactly
    // scale-1 powers of two in its rational factorization.
    int q = (field ? field - 1023 : -1022) - 52;
    while (!(significand & 1)) { significand >>= 1; ++q; }
    char digits[17], tmp[32];
    int p, e;
    for (p = 1; ; ++p) {
        snprintf(tmp, sizeof tmp, "%.*e", p-1, b.value);
        for (int i = 0; i < p; ++i) digits[i] = tmp[i + (i > 0)];
        int marker = p + (p > 1);
        e = 0;
        for (int i = marker + 2; tmp[i]; ++i) e = 10*e + tmp[i]-'0';
        if (tmp[marker+1] == '-') e = -e;
        ++e; // decimal point position relative to the first digit
        double back = strtod(tmp, 0);
        if (back == b.value) {
            if (q != e-p-1 || !pruv_f64_lower_tie(b.value, digits, p)) break;
        } else if (frac || back >= b.value) continue;
        // Test the upper neighbor for an asymmetric power-of-two interval.
        int i = p-1;
        while (i >= 0 && digits[i] == '9') digits[i--] = '0';
        if (i < 0) { digits[0] = '1'; ++e; }
        else ++digits[i];
        if (back == b.value) break;
        if (i < 0) snprintf(tmp, sizeof tmp, "1e%d", e-1);
        else for (i = 0; i < p; ++i) tmp[i + (i > 0)] = digits[i];
        if (strtod(tmp, 0) == b.value) break;
    }
    if (e <= 0) {
        buf[n++]='0'; buf[n++]='.';
        for (int i = e; i < 0; ++i) buf[n++]='0';
    }
    for (int i = 0; i < p; ++i) {
        if (i && i == e) buf[n++]='.';
        buf[n++] = digits[i];
    }
    for (int i = p; i < e; ++i) buf[n++]='0';
    return n;
}
