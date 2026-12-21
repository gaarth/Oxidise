int main(void) {
    volatile int input = 41;
    return input + 1 == 42 ? 0 : 1;
}
