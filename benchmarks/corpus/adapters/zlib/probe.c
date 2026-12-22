#include <assert.h>
#include "zlib.h"

int main(void) {
    const Bytef input[] = "123456789";
    assert(adler32(1, input, 9) == 0x091e01deUL);
    assert(crc32(0, input, 9) == 0xcbf43926UL);
    uLong prefix = crc32(0, input, 4);
    assert(crc32(prefix, input + 4, 5) == 0xcbf43926UL);
    return 0;
}
