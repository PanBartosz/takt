//! Native wlr-layer-shell surface, empty pointer input region and a single
//! keyboard grab scoped to the visible overlay. No evdev/uinput access.
use crate::{
    capture::memory,
    desktop::{Monitor, Rect},
    render::{self, View},
};
use anyhow::{Context, Result, ensure};
use std::{
    os::fd::{AsFd, OwnedFd},
    thread,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region,
        wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
    },
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as Keyboards,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as VirtualKeyboard,
};
use wayland_protocols_wlr::{
    layer_shell::v1::client::{
        zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1 as Layers},
        zwlr_layer_surface_v1::{
            self as raw, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1 as LayerSurface,
        },
    },
    virtual_pointer::v1::client::{
        zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as Pointers,
        zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer,
    },
};

#[derive(Debug, Clone, Copy)]
pub struct Key {
    pub code: u32,
    pub down: bool,
    pub shift: bool,
    pub ctrl: bool,
}
impl Key {
    pub fn letter(self) -> Option<char> {
        match self.code {
            16..=25 => Some("qwertyuiop".as_bytes()[self.code as usize - 16] as char),
            30..=38 => Some("asdfghjkl".as_bytes()[self.code as usize - 30] as char),
            44..=50 => Some("zxcvbnm".as_bytes()[self.code as usize - 44] as char),
            _ => None,
        }
    }
}
#[derive(Default)]
pub struct Events {
    outputs: Vec<(String, wl_output::WlOutput)>,
    pub keys: Vec<Key>,
    mods: u32,
    map: Option<(OwnedFd, u32)>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pub closed: bool,
    pub frames: Vec<u64>,
}
delegate_noop!(Events: ignore Layers);
delegate_noop!(Events: ignore Keyboards);
delegate_noop!(Events: ignore VirtualKeyboard);
delegate_noop!(Events: ignore Pointers);
delegate_noop!(Events: ignore Pointer);
delegate_noop!(Events: ignore WpViewporter);
delegate_noop!(Events: ignore WpViewport);
delegate_noop!(Events: ignore wl_compositor::WlCompositor);
delegate_noop!(Events: ignore wl_region::WlRegion);
delegate_noop!(Events: ignore wl_surface::WlSurface);
delegate_noop!(Events: ignore wl_shm::WlShm);
delegate_noop!(Events: ignore wl_shm_pool::WlShmPool);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Events {
    fn event(
        s: &mut Self,
        r: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        h: &QueueHandle<Self>,
    ) {
        match e {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == "wl_output" && version >= 4 => {
                r.bind::<wl_output::WlOutput, _, _>(name, 4, h, name);
            }
            wl_registry::Event::GlobalRemove { name }
                if s.outputs
                    .iter()
                    .any(|(_, o)| o.data::<u32>() == Some(&name)) =>
            {
                s.outputs.retain(|(_, o)| o.data::<u32>() != Some(&name));
                s.closed = true;
            }
            _ => {}
        }
    }
}
impl Dispatch<wl_output::WlOutput, u32> for Events {
    fn event(
        s: &mut Self,
        o: &wl_output::WlOutput,
        e: wl_output::Event,
        _: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = e {
            s.outputs.push((name, o.clone()))
        }
    }
}
impl Dispatch<wl_buffer::WlBuffer, ()> for Events {
    fn event(
        _: &mut Self,
        b: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        b.destroy()
    }
}
impl Dispatch<wl_callback::WlCallback, u64> for Events {
    fn event(
        s: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        token: &u64,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.frames.push(*token)
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for Events {
    fn event(
        s: &mut Self,
        o: &wl_seat::WlSeat,
        e: wl_seat::Event,
        _: &(),
        _: &Connection,
        h: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(c),
        } = e
        {
            if c.contains(wl_seat::Capability::Keyboard) {
                if s.keyboard.is_none() {
                    s.keyboard = Some(o.get_keyboard(h, ()))
                }
            } else if let Some(k) = s.keyboard.take() {
                k.release();
                s.closed = true
            }
        }
    }
}
impl Dispatch<wl_keyboard::WlKeyboard, ()> for Events {
    fn event(
        s: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        e: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            wl_keyboard::Event::Keymap {
                format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
                fd,
                size,
            } => s.map = Some((fd, size)),
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(a),
                ..
            } => s.keys.push(Key {
                code: key,
                down: a == wl_keyboard::KeyState::Pressed,
                shift: s.mods & 1 != 0,
                ctrl: s.mods & 4 != 0,
            }),
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => s.mods = mods_depressed,
            wl_keyboard::Event::Leave { .. } => s.mods = 0,
            _ => {}
        }
    }
}
impl Dispatch<LayerSurface, ()> for Events {
    fn event(
        s: &mut Self,
        o: &LayerSurface,
        e: raw::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            raw::Event::Configure { serial, .. } => o.ack_configure(serial),
            raw::Event::Closed => s.closed = true,
            _ => {}
        }
    }
}

struct Overlay {
    badges: crate::badges::Layout,
    rect: Rect,
    scale: f64,
    wl: wl_surface::WlSurface,
    layer: LayerSurface,
    vp: WpViewport,
}
impl Drop for Overlay {
    fn drop(&mut self) {
        self.vp.destroy();
        self.layer.destroy();
        self.wl.destroy()
    }
}
pub struct Platform {
    pub conn: Connection,
    pub queue: EventQueue<Events>,
    pub state: Events,
    composer: wl_compositor::WlCompositor,
    viewports: WpViewporter,
    shm: wl_shm::WlShm,
    layers: Layers,
    pointer: Pointer,
    seat: wl_seat::WlSeat,
    keyboards: Option<Keyboards>,
    overlays: Vec<Overlay>,
    extent: Rect,
    epoch: Instant,
}
impl Platform {
    pub fn connect() -> Result<Self> {
        let conn = Connection::connect_to_env()?;
        let (g, mut queue) = registry_queue_init::<Events>(&conn)?;
        let h = queue.handle();
        let mut state = Events::default();
        let layers = g.bind(&h, 2..=4, ())?;
        let viewports = g.bind(&h, 1..=1, ())?;
        let composer = g.bind(&h, 4..=4, ())?;
        let shm = g.bind(&h, 1..=1, ())?;
        let seat: wl_seat::WlSeat = g.bind(&h, 5..=7, ())?;
        let pointers: Pointers = g.bind(&h, 1..=2, ())?;
        let keyboards = g.bind(&h, 1..=1, ()).ok();
        let pointer = pointers.create_virtual_pointer(Some(&seat), &h, ());
        for global in g.contents().clone_list() {
            if global.interface == "wl_output" && global.version >= 4 {
                g.registry()
                    .bind::<wl_output::WlOutput, _, _>(global.name, 4, &h, global.name);
            }
        }
        queue.roundtrip(&mut state)?;
        Ok(Self {
            conn,
            queue,
            state,
            composer,
            viewports,
            shm,
            layers,
            pointer,
            seat,
            keyboards,
            overlays: vec![],
            extent: Rect::default(),
            epoch: Instant::now(),
        })
    }
    fn sync(&mut self) -> Result<()> {
        self.queue.roundtrip(&mut self.state)?;
        Ok(())
    }
    pub fn close(&mut self) -> Result<()> {
        self.overlays.clear();
        self.conn.flush()?;
        Ok(())
    }
    pub fn open(&mut self, outputs: &[Monitor], selected: &[Monitor]) -> Result<()> {
        self.close()?;
        let h = self.queue.handle();
        let (x, y) = (
            outputs
                .iter()
                .map(|m| m.rect.x)
                .min()
                .context("missing output")?,
            outputs.iter().map(|m| m.rect.y).min().unwrap(),
        );
        self.extent = Rect::new(
            x,
            y,
            outputs.iter().map(|m| m.rect.right()).max().unwrap() - x,
            outputs.iter().map(|m| m.rect.bottom()).max().unwrap() - y,
        );
        for m in selected {
            let out = &self
                .state
                .outputs
                .iter()
                .find(|(n, _)| n == &m.name)
                .context("output not found")?
                .1;
            let wl = self.composer.create_surface(&h, ());
            let layer = self.layers.get_layer_surface(
                &wl,
                Some(out),
                Layer::Overlay,
                "takt".into(),
                &h,
                (),
            );
            layer.set_size(0, 0);
            layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
            layer.set_exclusive_zone(-1);
            let focus = selected.len() == 1 || m.focused;
            layer.set_keyboard_interactivity(if focus {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            });
            let vp = self.viewports.get_viewport(&wl, &h, ());
            vp.set_destination(m.rect.w, m.rect.h);
            let empty = self.composer.create_region(&h, ());
            wl.set_input_region(Some(&empty));
            empty.destroy();
            wl.commit();
            self.overlays.push(Overlay {
                badges: Default::default(),
                rect: m.rect,
                scale: m.scale,
                wl,
                layer,
                vp,
            });
        }
        self.sync()?;
        ensure!(self.state.keyboard.is_some(), "keyboard unavailable");
        Ok(())
    }
    pub fn render(&mut self, v: &View, frame: Option<u64>) -> Result<()> {
        let h = self.queue.handle();
        for overlay in &mut self.overlays {
            let r = overlay.rect;
            let (w, height) = if v.waiting {
                (1, 1)
            } else {
                (
                    (r.w as f64 * overlay.scale).round() as i32,
                    (r.h as f64 * overlay.scale).round() as i32,
                )
            };
            let len = w as usize * height as usize * 4;
            let (file, map) = memory(len)?;
            let pool = self.shm.create_pool(file.as_fd(), len as i32, &h, ());
            let b = pool.create_buffer(0, w, height, w * 4, wl_shm::Format::Argb8888, &h, ());
            pool.destroy();
            if !v.waiting {
                let surface = cairo::ImageSurface::create_for_data(
                    map,
                    cairo::Format::ARgb32,
                    w,
                    height,
                    w * 4,
                )?;
                let c = cairo::Context::new(&surface)?;
                c.scale(w as f64 / r.w as f64, height as f64 / r.h as f64);
                render::paint(&c, r, v, &mut overlay.badges)?;
                surface.flush();
            }
            overlay.wl.attach(Some(&b), 0, 0);
            overlay.wl.damage_buffer(0, 0, w, height);
            if let Some(id) = frame {
                overlay.wl.frame(&h, id);
            }
            if v.ring.is_some() {
                overlay
                    .layer
                    .set_keyboard_interactivity(KeyboardInteractivity::None)
            }
            overlay.wl.commit();
        }
        self.conn.flush()?;
        Ok(())
    }
    fn ms(&self) -> u32 {
        self.epoch.elapsed().as_millis() as u32
    }
    fn motion(&self, (x, y): (i32, i32)) -> Result<()> {
        let r = self.extent;
        ensure!(r.has((x, y)), "out-of-bounds pointer");
        self.pointer.motion_absolute(
            self.ms(),
            (x - r.x) as u32,
            (y - r.y) as u32,
            r.w as u32,
            r.h as u32,
        );
        self.pointer.frame();
        self.conn.flush()?;
        Ok(())
    }
    pub fn slide(&self, from: Option<(i32, i32)>, to: (i32, i32)) -> Result<()> {
        if let Some(p) = from
            && self.extent.has(p)
        {
            for i in 1..=6 {
                let t = 1. - (1. - i as f64 / 7.).powi(2);
                let at = |a: i32, b: i32| a + ((b - a) as f64 * t).round() as i32;
                self.motion((at(p.0, to.0), at(p.1, to.1)))?;
                thread::sleep(Duration::from_millis(6));
            }
        }
        self.motion(to)
    }
    fn button(&self, code: u32, down: bool) -> Result<()> {
        self.pointer.button(
            self.ms(),
            code,
            if down {
                wl_pointer::ButtonState::Pressed
            } else {
                wl_pointer::ButtonState::Released
            },
        );
        self.pointer.frame();
        self.conn.flush()?;
        Ok(())
    }
    /// Ask the actual terminal to resolve a link, including OSC 8, editor
    /// handlers and remote paths. No text injection and no layout change.
    pub fn ctrl_click(&self) -> Result<()> {
        let manager = self
            .keyboards
            .as_ref()
            .context("virtual keyboard unavailable")?;
        let (fd, size) = self
            .state
            .map
            .as_ref()
            .context("keyboard map unavailable")?;
        let kb = manager.create_virtual_keyboard(&self.seat, &self.queue.handle(), ());
        kb.keymap(1, fd.as_fd(), *size);
        kb.modifiers(4, 0, 0, 0);
        let result = self
            .conn
            .flush()
            .map_err(Into::into)
            .and_then(|_| self.click(272, false));
        kb.modifiers(0, 0, 0, 0);
        kb.destroy();
        self.conn.flush()?;
        result
    }
    pub fn click(&self, button: u32, double: bool) -> Result<()> {
        for i in 0..if double { 2 } else { 1 } {
            thread::sleep(Duration::from_millis(if i == 0 { 10 } else { 43 }));
            self.button(button, true)?;
            thread::sleep(Duration::from_millis(9));
            self.button(button, false)?;
        }
        Ok(())
    }
    pub fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        self.motion(from)?;
        thread::sleep(Duration::from_millis(38));
        self.button(272, true)?;
        thread::sleep(Duration::from_millis(42));
        let movement = self.slide(Some(from), to);
        thread::sleep(Duration::from_millis(45));
        self.button(272, false)?;
        movement
    }
    pub fn scroll(&self, horizontal: bool, delta: f64) -> Result<()> {
        let axis = if horizontal {
            wl_pointer::Axis::HorizontalScroll
        } else {
            wl_pointer::Axis::VerticalScroll
        };
        self.pointer.axis_source(wl_pointer::AxisSource::Continuous);
        self.pointer.axis(self.ms(), axis, delta);
        self.pointer.frame();
        self.conn.flush()?;
        Ok(())
    }
}
