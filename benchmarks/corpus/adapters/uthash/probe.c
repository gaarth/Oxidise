#include <assert.h>

int lookup_item(int key);

int main(void) {
    assert(lookup_item(2) == 10);
    assert(lookup_item(7) == 20);
    assert(lookup_item(9) == -1);
    return 0;
}
