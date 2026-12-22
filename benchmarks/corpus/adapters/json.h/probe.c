#include <assert.h>

int parse_number(const char *input);

int main(void) {
    assert(parse_number("42") == 42);
    assert(parse_number("null") == -1);
    assert(parse_number("[") == -1);
    return 0;
}
