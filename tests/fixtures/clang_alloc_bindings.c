#include <stddef.h>
#include <stdlib.h>

void allocate(size_t count) {
    int *initialized = (int *)malloc(count);
    int *assigned;
    assigned = (calloc(count, sizeof(int)));
    free(initialized);
    free(assigned);
}

void *resize(void *original, size_t count) {
    void *resized = realloc(original, count);
    return resized;
}

void *unbound(size_t count) {
    return malloc(count);
}

void *after_narrowing_cast(size_t count) {
    void *converted = (void *)(unsigned short)malloc(count);
    return converted;
}
