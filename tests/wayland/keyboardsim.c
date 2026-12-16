#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include <xkbcommon/xkbcommon.h>
static const struct wl_message kmeth[] = {{"keymap", "uhu", NULL},
                                          {"key", "uuu", NULL},
                                          {"modifiers", "uuuu", NULL},
                                          {"destroy", "", NULL}};
static const struct wl_interface keyb = {
    "zwp_virtual_keyboard_v1", 1, 4, kmeth, 0, NULL};
static const struct wl_interface *t[] = {&wl_seat_interface, &keyb};
static const struct wl_message manager[] = {
    {"create_virtual_keyboard", "on", t}};
static const struct wl_interface kbman = {
    "zwp_virtual_keyboard_manager_v1", 1, 1, manager, 0, NULL};
static struct wl_proxy *mgr;
static struct wl_seat *seat;
static void global(void *d, struct wl_registry *r, uint32_t name,
                   const char *iface, uint32_t v) {
  if (!strcmp(iface, kbman.name))
    mgr = wl_registry_bind(r, name, &kbman, 1);
  if (!strcmp(iface, "wl_seat"))
    seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
}
static void unreg(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener reg = {global, unreg};
int main(int argc, char **argv) {
  if (argc != 2 || strcmp(argv[1], "lab") || !getenv("XDG_RUNTIME_DIR") ||
      strcmp(getenv("XDG_RUNTIME_DIR"), "/tmp/rt") ||
      access("/dev/input", F_OK) == 0)
    return 5;
  struct wl_display *d = wl_display_connect("wayland-1");
  if (!d)
    return 6;
  struct wl_registry *r = wl_display_get_registry(d);
  wl_registry_add_listener(r, &reg, NULL);
  wl_display_roundtrip(d);
  if (!mgr || !seat)
    return 2;
  struct wl_proxy *kb = wl_proxy_marshal_flags(mgr, 0, &keyb, 1, 0, seat, NULL);
  struct xkb_context *ctx = xkb_context_new(0);
  struct xkb_keymap *map = xkb_keymap_new_from_names(
      ctx, &(struct xkb_rule_names){.layout = "pl"}, 0);
  char *txt = xkb_keymap_get_as_string(map, 1);
  int fd = memfd_create("keys", MFD_CLOEXEC);
  size_t len = strlen(txt) + 1;
  if (write(fd, txt, len) != (int)len)
    return 3;
  wl_proxy_marshal(kb, 0, 1, fd, (uint32_t)len);
  wl_display_roundtrip(d);
  char *chars = "!1234567890-= #qwertyuiop[]@ asdfghjkl;'\x60 \\zxcvbnm,./";
  char buf[256];
  while (fgets(buf, sizeof buf, stdin)) {
    for (char *p = buf; *p && *p != '\n'; p++) {
      int hold = (*p == 'J' || *p == 'K');
      if (hold)
        *p += 32;
      char *pos = strchr(chars, *p);
      if (!pos && *p != '%' && *p != '^' && *p != '~' && *p != '<' && *p != '>')
        return 4;
      for (int j = 1; j >= 0; j--) {
        struct timespec ts;
        clock_gettime(CLOCK_MONOTONIC, &ts);
        wl_proxy_marshal(kb, 1,
                         (uint32_t)(ts.tv_sec * 1000 + ts.tv_nsec / 1000000),
                         (uint32_t)(*p == '%'   ? 66
                                    : *p == '^' ? 110
                                    : *p == '~' ? 57
                                    : *p == '>' ? 108
                                    : *p == '<' ? 103
                                                : pos - chars + 1),
                         j);
        wl_display_roundtrip(d);
        usleep(hold && j ? 830000 : 29000);
      }
    }
  }
  wl_proxy_marshal_flags(kb, 3, NULL, 1, WL_MARSHAL_FLAG_DESTROY);
  wl_display_roundtrip(d);
  wl_display_disconnect(d);
}
