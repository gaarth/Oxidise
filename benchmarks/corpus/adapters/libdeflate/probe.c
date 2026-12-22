#include <assert.h>
#include "libdeflate.h"

int main(void) {
    const char *input = "123456789";
    assert(libdeflate_adler32(1, input, 9) == 0x091e01deU);
    assert(libdeflate_crc32(0, input, 9) == 0xcbf43926U);
    uint32_t prefix = libdeflate_crc32(0, input, 4);
    assert(libdeflate_crc32(prefix, input + 4, 5) == 0xcbf43926U);
    return 0;
}
