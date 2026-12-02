#include "ntk.h"
#include <stdio.h>
#include <string.h>

/* Integrate x^2 on [0,2]. The same request works with all v1 bindings. */
int main(void) {
    const char request[] =
        "{\"version\":1,\"op\":\"study\",\"job\":{\"kind\":\"integrate\","
        "\"method\":\"simpson\",\"nodes\":[[0,0],[1,1],[2,4]]}}";
    if (ntk_abi_version() != NTK_ABI_V1) {
        fputs("Incompatible NTK ABI\n", stderr);
        return 1;
    }
    char *reply = ntk_execute_v1((const uint8_t *)request, strlen(request));
    if (!reply) return 1;
    puts(reply);
    ntk_free_v1(reply);
    return 0;
}
