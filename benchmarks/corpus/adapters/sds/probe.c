#include <assert.h>
#include <string.h>
#include "sds.h"

int main(void) {
    const char input[] = {'a', '\0', 'b'};
    sds text = sdsnewlen(input, sizeof input);
    assert(text && sdslen(text) == sizeof input);
    text = sdscat(text, "cd");
    assert(text && sdslen(text) == 5);
    assert(memcmp(text, "a\0bcd", 5) == 0);
    sdsrange(text, 2, -1);
    assert(strcmp(text, "bcd") == 0);
    sdsfree(text);
    return 0;
}
