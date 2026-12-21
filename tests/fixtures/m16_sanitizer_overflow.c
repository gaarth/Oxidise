#include <limits.h>

int main(void) {
    volatile int input = INT_MAX;
    volatile int result = input + 1;
    (void)result;
    return 0;
}
