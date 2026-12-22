#include <assert.h>
#include <string.h>
#include "cJSON.h"

int main(void) {
    cJSON *object = cJSON_Parse("{\"name\":\"test\",\"values\":[4,7]}");
    assert(cJSON_IsObject(object));
    cJSON *values = cJSON_GetObjectItemCaseSensitive(object, "values");
    assert(cJSON_GetArraySize(values) == 2);
    assert(cJSON_GetArrayItem(values, 1)->valueint == 7);
    char *printed = cJSON_PrintUnformatted(object);
    assert(printed && strstr(printed, "\"name\":\"test\""));
    cJSON_free(printed);
    cJSON_Delete(object);
    assert(cJSON_Parse("{") == NULL);
    return 0;
}
