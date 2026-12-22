#include <assert.h>
#include <stdlib.h>
#include "microui.h"

int main(void) {
    mu_Context *context = malloc(sizeof *context);
    assert(context);
    mu_init(context);
    mu_Id id = mu_get_id(context, "button", 6);
    assert(id == mu_get_id(context, "button", 6));
    assert(id != mu_get_id(context, "slider", 6));
    context->clip_stack.items[0] = mu_rect(0, 0, 100, 100);
    context->clip_stack.idx = 1;
    assert(mu_check_clip(context, mu_rect(200, 200, 4, 4)) == MU_CLIP_ALL);
    assert(mu_check_clip(context, mu_rect(10, 10, 4, 4)) == 0);
    free(context);
    return 0;
}
