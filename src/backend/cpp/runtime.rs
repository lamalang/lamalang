use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CppRuntimeHelper {
    FnPtr,
    ArrayString,
    StrBuf,
    Copy,
    Equality,
    MatchEq,
    Iterator,
    Spread,
    TypeDefault,
    Primitive,
}

impl CppRuntimeHelper {
    pub fn dependencies(self) -> &'static [Self] {
        match self {
            Self::ArrayString => &[Self::Primitive],
            Self::StrBuf | Self::Equality | Self::Iterator | Self::Spread => &[Self::ArrayString],
            Self::Copy | Self::FnPtr | Self::MatchEq | Self::TypeDefault | Self::Primitive => &[],
        }
    }
}

pub fn detect_runtime_helpers(code: &str) -> BTreeSet<CppRuntimeHelper> {
    let mut used = BTreeSet::new();
    let patterns = [
        ("fastlang_fn_ptr", CppRuntimeHelper::FnPtr),
        ("fastlang_array_", CppRuntimeHelper::ArrayString),
        ("fastlang_empty_array_t", CppRuntimeHelper::ArrayString),
        ("fast_std::array", CppRuntimeHelper::ArrayString),
        ("fast_std::str", CppRuntimeHelper::ArrayString),
        ("fastlang_string_create", CppRuntimeHelper::ArrayString),
        ("fastlang_as_str", CppRuntimeHelper::ArrayString),
        ("fastlang_as_ustr", CppRuntimeHelper::ArrayString),
        ("fastlang_strbuf", CppRuntimeHelper::StrBuf),
        ("fastlang_copy", CppRuntimeHelper::Copy),
        ("fastlang_eq(", CppRuntimeHelper::Equality),
        ("fastlang_ne(", CppRuntimeHelper::Equality),
        ("fastlang_match_eq", CppRuntimeHelper::MatchEq),
        ("fastlang_get_iter", CppRuntimeHelper::Iterator),
        ("fastlang_spread_acc", CppRuntimeHelper::Spread),
        ("fastlang_type_default", CppRuntimeHelper::TypeDefault),
        ("fastlang_unit_t", CppRuntimeHelper::Primitive),
        ("fastlang_undefined_t", CppRuntimeHelper::Primitive),
    ];
    for (needle, helper) in patterns {
        if code.contains(needle) {
            used.insert(helper);
        }
    }
    used
}

fn full_runtime_header() -> String {
    r#"#pragma once
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cstdlib>
#include <new>
#include <utility>
#include <initializer_list>
#include <type_traits>

#ifndef FASTLANG_ALLOC_DEFINED
#define FASTLANG_ALLOC_DEFINED
static inline void* fast_alloc(size_t size) {
    void* ptr = malloc(size);
    if (ptr) {
        memset(ptr, 0, size);
    }
    return ptr;
}

static inline void fast_free(void* ptr) {
    if (ptr) {
        free(ptr);
    }
}
#endif
static inline size_t fastlang_checked_add(size_t a, size_t b) {
    if (b > (size_t)-1 - a) {
        std::fprintf(stderr, "lama: size overflow\n");
        std::abort();
    }
    return a + b;
}
static inline size_t fastlang_checked_mul(size_t a, size_t b) {
    if (a != 0 && b > (size_t)-1 / a) {
        std::fprintf(stderr, "lama: size overflow\n");
        std::abort();
    }
    return a * b;
}

template <typename Ret, typename... Args>
struct fastlang_fn_ptr {
    void* ctx = nullptr;
    Ret (*invoke)(void* ctx, Args...) = nullptr;

    constexpr fastlang_fn_ptr() = default;
    constexpr fastlang_fn_ptr(std::nullptr_t) : ctx(nullptr), invoke(nullptr) {}

    constexpr fastlang_fn_ptr(Ret (*fn)(Args...))
        : ctx(reinterpret_cast<void*>(fn)),
          invoke([](void* c, Args... args) -> Ret {
              auto f = reinterpret_cast<Ret (*)(Args...)>(c);
              if constexpr (std::is_void_v<Ret>) {
                  f(static_cast<Args&&>(args)...);
              } else {
                  return f(static_cast<Args&&>(args)...);
              }
          }) {}

    template <typename F, typename = std::enable_if_t<
        !std::is_same_v<std::decay_t<F>, fastlang_fn_ptr> &&
        std::is_convertible_v<std::decay_t<F>, Ret (*)(Args...)>
    >>
    constexpr fastlang_fn_ptr(F&& f)
        : fastlang_fn_ptr(static_cast<Ret (*)(Args...)>(f)) {}

    template <typename F, typename = std::enable_if_t<
        !std::is_same_v<std::decay_t<F>, fastlang_fn_ptr> &&
        !std::is_convertible_v<std::decay_t<F>, Ret (*)(Args...)>
    >, int = 0>
    fastlang_fn_ptr(F&& f) {
        using Decayed = std::decay_t<F>;
        if constexpr (sizeof(Decayed) <= sizeof(void*) && std::is_trivially_copyable_v<Decayed>) {
            new (&ctx) Decayed(std::forward<F>(f));
            invoke = [](void* c, Args... args) -> Ret {
                auto& fn = *reinterpret_cast<Decayed*>(&c);
                if constexpr (std::is_void_v<Ret>) {
                    fn(static_cast<Args&&>(args)...);
                } else {
                    return fn(static_cast<Args&&>(args)...);
                }
            };
        } else {
            auto* p = new Decayed(std::forward<F>(f));
            ctx = p;
            invoke = [](void* c, Args... args) -> Ret {
                auto& fn = *reinterpret_cast<Decayed*>(c);
                if constexpr (std::is_void_v<Ret>) {
                    fn(static_cast<Args&&>(args)...);
                } else {
                    return fn(static_cast<Args&&>(args)...);
                }
            };
        }
    }

    inline Ret operator()(Args... args) const {
        return invoke(ctx, static_cast<Args&&>(args)...);
    }
    inline explicit operator bool() const {
        return invoke != nullptr;
    }
};

using type = const char*;
// ============================================================================
// === [Lama Array Runtime Implementation] ====================================
// === (Temporary C++ Interop - To be migrated to Native Alloc in next release)
// ============================================================================

template <typename T>
inline T* fastlang_array_alloc(size_t len) {
    size_t count_with_header = fastlang_checked_add(len, 1);
    size_t payload_bytes = fastlang_checked_mul(count_with_header, sizeof(T));
    size_t total_bytes = fastlang_checked_add(sizeof(size_t), payload_bytes);
    void* mem = fast_alloc(total_bytes);
    if (!mem) return nullptr;
    size_t* raw = reinterpret_cast<size_t*>(mem);
    raw[0] = len;
    T* data = reinterpret_cast<T*>(raw + 1);
    for (size_t i = 0; i < len; ++i) {
        new (&data[i]) T();
    }
    data[len] = T();
    return data;
}

struct fastlang_empty_array_t {
    template <typename T>
    operator T*() const {
        return fastlang_array_alloc<T>(0);
    }
    template <typename T, typename = std::enable_if_t<!std::is_pointer_v<T>>>
    operator T() const {
        return T{};
    }
};

template <typename T>
inline auto fastlang_array_len(const T& arr) {
    using Decayed = std::decay_t<T>;
    if constexpr (std::is_same_v<Decayed, fastlang_empty_array_t>) {
        return (size_t)0;
    } else if constexpr (std::is_pointer_v<Decayed>) {
        if (!arr) return (size_t)0;
        return reinterpret_cast<const size_t*>(arr)[-1];
    } else {
        return arr.len;
    }
}

template <typename T>
inline T* fastlang_array_create(std::initializer_list<T> list) {
    size_t len = list.size();
    size_t count_with_header = fastlang_checked_add(len, 1);
    size_t payload_bytes = fastlang_checked_mul(count_with_header, sizeof(T));
    size_t total_bytes = fastlang_checked_add(sizeof(size_t), payload_bytes);
    void* mem = fast_alloc(total_bytes);
    if (!mem) return nullptr;
    size_t* raw = reinterpret_cast<size_t*>(mem);
    raw[0] = len;
    T* data = reinterpret_cast<T*>(raw + 1);
    size_t i = 0;
    for (const auto& item : list) {
        new (&data[i++]) T(item);
    }
    data[len] = T();
    return data;
}

inline char* fastlang_string_create(std::initializer_list<char> list) {
    size_t len = list.size();
    const char* first = list.begin();
    if (len > 0 && *(first + len - 1) == '\0') {
        len -= 1;
    }
    size_t total_bytes = fastlang_checked_add(fastlang_checked_add(sizeof(size_t), len), 1);
    void* mem = fast_alloc(total_bytes);
    if (!mem) return nullptr;
    size_t* raw = reinterpret_cast<size_t*>(mem);
    raw[0] = len;
    char* data = reinterpret_cast<char*>(raw + 1);
    size_t i = 0;
    for (char c : list) {
        if (i < len) data[i++] = c;
    }
    data[len] = '\0';
    return data;
}

inline char* fastlang_string_create_from_ptr(const char* s) {
    if (!s) s = "";
    size_t len = std::strlen(s);
    size_t total_bytes = fastlang_checked_add(fastlang_checked_add(sizeof(size_t), len), 1);
    void* mem = fast_alloc(total_bytes);
    if (!mem) return nullptr;
    size_t* raw = reinterpret_cast<size_t*>(mem);
    raw[0] = len;
    char* data = reinterpret_cast<char*>(raw + 1);
    std::memcpy(data, s, len + 1);
    return data;
}

inline char32_t* fastlang_ustring_create_from_ptr(const char32_t* s) {
    if (!s) s = U"";
    size_t len = 0;
    while (s[len] != 0) ++len;
    size_t count_with_header = fastlang_checked_add(len, 1);
    size_t payload_bytes = fastlang_checked_mul(count_with_header, sizeof(char32_t));
    size_t total_bytes = fastlang_checked_add(sizeof(size_t), payload_bytes);
    void* mem = fast_alloc(total_bytes);
    if (!mem) return nullptr;
    size_t* raw = reinterpret_cast<size_t*>(mem);
    raw[0] = len;
    char32_t* data = reinterpret_cast<char32_t*>(raw + 1);
    for (size_t i = 0; i < len; ++i) data[i] = s[i];
    data[len] = 0;
    return data;
}

struct fastlang_strbuf {
    char* data = nullptr;
    size_t capacity = 0;
    size_t length = 0;

    void append(const char* s) {
        if (!s) return;
        append(s, std::strlen(s));
    }

    void append(const char* s, size_t slen) {
        if (!s && slen != 0) return;
        if (length + slen + 1 > capacity) {
            size_t new_cap = (capacity == 0) ? 256 : (capacity * 2);
            while (new_cap < length + slen + 1) new_cap *= 2;
            char* next = (char*)std::realloc(data, new_cap);
            if (!next) return;
            data = next;
            capacity = new_cap;
        }
        if (slen != 0) std::memcpy(data + length, s, slen);
        length += slen;
        data[length] = '\0';
    }

    char* finalize() {
        if (!data) return fastlang_string_create_from_ptr("");
        size_t total_bytes = fastlang_checked_add(fastlang_checked_add(sizeof(size_t), length), 1);
        void* mem = fast_alloc(total_bytes);
        if (!mem) { fast_free(data); return nullptr; }
        size_t* raw = reinterpret_cast<size_t*>(mem);
        raw[0] = length;
        char* out = reinterpret_cast<char*>(raw + 1);
        std::memcpy(out, data, length + 1);
        fast_free(data);
        return out;
    }
};

template <typename T>
inline void fastlang_array_free(T* arr) {
    if (!arr) return;
    size_t len = fastlang_array_len(arr);
    for (size_t i = 0; i < len; ++i) {
        arr[i].~T();
    }
    size_t* raw = reinterpret_cast<size_t*>(arr) - 1;
    fast_free(raw);
}

namespace fast_std {
template <typename T>
using array = T*;
using str = char*;
using ustr = char32_t*;
}

using fast_std::array;
using fast_std::str;
using fast_std::ustr;
// ============================================================================

struct fastlang_unit_t {
    bool operator==(const fastlang_unit_t&) const { return true; }
    bool operator!=(const fastlang_unit_t&) const { return false; }
};

struct fastlang_undefined_t {
    template <typename T>
    operator T() const { return T{}; }
    bool operator==(const fastlang_undefined_t&) const { return true; }
    bool operator!=(const fastlang_undefined_t&) const { return false; }
};

template <typename T, typename = void>
struct has_copy : std::false_type {};
template <typename T>
struct has_copy<T, std::void_t<decltype(std::declval<T&>().copy())>> : std::true_type {};

template <typename T>
inline auto fastlang_copy(const T& val) {
    if constexpr (has_copy<T>::value) {
        return const_cast<T&>(val).copy();
    } else {
        return val;
    }
}

namespace fast_std {
template <typename T>
bool fastlang_array_partial_equal(T* __this, T* other);
template <typename T>
bool fastlang_array_not_equal(T* __this, T* other);

inline fast_std::array<char> fastlang_array_add(fast_std::array<char> __this, fast_std::array<char> other);
inline fast_std::array<char> fastlang_array_add(fast_std::array<char> __this, char other);
template <typename Other>
inline fast_std::array<char> fastlang_array_add(fast_std::array<char> __this, Other other);
template <typename T>
inline fast_std::array<T> fastlang_array_add(fast_std::array<T> __this, fast_std::array<T> other);
template <typename T>
inline fast_std::array<T> fastlang_array_add(fast_std::array<T> __this, T item);
inline fast_std::array<char> fastlang_char_add(char __this, fast_std::array<char> other);
}

// Forward declarations for string conversion
template <typename T>
inline char* fastlang_as_str(const T& val);
inline char* fastlang_as_str(bool b);
inline char* fastlang_as_str(char* s);
inline char* fastlang_as_str(const char* s);
inline char* fastlang_as_str(char32_t* s);
inline char* fastlang_as_str(const char32_t* s);
template <typename T>
inline char32_t* fastlang_as_ustr(const T& val);
inline char32_t* fastlang_as_ustr(char32_t* s);
inline char32_t* fastlang_as_ustr(const char32_t* s);
inline char32_t* fastlang_as_ustr(char* s);
inline char32_t* fastlang_as_ustr(const char* s);


template <typename A, typename B>
inline bool fastlang_eq(A&& a, B&& b) {
    using DecA = std::decay_t<A>;
    using DecB = std::decay_t<B>;
    if constexpr ((std::is_same_v<DecA, char*> || std::is_same_v<DecA, const char*>) && (std::is_same_v<DecB, char*> || std::is_same_v<DecB, const char*>)) {
        if (a == b) return true;
        if (!a || !b) return false;
        return fast_std::fastlang_array_partial_equal(const_cast<char*>(a), const_cast<char*>(b));
    } else {
        return a == b;
    }
}

template <typename A, typename B>
inline bool fastlang_ne(A&& a, B&& b) {
    using DecA = std::decay_t<A>;
    using DecB = std::decay_t<B>;
    if constexpr ((std::is_same_v<DecA, char*> || std::is_same_v<DecA, const char*>) && (std::is_same_v<DecB, char*> || std::is_same_v<DecB, const char*>)) {
        if (a == b) return false;
        if (!a || !b) return true;
        return fast_std::fastlang_array_not_equal(const_cast<char*>(a), const_cast<char*>(b));
    } else {
        return a != b;
    }
}

#ifndef FASTLANG_HAS_DISPLAY_DEFINED
#define FASTLANG_HAS_DISPLAY_DEFINED
template <typename T, typename = void>
struct has_display : std::false_type {};
template <typename T>
struct has_display<T, std::void_t<decltype(std::declval<T>().display())>> : std::true_type {};
#endif
template <typename T, typename = void>
struct fastlang_has_as_str : std::false_type {};
template <typename T>
struct fastlang_has_as_str<T, std::void_t<decltype(std::declval<T>().as_str())>> : std::true_type {};
template <typename T>
constexpr bool fastlang_type_printable() {
    using Decayed = std::decay_t<T>;
    return std::is_arithmetic_v<Decayed>
        || std::is_same_v<Decayed, char*>
        || std::is_same_v<Decayed, const char*>
        || fastlang_has_as_str<Decayed>::value
        || has_display<Decayed>::value;
}

inline char* fastlang_as_str(bool b) { return fastlang_string_create_from_ptr(b ? "true" : "false"); }
inline char* fastlang_as_str(char* s) { return s ? s : fastlang_string_create_from_ptr(""); }
inline char* fastlang_as_str(const char* s) { return fastlang_string_create_from_ptr(s ? s : ""); }

inline char* fastlang_uchar_to_utf8(const char32_t* u_str) {
    if (!u_str) return fastlang_string_create_from_ptr("");
    size_t u_len = fastlang_array_len(u_str);
    size_t actual_len = 0;
    while (actual_len < u_len && u_str[actual_len] != 0) {
        actual_len++;
    }
    size_t byte_count = 0;
    for (size_t i = 0; i < actual_len; ++i) {
        uint32_t val = (uint32_t)u_str[i];
        if (val <= 0x7F) byte_count += 1;
        else if (val <= 0x7FF) byte_count += 2;
        else if (val <= 0xFFFF) byte_count += 3;
        else byte_count += 4;
    }
    size_t total_bytes = fastlang_checked_add(fastlang_checked_add(sizeof(size_t), byte_count), 1);
    void* mem = fast_alloc(total_bytes);
    if (!mem) return nullptr;
    size_t* raw = reinterpret_cast<size_t*>(mem);
    raw[0] = byte_count;
    char* buf = reinterpret_cast<char*>(raw + 1);
    size_t out_idx = 0;
    for (size_t i = 0; i < actual_len; ++i) {
        uint32_t val = (uint32_t)u_str[i];
        if (val <= 0x7F) {
            buf[out_idx++] = (char)val;
        } else if (val <= 0x7FF) {
            buf[out_idx++] = (char)(0xC0 | ((val >> 6) & 0x1F));
            buf[out_idx++] = (char)(0x80 | (val & 0x3F));
        } else if (val <= 0xFFFF) {
            buf[out_idx++] = (char)(0xE0 | ((val >> 12) & 0x0F));
            buf[out_idx++] = (char)(0x80 | ((val >> 6) & 0x3F));
            buf[out_idx++] = (char)(0x80 | (val & 0x3F));
        } else {
            buf[out_idx++] = (char)(0xF0 | ((val >> 18) & 0x07));
            buf[out_idx++] = (char)(0x80 | ((val >> 12) & 0x3F));
            buf[out_idx++] = (char)(0x80 | ((val >> 6) & 0x3F));
            buf[out_idx++] = (char)(0x80 | (val & 0x3F));
        }
    }
    buf[byte_count] = '\0';
    return buf;
}

inline char* fastlang_as_str(char32_t* s) { return fastlang_uchar_to_utf8(s); }
inline char* fastlang_as_str(const char32_t* s) { return fastlang_uchar_to_utf8(s); }

/* Decode one UTF-8 code point at `p` (which must be `< end`), advancing
 * `*pp`. Truncated sequences, invalid lead bytes and bad continuation
 * bytes (`(b & 0xC0) != 0x80`) each consume a single byte and yield U+FFFD,
 * so malformed input can never overread or emit garbage code points. */
inline char32_t fastlang_utf8_decode_step(const unsigned char** pp, const unsigned char* end) {
    const unsigned char* p = *pp;
    unsigned char b0 = p[0];
    char32_t cp;
    if (b0 < 0x80) {
        cp = (char32_t)b0;
        p += 1;
    } else {
        int need = ((b0 & 0xE0) == 0xC0) ? 2
                 : ((b0 & 0xF0) == 0xE0) ? 3
                 : ((b0 & 0xF8) == 0xF0) ? 4
                 : 0;
        bool valid = need > 0 && (size_t)(end - p) >= (size_t)need;
        if (valid) {
            for (int i = 1; i < need; ++i) {
                if ((p[i] & 0xC0) != 0x80) { valid = false; break; }
            }
        }
        if (!valid) {
            cp = 0xFFFD;
            p += 1;
        } else if (need == 2) {
            cp = ((char32_t)(b0 & 0x1F) << 6) | (char32_t)(p[1] & 0x3F);
            p += 2;
        } else if (need == 3) {
            cp = ((char32_t)(b0 & 0x0F) << 12)
               | ((char32_t)(p[1] & 0x3F) << 6)
               | (char32_t)(p[2] & 0x3F);
            p += 3;
        } else {
            cp = ((char32_t)(b0 & 0x07) << 18)
               | ((char32_t)(p[1] & 0x3F) << 12)
               | ((char32_t)(p[2] & 0x3F) << 6)
               | (char32_t)(p[3] & 0x3F);
            p += 4;
        }
    }
    *pp = p;
    return cp;
}

inline char32_t* fastlang_utf8_to_uchar(const char* s) {
    if (!s) return fastlang_ustring_create_from_ptr(U"");
    const unsigned char* start = (const unsigned char*)s;
    const unsigned char* end = start + std::strlen(s);
    const unsigned char* p = start;
    size_t count = 0;
    while (p < end) {
        (void)fastlang_utf8_decode_step(&p, end);
        count++;
    }
    size_t total_bytes = fastlang_checked_add(sizeof(size_t), fastlang_checked_mul(fastlang_checked_add(count, 1), sizeof(char32_t)));
    void* mem = fast_alloc(total_bytes);
    if (!mem) return nullptr;
    size_t* raw = reinterpret_cast<size_t*>(mem);
    char32_t* buf = reinterpret_cast<char32_t*>(raw + 1);
    p = start;
    for (size_t i = 0; i < count; ++i) {
        buf[i] = fastlang_utf8_decode_step(&p, end);
    }
    buf[count] = 0;
    raw[0] = count;
    return buf;
}

inline char32_t* fastlang_as_ustr(char32_t* s) { return s ? s : fastlang_ustring_create_from_ptr(U""); }
inline char32_t* fastlang_as_ustr(const char32_t* s) { return fastlang_ustring_create_from_ptr(s ? s : U""); }
inline char32_t* fastlang_as_ustr(char* s) { return fastlang_utf8_to_uchar(s); }
inline char32_t* fastlang_as_ustr(const char* s) { return fastlang_utf8_to_uchar(s); }

template <typename T>
inline char32_t* fastlang_as_ustr(const T& val) {
    using Decayed = std::decay_t<T>;
    if constexpr (std::is_same_v<Decayed, const char32_t*> || std::is_same_v<Decayed, char32_t*>) {
        return fastlang_as_ustr(val);
    } else if constexpr (std::is_same_v<Decayed, const char*> || std::is_same_v<Decayed, char*>) {
        return fastlang_utf8_to_uchar(val);
    } else if constexpr (std::is_same_v<Decayed, char32_t>) {
        char32_t single[2] = {val, 0};
        return fastlang_ustring_create_from_ptr(single);
    } else if constexpr (std::is_same_v<Decayed, char>) {
        char buf[2] = {val, '\0'};
        return fastlang_utf8_to_uchar(buf);
    } else {
        char* s = fastlang_as_str(val);
        return fastlang_utf8_to_uchar(s);
    }
}

template <typename T>
inline char* fastlang_as_str(const T& val) {
    using Decayed = std::decay_t<T>;
    if constexpr (std::is_same_v<Decayed, const char*> || std::is_same_v<Decayed, char*>) {
        return fastlang_string_create_from_ptr(val ? val : "");
    } else if constexpr (std::is_same_v<Decayed, char>) {
        char buf[2] = {val, '\0'};
        return fastlang_string_create_from_ptr(buf);
    } else if constexpr (std::is_same_v<Decayed, bool>) {
        return fastlang_string_create_from_ptr(val ? "true" : "false");
    } else if constexpr (std::is_same_v<Decayed, fastlang_unit_t>) {
        return fastlang_string_create_from_ptr("()");
    } else if constexpr (std::is_same_v<Decayed, fastlang_undefined_t>) {
        return fastlang_string_create_from_ptr("undefined");
    } else if constexpr (std::is_signed_v<Decayed> && (std::is_same_v<Decayed, int8_t> || std::is_same_v<Decayed, int16_t> || std::is_same_v<Decayed, int32_t> || std::is_same_v<Decayed, int64_t>)) {
        char buf[64];
        snprintf(buf, sizeof(buf), "%lld", (long long)val);
        return fastlang_string_create_from_ptr(buf);
    } else if constexpr (std::is_unsigned_v<Decayed> && (std::is_same_v<Decayed, uint8_t> || std::is_same_v<Decayed, uint16_t> || std::is_same_v<Decayed, uint32_t> || std::is_same_v<Decayed, uint64_t>)) {
        char buf[64];
        snprintf(buf, sizeof(buf), "%llu", (unsigned long long)val);
        return fastlang_string_create_from_ptr(buf);
    } else if constexpr (std::is_floating_point_v<Decayed>) {
        char buf[64];
        snprintf(buf, sizeof(buf), "%g", (double)val);
        return fastlang_string_create_from_ptr(buf);
    } else if constexpr (fastlang_has_as_str<Decayed>::value) {
        return const_cast<Decayed&>(val).as_str();
    } else if constexpr (has_display<Decayed>::value) {
        return fastlang_string_create_from_ptr(const_cast<Decayed&>(val).display());
    } else if constexpr (std::is_same_v<Decayed, char32_t>) {
        char32_t single[2] = {val, 0};
        return fastlang_uchar_to_utf8(single);
    } else if constexpr (std::is_same_v<Decayed, const char32_t*> || std::is_same_v<Decayed, char32_t*>) {
        return fastlang_uchar_to_utf8(val);
    } else if constexpr (std::is_pointer_v<Decayed>) {
        if (!val) return fastlang_string_create_from_ptr("None");
        return fastlang_as_str(*val);
    } else {
        return fastlang_string_create_from_ptr("[object]");
    }
}

template <typename T>
inline char* fastlang_as_str(T* ptr) {
    if (!ptr) return fastlang_string_create_from_ptr("None");
    if constexpr (std::is_same_v<T, char32_t> || std::is_same_v<T, const char32_t>) {
        return fastlang_uchar_to_utf8(ptr);
    } else {
        return fastlang_as_str(*ptr);
    }
}

template <typename T>
inline char* fastlang_to_str(const T& val) {
    return fastlang_as_str(val);
}

template <typename T, typename = void>
struct has_tag_member : std::false_type {};

template <typename T>
struct has_tag_member<T, std::void_t<decltype(std::declval<T>().tag)>> : std::true_type {};

template <typename Target, typename Candidate>
bool fastlang_match_eq(const Target& target, const Candidate& candidate) {
    if constexpr (has_tag_member<Target>::value && std::is_invocable_r_v<Target, Candidate>) {
        return target.tag == candidate().tag;
    } else if constexpr (has_tag_member<Target>::value && has_tag_member<Candidate>::value) {
        return target.tag == candidate.tag;
    } else if constexpr (std::is_invocable_r_v<Target, Candidate>) {
        return target == candidate();
    } else {
        return target == candidate;
    }
}

namespace fast_std {
    template <typename T> struct iterator;
    template <typename T> inline iterator<T> fastlang_array_iter(fast_std::array<T> arr);
}

template <typename T, typename = void> struct has_iter_fn : std::false_type {};
template <typename T> struct has_iter_fn<T, std::void_t<decltype(std::declval<T>().iter())>> : std::true_type {};

template <typename T, typename = void> struct has_iterator_fn : std::false_type {};
template <typename T> struct has_iterator_fn<T, std::void_t<decltype(std::declval<T>().iterator())>> : std::true_type {};

template <typename T, typename = void> struct has_ptr_iter_fn : std::false_type {};
template <typename T> struct has_ptr_iter_fn<T, std::void_t<decltype(std::declval<T>()->iter())>> : std::true_type {};

template <typename T>
inline auto fastlang_get_iter(T&& col) {
    using Decayed = std::decay_t<T>;
    if constexpr (std::is_pointer_v<Decayed>) {
        return fast_std::fastlang_array_iter(col);
    } else if constexpr (has_iter_fn<Decayed>::value) {
        return col.iter();
    } else if constexpr (has_iterator_fn<Decayed>::value) {
        return col.iterator();
    } else if constexpr (has_ptr_iter_fn<Decayed>::value) {
        return col->iter();
    } else {
        return col;
    }
}
template <typename T, size_t N>
inline auto fastlang_get_iter(T (&arr)[N]) {
    return fast_std::fastlang_array_iter(static_cast<T*>(arr));
}

template <typename T = void>
struct fastlang_spread_acc {
    T* data = nullptr;
    size_t capacity = 0;
    size_t length = 0;

    void ensure_capacity(size_t needed) {
        if (needed <= capacity) return;
        size_t new_cap = (capacity == 0) ? 8 : (capacity * 2);
        while (new_cap < needed) new_cap *= 2;
        size_t new_bytes = fastlang_checked_add(sizeof(size_t), fastlang_checked_mul(fastlang_checked_add(new_cap, 1), sizeof(T)));
        void* new_mem = fast_alloc(new_bytes);
        if (!new_mem) return;
        size_t* raw = reinterpret_cast<size_t*>(new_mem);
        raw[0] = length;
        T* new_data = reinterpret_cast<T*>(raw + 1);
        if (data) {
            for (size_t i = 0; i < length; ++i) {
                new (&new_data[i]) T(std::move(data[i]));
                data[i].~T();
            }
            size_t* old_raw = reinterpret_cast<size_t*>(data) - 1;
            fast_free(old_raw);
        }
        data = new_data;
        capacity = new_cap;
    }

    template <typename U>
    void push_one(const U& x) {
        ensure_capacity(length + 1);
        if (data) {
            new (&data[length]) T(static_cast<T>(x));
            length += 1;
            (reinterpret_cast<size_t*>(data) - 1)[0] = length;
        }
    }

    template <typename C>
    void push_spread(const C& c) {
        if constexpr (std::is_pointer_v<std::decay_t<C>>) {
            if (c) {
                size_t len = fastlang_array_len(c);
                ensure_capacity(length + len);
                for (size_t i = 0; i < len; ++i) {
                    new (&data[length]) T(static_cast<T>(c[i]));
                    length += 1;
                }
                if (data) {
                    (reinterpret_cast<size_t*>(data) - 1)[0] = length;
                }
            }
        } else {
            for (auto&& x : c) {
                push_one(x);
            }
        }
    }

    fast_std::array<T> to_array() {
        if (!data || length == 0) {
            if (data) {
                size_t* raw = reinterpret_cast<size_t*>(data) - 1;
                fast_free(raw);
                data = nullptr;
            }
            return fastlang_array_alloc<T>(0);
        }
        data[length] = T();
        T* res = data;
        data = nullptr;
        capacity = 0;
        length = 0;
        return res;
    }

    fast_std::array<T> to_slice() {
        return to_array();
    }

    ~fastlang_spread_acc() {
        if (data) {
            for (size_t i = 0; i < length; ++i) {
                data[i].~T();
            }
            size_t* raw = reinterpret_cast<size_t*>(data) - 1;
            fast_free(raw);
        }
    }
};

template <typename T>
struct fastlang_spread_t {
    T value;
};

template <typename T>
inline auto fastlang_spread(T&& value) {
    return fastlang_spread_t<std::decay_t<T>>{std::forward<T>(value)};
}

template <typename T, typename U>
inline void fastlang_push_variadic_arg(fastlang_spread_acc<T>& acc, const U& value) {
    acc.push_one(value);
}

template <typename T, typename U>
inline void fastlang_push_variadic_arg(
    fastlang_spread_acc<T>& acc,
    const fastlang_spread_t<U>& value
) {
    acc.push_spread(value.value);
}

template<typename T, typename = void>
struct fastlang_type_default_helper {
    static T get() { return T{}; }
};
template<typename T>
struct fastlang_type_default_helper<T, std::void_t<decltype(T::fastlang_handle_default())>> {
    static T get() { return T::fastlang_handle_default(); }
};
template<typename T>
inline T fastlang_type_default() {
    return fastlang_type_default_helper<T>::get();
}
"#.to_string()
}

/// Removes a `#ifndef`-guarded block starting at `start`, including its
/// closing `#endif` (unlike `remove_section`, whose end marker is exclusive).
fn remove_guarded_block(output: &mut String, start: &str) {
    if let Some(start_index) = output.find(start)
        && let Some(end_relative) = output[start_index..].find("#endif")
    {
        let end_index = start_index + end_relative + "#endif".len();
        output.replace_range(start_index..end_index, "");
    }
}

fn remove_section(output: &mut String, start: &str, end: &str) {
    if let Some(start_index) = output.find(start)
        && let Some(end_relative) = output[start_index..].find(end)
    {
        let end_index = start_index + end_relative;
        output.replace_range(start_index..end_index, "");
    }
}

pub fn generate_runtime_header(used: &BTreeSet<CppRuntimeHelper>) -> String {
    if used.is_empty() {
        return String::new();
    }
    let mut expanded = used.clone();
    let mut pending: Vec<_> = used.iter().copied().collect();
    while let Some(helper) = pending.pop() {
        for dependency in helper.dependencies() {
            if expanded.insert(*dependency) {
                pending.push(*dependency);
            }
        }
    }

    let mut output = full_runtime_header();
    if !expanded.contains(&CppRuntimeHelper::FnPtr) {
        remove_section(
            &mut output,
            "template <typename Ret, typename... Args>\nstruct fastlang_fn_ptr {",
            "using type = const char*;",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::StrBuf) {
        remove_section(
            &mut output,
            "struct fastlang_strbuf {",
            "template <typename T>\ninline void fastlang_array_free",
        );
    }
    // ArrayString must be pruned before Primitive/Copy/Equality: its removal
    // ranges end at markers (`struct fastlang_unit_t`, `has_tag_member`,
    // `fastlang_array_partial_equal`) that those later passes may delete,
    // which would silently skip the removal and leave orphaned code.
    if !expanded.contains(&CppRuntimeHelper::ArrayString) {
        // Remove only the `FASTLANG_ALLOC_DEFINED` guard block
        // (`fast_alloc`/`fast_free`). The previous range ran to
        // `using type = const char*;` and also deleted `fastlang_fn_ptr`,
        // breaking function pointers in programs without arrays/strings.
        remove_guarded_block(&mut output, "#ifndef FASTLANG_ALLOC_DEFINED");
        remove_section(
            &mut output,
            "template <typename T>\ninline T* fastlang_array_alloc",
            "\nstruct fastlang_unit_t",
        );
        remove_section(
            &mut output,
            "namespace fast_std {\ntemplate <typename T>\nbool fastlang_array_partial_equal",
            "template <typename T, typename = void>\nstruct has_tag_member",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::Primitive) {
        remove_section(
            &mut output,
            "struct fastlang_unit_t {",
            "template <typename T, typename = void>\nstruct has_copy",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::Copy) {
        remove_section(
            &mut output,
            "template <typename T, typename = void>\nstruct has_copy",
            "namespace fast_std {\ntemplate <typename T>\nbool fastlang_array_partial_equal",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::Equality) {
        remove_section(
            &mut output,
            "template <typename A, typename B>\ninline bool fastlang_eq",
            "#ifndef FASTLANG_HAS_DISPLAY_DEFINED",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::MatchEq) {
        remove_section(
            &mut output,
            "template <typename T, typename = void>\nstruct has_tag_member",
            "namespace fast_std {\n    template <typename T> struct iterator;",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::Iterator) {
        remove_section(
            &mut output,
            "namespace fast_std {\n    template <typename T> struct iterator;",
            "template <typename T = void>\nstruct fastlang_spread_acc",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::Spread) {
        remove_section(
            &mut output,
            "template <typename T = void>\nstruct fastlang_spread_acc",
            "template<typename T, typename = void>\nstruct fastlang_type_default_helper",
        );
    }
    if !expanded.contains(&CppRuntimeHelper::TypeDefault)
        && let Some(start) = output
            .find("template<typename T, typename = void>\nstruct fastlang_type_default_helper")
    {
        output.truncate(start);
    }
    output = output.replace(
        "#pragma once\n",
        "#ifndef FASTLANG_RUNTIME_HPP\n#define FASTLANG_RUNTIME_HPP\n",
    );
    output.push_str("\n#endif // FASTLANG_RUNTIME_HPP\n");
    output
}

#[cfg(test)]
mod h3_overflow_tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn checked_helpers_source() -> String {
        let header = full_runtime_header();
        let start = header
            .find("static inline size_t fastlang_checked_add")
            .expect("checked add helper is present in the C++ runtime header");
        let end = header[start..]
            .find("template <typename Ret")
            .map(|offset| start + offset)
            .expect("checked helpers end before the function-pointer template");
        header[start..end].to_string()
    }

    fn compile_harness(name: &str, source: &str) -> (PathBuf, PathBuf) {
        let compiler = std::env::var("CXX").unwrap_or_else(|_| "g++".to_string());
        let dir = std::env::temp_dir().join(format!(
            "lamac_h3_{}_{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create harness directory");
        let source_path = dir.join("harness.cpp");
        let exe_path = dir.join(if cfg!(windows) {
            "harness.exe"
        } else {
            "harness"
        });
        fs::write(&source_path, source).expect("write harness source");
        let output = Command::new(compiler)
            .args(["-std=c++17", "-O0", "-o"])
            .arg(&exe_path)
            .arg(&source_path)
            .output()
            .expect("run C++ compiler");
        assert!(
            output.status.success(),
            "C++ harness compile failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        (dir, exe_path)
    }

    fn assert_case(exe: &Path, case: &str, expect_success: bool) {
        let output = Command::new(exe).arg(case).output().expect("run harness");
        assert_eq!(
            output.status.success(),
            expect_success,
            "case '{case}' produced unexpected status {:?} (stderr: {})",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn h3_checked_size_helpers_reject_overflow() {
        let helpers = checked_helpers_source();
        let source = format!(
            "#include <cstddef>\n#include <cstdio>\n#include <cstdlib>\n#include <cstring>\n{helpers}\nint main(int argc, char **argv) {{\n    if (argc != 2) return 2;\n    if (strcmp(argv[1], \"add_wrap\") == 0) {{\n        volatile size_t a = (size_t)-1;\n        volatile size_t b = 1;\n        return (int)(fastlang_checked_add(a, b) & 1);\n    }}\n    if (strcmp(argv[1], \"concat_wrap\") == 0) {{\n        volatile size_t a = (size_t)-1 - 1;\n        volatile size_t b = 2;\n        return (int)(fastlang_checked_add(a, b) & 1);\n    }}\n    if (strcmp(argv[1], \"mul_elem\") == 0) {{\n        volatile size_t a = (size_t)4;\n        volatile size_t b = (size_t)-1 / 4 + 1;\n        return (int)(fastlang_checked_mul(a, b) & 1);\n    }}\n    if (strcmp(argv[1], \"mul_sizemax\") == 0) {{\n        volatile size_t a = (size_t)-1;\n        volatile size_t b = 2;\n        return (int)(fastlang_checked_mul(a, b) & 1);\n    }}\n    if (strcmp(argv[1], \"ok_add\") == 0) return fastlang_checked_add(1, 2) == 3 ? 0 : 1;\n    if (strcmp(argv[1], \"ok_mul\") == 0) return fastlang_checked_mul(3, 4) == 12 ? 0 : 1;\n    if (strcmp(argv[1], \"ok_mul_zero\") == 0) return fastlang_checked_mul(0, (size_t)-1) == 0 ? 0 : 1;\n    return 2;\n}}\n"
        );
        let (dir, exe) = compile_harness("cpp_checked", &source);
        for case in ["add_wrap", "concat_wrap", "mul_elem", "mul_sizemax"] {
            assert_case(&exe, case, false);
        }
        for case in ["ok_add", "ok_mul", "ok_mul_zero"] {
            assert_case(&exe, case, true);
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
