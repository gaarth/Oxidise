#include <assert.h>
#include "hashmap.h"

static uint64_t key_hash(const void *key, uint64_t seed_a, uint64_t seed_b) {
    (void)key;
    return seed_a ^ seed_b;
}

static int key_compare(const void *a, const void *b, void *data) {
    (void)data;
    return *(const int *)a != *(const int *)b;
}

int main(void) {
    struct hashmap *map = hashmap_new(sizeof(int), 0, 1, 2, key_hash,
                                      key_compare, NULL, NULL);
    assert(map);
    int first = 3, second = 7, missing = 9;
    hashmap_set(map, &first);
    hashmap_set(map, &second);
    assert(hashmap_count(map) == 2);
    assert(*(const int *)hashmap_get(map, &second) == second);
    assert(!hashmap_get(map, &missing));
    assert(*(const int *)hashmap_delete(map, &first) == first);
    assert(hashmap_count(map) == 1 && !hashmap_get(map, &first));
    hashmap_free(map);
    return 0;
}
