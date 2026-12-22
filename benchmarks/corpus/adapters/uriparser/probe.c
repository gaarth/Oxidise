#include <assert.h>
#include <string.h>
#include <uriparser/Uri.h>

int main(void) {
    char output[64];
    const char *end = uriEscapeA("a b/%", output, URI_FALSE, URI_FALSE);
    assert(end == output + strlen(output));
    assert(strcmp(output, "a%20b%2F%25") == 0);
    assert(uriUnescapeInPlaceA(output) == output + 5);
    assert(strcmp(output, "a b/%") == 0);
    return 0;
}
