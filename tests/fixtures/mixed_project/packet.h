#ifndef PACKET_H
#define PACKET_H

struct packet {
    unsigned char tag;
    unsigned int value;
};

unsigned int packet_value(const struct packet *packet);

#endif
