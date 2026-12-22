OXIDISE_SOURCE ?= .
CC = clang

ifeq ($(OXIDISE_USE_RUST),1)
    IMPLEMENTATION = $(OXIDISE_RUST_LIBRARY)
else
    IMPLEMENTATION = packet.o
endif

packet.o: $(OXIDISE_SOURCE)/packet.c $(OXIDISE_SOURCE)/packet.h
	$(CC) $(CFLAGS) -c $< -o $@

packet-test: $(OXIDISE_SOURCE)/packet_test.c $(IMPLEMENTATION)
	$(CC) $(CFLAGS) $(LDFLAGS) $^ -lm -ldl -lpthread -o $@

.PHONY: check check-rust
check: packet-test
	./packet-test
check-rust: check
