OXIDISE_SOURCE ?= .

ifeq ($(OXIDISE_USE_RUST),1)
    implementation = $(OXIDISE_RUST_LIBRARY)
else
    implementation = $(OXIDISE_SOURCE)/ini.c
endif

inih-test: $(OXIDISE_SOURCE)/tests/unittest.c $(implementation)
	$(CC) $(CFLAGS) $(LDFLAGS) $^ -lm -ldl -lpthread -o $@

.PHONY: check check-rust
check: inih-test
	cd "$(OXIDISE_SOURCE)/tests" && "$(abspath inih-test)" > "$(abspath test-output.txt)"
	diff -u "$(OXIDISE_SOURCE)/tests/baseline_multi.txt" test-output.txt
check-rust: check
