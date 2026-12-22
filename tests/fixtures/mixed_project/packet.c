#include "packet.h"

unsigned int packet_value(const struct packet *packet) {
    if (!packet) {
        return 0;
    }
    return packet->value + packet->tag;
}
