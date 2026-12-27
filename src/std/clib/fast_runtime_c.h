#ifndef FAST_RUNTIME_C_H
#define FAST_RUNTIME_C_H

/* Lama C99 runtime: minimal C standard includes plus Lama helpers.
 * User code should include this instead of <stdlib.h>/<string.h> directly. */

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* ------------------------------------------------------------------ */
/* Memory helpers                                                      */
/* ------------------------------------------------------------------ */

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

#endif /* FAST_RUNTIME_C_H */
