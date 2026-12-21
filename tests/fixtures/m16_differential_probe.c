#include <stdio.h>

int main(void) {
    int input = getchar();
    if (input == EOF) {
        return 1;
    }
    return putchar((input + 1) & 255) == EOF;
}
