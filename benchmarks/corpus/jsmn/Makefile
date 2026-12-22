OXIDISE_SOURCE ?= .

ifeq ($(OXIDISE_USE_RUST),1)
    implementation = $(OXIDISE_RUST_LIBRARY)
else
    implementation = jsmn.o
endif

jsmn-test: $(OXIDISE_SOURCE)/test/tests.c $(implementation)
	$(CC) $(CFLAGS) $(LDFLAGS) $^ -DJSMN_HEADER -lm -ldl -lpthread -o $@

# JSMN_HEADER applies only to the tests. Compile the C implementation separately.
jsmn.o: $(OXIDISE_SOURCE)/jsmn.c $(OXIDISE_SOURCE)/jsmn.h
	$(CC) $(CFLAGS) -c $< -o $@

.PHONY: check check-rust
check: jsmn-test
	./jsmn-test
check-rust: check
