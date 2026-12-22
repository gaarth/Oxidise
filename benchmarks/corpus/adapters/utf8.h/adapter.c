#include "utf8.h"

size_t text_length(const char *text) {
    return utf8len((const utf8_int8_t *)text);
}
