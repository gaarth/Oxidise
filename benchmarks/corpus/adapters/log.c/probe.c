#include <assert.h>
#include <string.h>
#include "log.h"

static void collect(log_Event *event) {
    char *output = event->udata;
    vsnprintf(output, 40, event->fmt, event->ap);
}

int main(void) {
    char output[40] = {0};
    log_set_quiet(true);
    assert(log_add_callback(collect, output, LOG_INFO) == 0);
    log_debug("discarded");
    assert(output[0] == '\0');
    log_info("value %d", 7);
    assert(strcmp(output, "value 7") == 0);
    return 0;
}
