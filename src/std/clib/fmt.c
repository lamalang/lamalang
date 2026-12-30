#include "fmt.h"

#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>
#include <string.h>

#ifdef _WIN32
#include <windows.h>
#endif

#ifndef __cplusplus

static void fast_print_to(FILE *out, const char *s) {
    fastlang_enable_utf8_output();
    if (s) {
        fputs(s, out);
    }
}

static void fast_print_i64_to(FILE *out, long long v) {
    fastlang_enable_utf8_output();
    fprintf(out, "%lld", v);
}

static void fast_print_u64_to(FILE *out, unsigned long long v) {
    fastlang_enable_utf8_output();
    fprintf(out, "%llu", v);
}

static void fast_print_f64_to(FILE *out, double v) {
    fastlang_enable_utf8_output();
    fprintf(out, "%g", v);
}

static void fast_print_bool_to(FILE *out, int b) {
    fastlang_enable_utf8_output();
    fputs(b ? "true" : "false", out);
}

static void fast_print_char_to(FILE *out, int c) {
    fastlang_enable_utf8_output();
    fputc(c, out);
}

static void fast_print_ptr_to(FILE *out, const void *p) {
    fastlang_enable_utf8_output();
    if (!p) {
        fputs("None", out);
    } else {
        fprintf(out, "%p", p);
    }
}

void fast_print_str(const char *s) { fast_print_to(stdout, s); }
void fast_print_str_len(const char *s, size_t len) {
    fastlang_enable_utf8_output();
    if (s) {
        fwrite(s, 1, len, stdout);
    }
}
void fast_print_i64(long long v) { fast_print_i64_to(stdout, v); }
void fast_print_u64(unsigned long long v) { fast_print_u64_to(stdout, v); }
void fast_print_f64(double v) { fast_print_f64_to(stdout, v); }
void fast_print_bool(int b) { fast_print_bool_to(stdout, b); }
void fast_print_char(int c) { fast_print_char_to(stdout, c); }
void fast_print_ptr(const void *p) { fast_print_ptr_to(stdout, p); }
void fast_print_nl(void) {
    fastlang_enable_utf8_output();
    fputc('\n', stdout);
    fflush(stdout);
}

void fast_eprint_begin(void) {
    fastlang_enable_utf8_output();
    if (fastlang_eprint_color_enabled()) {
        fputs("\x1b[31m", stderr);
    }
}
void fast_eprint_end(void) {
    if (fastlang_eprint_color_enabled()) {
        fputs("\x1b[0m", stderr);
    }
    fflush(stderr);
}
void fast_eprint_str(const char *s) { fast_print_to(stderr, s); }
void fast_eprint_str_len(const char *s, size_t len) {
    fastlang_enable_utf8_output();
    if (s) {
        fwrite(s, 1, len, stderr);
    }
}
void fast_eprint_i64(long long v) { fast_print_i64_to(stderr, v); }
void fast_eprint_u64(unsigned long long v) { fast_print_u64_to(stderr, v); }
void fast_eprint_f64(double v) { fast_print_f64_to(stderr, v); }
void fast_eprint_bool(int b) { fast_print_bool_to(stderr, b); }
void fast_eprint_char(int c) { fast_print_char_to(stderr, c); }
void fast_eprint_ptr(const void *p) { fast_print_ptr_to(stderr, p); }
void fast_eprint_nl(void) {
    fastlang_enable_utf8_output();
    fputc('\n', stderr);
    fflush(stderr);
}

char *fast_input(const char *prompt) {
    fastlang_enable_utf8_output();
    if (prompt && *prompt) {
        fputs(prompt, stdout);
        fflush(stdout);
    }
    /* Grow the buffer dynamically so lines longer than any fixed size are
     * read completely. Always returns an allocated NUL-terminated buffer
     * (empty string on EOF) so callers may free the result. */
    size_t cap = 256;
    size_t len = 0;
    char *buf = (char *)malloc(cap);
    if (!buf) {
        return NULL;
    }
    int c;
    while ((c = getchar()) != EOF) {
        if (len + 1 >= cap) {
            cap *= 2;
            char *nb = (char *)realloc(buf, cap);
            if (!nb) {
                free(buf);
                return NULL;
            }
            buf = nb;
        }
        if (c == '\n') {
            break;
        }
        buf[len++] = (char)c;
    }
    buf[len] = '\0';
    if (len > 0 && buf[len - 1] == '\r') {
        buf[--len] = '\0';
    }
    return buf;
}

#endif
