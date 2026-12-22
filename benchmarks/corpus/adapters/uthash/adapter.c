#include "src/uthash.h"

struct item {
    int key;
    int value;
    UT_hash_handle hh;
};

int lookup_item(int key) {
    struct item *table = NULL;
    struct item first = {.key = 2, .value = 10};
    struct item second = {.key = 7, .value = 20};
    struct item *found, *current, *temporary;
    HASH_ADD_INT(table, key, &first);
    HASH_ADD_INT(table, key, &second);
    HASH_FIND_INT(table, &key, found);
    int result = found ? found->value : -1;
    HASH_ITER(hh, table, current, temporary) {
        HASH_DEL(table, current);
    }
    return result;
}
