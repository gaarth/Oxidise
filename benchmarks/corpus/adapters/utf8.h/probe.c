#include <assert.h>
#include <stddef.h>

size_t text_length(const char *text);

int main(void) {
    assert(text_length("") == 0);
    assert(text_length("test") == 4);
    assert(text_length("\xc3\xa9" "\xf0\x9f\x8c\xb2") == 2);
    return 0;
}
