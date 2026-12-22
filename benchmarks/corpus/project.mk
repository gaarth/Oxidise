OXIDISE_SOURCE ?= .
test_runner = timeout --kill-after=5s 30s

ifeq ($(OXIDISE_USE_RUST),1)
  implementation = $(OXIDISE_RUST_LIBRARY)
else
  implementation = $(addprefix $(OXIDISE_SOURCE)/,$(library_sources))
endif

corpus-test: $(addprefix $(OXIDISE_SOURCE)/,$(test_sources) $(c_support)) $(implementation)
	$(CC) $(project_flags) $(CPPFLAGS) $(CFLAGS) $(LDFLAGS) $^ -lm -ldl -lpthread -o $@

.PHONY: check check-rust
check: corpus-test
	$(test_command)
check-rust: check
