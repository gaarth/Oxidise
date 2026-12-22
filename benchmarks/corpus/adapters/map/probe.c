#include <assert.h>
#include "map.h"

int main(void) {
    map_int_t values;
    map_init(&values);
    assert(map_set(&values, "a", 4) == 0);
    assert(map_set(&values, "b", 7) == 0);
    assert(*map_get(&values, "b") == 7);
    assert(map_set(&values, "b", 9) == 0);
    assert(*map_get(&values, "b") == 9);
    map_remove(&values, "a");
    assert(map_get(&values, "a") == NULL);
    map_deinit(&values);
    return 0;
}
