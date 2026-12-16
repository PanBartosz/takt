// Nested lab only. Match xdg_wm_base v5 advertised by the headless Sway parent.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdarg.h>
#include <string.h>
#include <wayland-client.h>
struct wl_proxy *wl_proxy_marshal_flags(struct wl_proxy *p, uint32_t op,
                                        const struct wl_interface *i,
                                        uint32_t v, uint32_t f, ...) {
  void *args = __builtin_apply_args();
  typeof(&wl_proxy_marshal_flags) orig =
      dlsym(RTLD_NEXT, "wl_proxy_marshal_flags");
  if (i && !strcmp(i->name, "xdg_wm_base") && v > 5 &&
      !strcmp(wl_proxy_get_class(p), "wl_registry")) {
    va_list ap;
    va_start(ap, f);
    uint32_t id = va_arg(ap, uint32_t);
    va_end(ap);
    return orig(p, op, i, 5, f, id, i->name, (uint32_t)5, NULL);
  }
  __builtin_return(__builtin_apply((void (*)())orig, args, 192));
}
