/* Pruv: one tie order for Tesseract's qsort calls on every C library. */
#pragma once
#include <stddef.h>
#ifdef __cplusplus
extern "C"
#endif
void pruv_qsort(void *base, size_t nel, size_t width, int (*cmp)(const void *, const void *));
