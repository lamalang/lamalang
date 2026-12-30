#ifndef FASTLANG_CLIB_FMT_H
#define FASTLANG_CLIB_FMT_H

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOGDI
#define NOGDI
#endif
#ifndef NOUSER
#define NOUSER
#endif
#include <windows.h>
#include <io.h>
#undef NOGDI
#undef NOUSER
#undef CloseWindow
#undef ShowCursor
#undef LoadImage
#undef DrawText
#undef DrawTextEx
#else
#include <unistd.h>
#endif

#ifndef FASTLANG_UTF8_DEFINED
#define FASTLANG_UTF8_DEFINED
static inline void fastlang_enable_utf8_output(void) {
#ifdef _WIN32
#ifndef CP_UTF8
#define CP_UTF8 65001
#endif
#ifndef ENABLE_VIRTUAL_TERMINAL_PROCESSING
#define ENABLE_VIRTUAL_TERMINAL_PROCESSING 0x0004
#endif
  static int initialized = 0;
  if (!initialized) {
    SetConsoleOutputCP(CP_UTF8);
    SetConsoleCP(CP_UTF8);
    DWORD handle_ids[2] = { STD_OUTPUT_HANDLE, STD_ERROR_HANDLE };
    for (int i = 0; i < 2; ++i) {
      HANDLE h = GetStdHandle(handle_ids[i]);
      DWORD mode = 0;
      if (h != NULL && h != INVALID_HANDLE_VALUE && GetConsoleMode(h, &mode)) {
        SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
      }
    }
    initialized = 1;
  }
#endif
}
#endif

#ifndef FASTLANG_COLOR_ENABLED_DEFINED
#define FASTLANG_COLOR_ENABLED_DEFINED
static inline int fastlang_color_enabled(void) {
  const char *no_color = getenv("NO_COLOR");
  return !(no_color && *no_color);
}
#endif

#ifndef FASTLANG_EPRINT_COLOR_DEFINED
#define FASTLANG_EPRINT_COLOR_DEFINED
/* Automatic red wrapping for `eprint`/`eprintln` is emitted only when
 * stderr is an interactive terminal (and NO_COLOR is unset). Explicit
 * `std::color` output is not affected. */
static inline int fastlang_eprint_color_enabled(void) {
  if (!fastlang_color_enabled()) return 0;
#ifdef _WIN32
  return _isatty(_fileno(stderr)) != 0;
#else
  return isatty(fileno(stderr)) != 0;
#endif
}
#endif

#ifdef __cplusplus
#include <lib/runtime.hpp>
#include <type_traits>

#ifndef FASTLANG_HAS_DISPLAY_DEFINED
#define FASTLANG_HAS_DISPLAY_DEFINED
template <typename T, typename = void> struct has_display : std::false_type {};

template <typename T>
struct has_display<T, std::void_t<decltype(std::declval<T>().display())>>
    : std::true_type {};
#endif

template <typename T>
static inline void print_single_arg_to(FILE *out, const T &val) {
  fastlang_enable_utf8_output();
  using Decayed = std::decay_t<T>;
  if constexpr (std::is_same_v<Decayed, const char *>) {
    // Bare C `const char*` has no length metadata: safe NUL-terminated fallback.
    if (val)
      fputs(val, out);
  } else if constexpr (std::is_same_v<Decayed, char *>) {
    // Lama `str` values are length-headered buffers: write the full length so
    // embedded NUL bytes are not truncated.
    if (val) {
      size_t len = fastlang_array_len(val);
      fwrite(val, 1, len, out);
    }
  } else if constexpr (std::is_same_v<Decayed, const char32_t *> ||
                       std::is_same_v<Decayed, char32_t *>) {
    if (val) {
      size_t len = fastlang_array_len(val);
      for (size_t i = 0; i < len; ++i) {
        if (val[i] == 0)
          break;
        print_single_arg_to(out, val[i]);
      }
    }
  } else if constexpr (std::is_same_v<Decayed, char>) {
    fputc(val, out);
  } else if constexpr (std::is_same_v<Decayed, char32_t>) {
    if (val <= 0x7F) {
      fputc((int)val, out);
    } else if (val <= 0x7FF) {
      fputc((int)(0xC0 | ((val >> 6) & 0x1F)), out);
      fputc((int)(0x80 | (val & 0x3F)), out);
    } else if (val <= 0xFFFF) {
      fputc((int)(0xE0 | ((val >> 12) & 0x0F)), out);
      fputc((int)(0x80 | ((val >> 6) & 0x3F)), out);
      fputc((int)(0x80 | (val & 0x3F)), out);
    } else if (val <= 0x10FFFF) {
      fputc((int)(0xF0 | ((val >> 18) & 0x07)), out);
      fputc((int)(0x80 | ((val >> 12) & 0x3F)), out);
      fputc((int)(0x80 | ((val >> 6) & 0x3F)), out);
      fputc((int)(0x80 | (val & 0x3F)), out);
    }
  } else if constexpr (std::is_same_v<Decayed, bool>) {
    fputs(val ? "true" : "false", out);
  } else if constexpr (std::is_same_v<Decayed, fastlang_unit_t>) {
    fputs("()", out);
  } else if constexpr (std::is_same_v<Decayed, fastlang_undefined_t>) {
    fputs("undefined", out);
  } else if constexpr (std::is_same_v<Decayed, uint8_t> ||
                       std::is_same_v<Decayed, int8_t>) {
    if constexpr (std::is_signed_v<Decayed>) {
      fprintf(out, "%d", (int)val);
    } else {
      fprintf(out, "%u", (unsigned int)val);
    }
  } else if constexpr (std::is_integral_v<Decayed>) {
    if constexpr (std::is_signed_v<Decayed>) {
      fprintf(out, "%lld", (long long)val);
    } else {
      fprintf(out, "%llu", (unsigned long long)val);
    }
  } else if constexpr (std::is_floating_point_v<Decayed>) {
    fprintf(out, "%g", (double)val);
  } else if constexpr (has_display<Decayed>::value) {
    auto d = const_cast<Decayed &>(val).display();
    print_single_arg_to(out, d);
  } else if constexpr (std::is_pointer_v<Decayed> &&
                       has_display<std::remove_cv_t<
                           std::remove_pointer_t<Decayed>>>::value) {
    if (!val) {
      fputs("None", out);
    } else {
      print_single_arg_to(out, *val);
    }
  } else if constexpr (std::is_pointer_v<Decayed>) {
    if (!val) {
      fputs("None", out);
    } else {
      size_t len = fastlang_array_len(val);
      fputc('[', out);
      for (size_t i = 0; i < len; ++i) {
        if (i > 0)
          fputs(", ", out);
        print_single_arg_to(out, val[i]);
      }
      fputc(']', out);
    }
  } else {
    auto s = fastlang_as_str(val);
    if (s) {
      fputs(s, out);
    }
  }
}

template <typename T> static inline void print_single_arg(const T &val) {
  print_single_arg_to(stdout, val);
}

template <typename... Args>
static inline void fast_print_to(FILE *out, const Args &...args) {
  fastlang_enable_utf8_output();
  ((print_single_arg_to(out, args)), ...);
}

template <typename... Args> static inline void fast_print(const Args &...args) {
  fast_print_to(stdout, args...);
}

template <typename... Args>
static inline void fast_println(const Args &...args) {
  fast_print_to(stdout, args...);
  fputc('\n', stdout);
}

template <typename... Args>
static inline void fast_eprint(const Args &...args) {
  fastlang_enable_utf8_output();
  int color = fastlang_eprint_color_enabled();
  if (color)
    fputs("\x1b[31m", stderr);
  fast_print_to(stderr, args...);
  if (color)
    fputs("\x1b[0m", stderr);
  fflush(stderr);
}

template <typename... Args>
static inline void fast_eprintln(const Args &...args) {
  fastlang_enable_utf8_output();
  int color = fastlang_eprint_color_enabled();
  if (color)
    fputs("\x1b[31m", stderr);
  fast_print_to(stderr, args...);
  if (color)
    fputs("\x1b[0m", stderr);
  fputc('\n', stderr);
  fflush(stderr);
}

static inline void fast_print_str(const char *s) {
  fastlang_enable_utf8_output();
  if (s)
    fputs(s, stdout);
}
template <typename T> static inline void fast_print_str(const T &s) {
  fastlang_enable_utf8_output();
  print_single_arg(s);
}
static inline void fast_print_int(long long val) {
  fastlang_enable_utf8_output();
  printf("%lld", val);
}
static inline void fast_print_double(double val) {
  fastlang_enable_utf8_output();
  printf("%g", val);
}
static inline void fast_print_char(int c) {
  fastlang_enable_utf8_output();
  putchar(c);
}
static inline void fast_print_bool(int b) {
  fastlang_enable_utf8_output();
  fputs(b ? "true" : "false", stdout);
}

static inline char *fast_input(const char *prompt = "") {
  fastlang_enable_utf8_output();
  if (prompt && *prompt) {
    fputs(prompt, stdout);
    fflush(stdout);
  }
  /* Grow the buffer dynamically so lines longer than any fixed size are
   * read completely; the result is always an allocated headered string,
   * including on EOF (empty string). */
  size_t cap = 256;
  size_t len = 0;
  char *buf = (char *)malloc(cap);
  if (!buf)
    return nullptr;
  int c;
  while ((c = getchar()) != EOF) {
    if (len + 1 >= cap) {
      cap *= 2;
      char *nb = (char *)realloc(buf, cap);
      if (!nb) {
        free(buf);
        return nullptr;
      }
      buf = nb;
    }
    if (c == '\n')
      break;
    buf[len++] = (char)c;
  }
  buf[len] = '\0';
  if (len > 0 && buf[len - 1] == '\r') {
    buf[--len] = '\0';
  }
  char *res = fastlang_string_create_from_ptr(buf);
  free(buf);
  return res;
}

#else

/* Pure C99 print/input API implemented in clib/fmt.c. The C99 backend lowers
 * `std::fmt` calls to these single-argument functions so generated code never
 * needs C++ templates or variadic printf-style helpers. */

void fast_print_str(const char *s);
void fast_print_str_len(const char *s, size_t len);
void fast_print_i64(long long v);
void fast_print_u64(unsigned long long v);
void fast_print_f64(double v);
void fast_print_bool(int b);
void fast_print_char(int c);
void fast_print_ptr(const void *p);
void fast_print_nl(void);

void fast_eprint_begin(void);
void fast_eprint_end(void);
void fast_eprint_str(const char *s);
void fast_eprint_str_len(const char *s, size_t len);
void fast_eprint_i64(long long v);
void fast_eprint_u64(unsigned long long v);
void fast_eprint_f64(double v);
void fast_eprint_bool(int b);
void fast_eprint_char(int c);
void fast_eprint_ptr(const void *p);
void fast_eprint_nl(void);

char *fast_input(const char *prompt);

#endif

#endif // FASTLANG_CLIB_FMT_H
