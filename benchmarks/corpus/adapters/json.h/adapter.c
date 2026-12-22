#include "json.h"

int parse_number(const char *input) {
    struct json_value_s *value = json_parse(input, strlen(input));
    if (!value) return -1;
    struct json_number_s *number = json_value_as_number(value);
    int result = number ? atoi(number->number) : -1;
    free(value);
    return result;
}
