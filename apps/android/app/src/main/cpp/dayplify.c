#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "DayplifyCore.h"

// JNI strings use modified UTF-8. Byte arrays preserve supplementary Unicode
// characters in task titles, notes, attachment names and responses.
JNIEXPORT jbyteArray JNICALL
Java_com_wxriw_dayplify_Native_invoke(JNIEnv *env, jobject self, jbyteArray input) {
    (void)self;
    jsize length = (*env)->GetArrayLength(env, input);
    char *request = malloc((size_t)length + 1);
    if (!request) return NULL;
    (*env)->GetByteArrayRegion(env, input, 0, length, (jbyte *)request);
    request[length] = '\0';
    char *reply = dayplify_call(request);
    free(request);
    if (!reply) return NULL;
    size_t size = strlen(reply);
    jbyteArray result = size <= INT32_MAX ? (*env)->NewByteArray(env, (jsize)size) : NULL;
    if (result) (*env)->SetByteArrayRegion(env, result, 0, (jsize)size, (jbyte *)reply);
    dayplify_free(reply);
    return result;
}
