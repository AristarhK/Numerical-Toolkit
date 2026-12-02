#ifndef NTK_SDK_H
#define NTK_SDK_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

#define NTK_ABI_V1 1u
/* x86_64, platform C calling convention. The caller retains the input. */
uint32_t ntk_abi_version(void);
/* data points to len readable UTF-8 bytes. Input needs no trailing NUL.
 * Returns a library-owned NUL-terminated UTF-8 JSON success or error reply.
 * Copy or consume it before freeing it once with ntk_free_v1. */
char *ntk_execute_v1(const uint8_t *data, size_t len);
/* NULL is accepted. Never pass a request buffer or a previously freed reply. */
void ntk_free_v1(char *response);

#ifdef __cplusplus
}
#endif
#endif
