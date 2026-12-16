// A linker observer for wl-kbptr v0.4.1. Return the detector's rectangles
// before the interactive label picker opens. Never use this for timing.
#include "target_detection.h"
#include <stdio.h>
#include <stdlib.h>

int __real_compute_target_from_img_buffer(void *, uint32_t, uint32_t, uint32_t,
                                          enum wl_shm_format,
                                          enum wl_output_transform, struct rect,
                                          struct rect **);

int __wrap_compute_target_from_img_buffer(void *pixels, uint32_t height,
                                          uint32_t width, uint32_t stride,
                                          enum wl_shm_format format,
                                          enum wl_output_transform transform,
                                          struct rect region,
                                          struct rect **items) {
  int count = __real_compute_target_from_img_buffer(
      pixels, height, width, stride, format, transform, region, items);
  if (count < 0)
    exit(1);
  putchar('[');
  for (int i = 0; i < count; ++i) {
    struct rect r = (*items)[i];
    printf("%s[%d,%d,%d,%d]", i ? "," : "", r.x, r.y, r.w, r.h);
  }
  puts("]");
  exit(0);
}
