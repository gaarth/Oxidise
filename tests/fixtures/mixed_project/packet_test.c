#include "packet.h"

int main(void) {
    struct packet sample = {3, 39};
    return packet_value(&sample) != 42 || packet_value(0) != 0;
}
