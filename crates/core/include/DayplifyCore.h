#pragma once

#ifdef __cplusplus
extern "C" {
#endif

// Borrow a NUL-terminated UTF-8 JSON request for the duration of the call.
// Every non-null response belongs to the caller until dayplify_free.
char *dayplify_call(const char *request);
void dayplify_free(char *response);

#ifdef __cplusplus
}
#endif
