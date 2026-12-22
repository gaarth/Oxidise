#include <assert.h>
#include <string.h>
#include "miniz.h"

int main(void) {
    const unsigned char input[] = "repeat repeat repeat repeat";
    unsigned char compressed[128], output[128];
    mz_ulong compressed_size = sizeof compressed, output_size = sizeof output;
    assert(mz_compress(compressed, &compressed_size, input, sizeof input) == MZ_OK);
    assert(mz_uncompress(output, &output_size, compressed, compressed_size) == MZ_OK);
    assert(output_size == sizeof input && memcmp(output, input, sizeof input) == 0);
    output_size = 1;
    assert(mz_uncompress(output, &output_size, compressed, compressed_size) == MZ_BUF_ERROR);
    return 0;
}
