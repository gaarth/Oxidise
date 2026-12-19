#define INC(x) ((x) + 1)

struct point {
    int x;
    int y;
};

int demo(int n) {
    if (n > 0) {
        return INC(n);
    }
    return 0;
}
