//! A short-lived Wayland connection, opened only after the accessibility
//! pass has identified regions requiring visual fallback. No file on disk.
use crate::{desktop::Rect, vision::Image};
use anyhow::{Context, Result, bail, ensure};
use memmap2::MmapMut;
use std::{
    fs::File,
    os::fd::{AsFd, AsRawFd, FromRawFd},
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool},
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self as raw, ZwlrScreencopyFrameV1 as Frame},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1 as Copier,
};

pub fn memory(length: usize) -> Result<(File, MmapMut)> {
    ensure!(
        length > 0 && length <= 512 * 1024 * 1024,
        "unsupported buffer size"
    );
    // SAFETY: this is a fresh, anonymous file with a single writer. During
    // capture Rust reads only after Ready; display buffers are never reused.
    let fd = unsafe {
        libc::memfd_create(
            c"takt".as_ptr(),
            libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
        )
    };
    if fd < 0 {
        bail!(std::io::Error::last_os_error())
    }
    let file = unsafe { File::from_raw_fd(fd) };
    file.set_len(length as u64)?;
    unsafe {
        libc::fcntl(
            fd,
            libc::F_ADD_SEALS,
            libc::F_SEAL_SHRINK | libc::F_SEAL_GROW,
        );
    }
    let map = unsafe { MmapMut::map_mut(&file)? };
    Ok((file, map))
}

pub struct Shot {
    map: MmapMut,
    stride: usize,
    width: usize,
    height: usize,
    pub bounds: Rect,
}
impl Shot {
    pub fn image(&self) -> Image<'_> {
        Image {
            pixels: &self.map,
            stride: self.stride,
            width: self.width,
            height: self.height,
        }
    }
    pub fn scale(&self) -> f64 {
        self.width as f64 / self.bounds.w as f64
    }
}
#[derive(Default)]
struct State {
    outputs: Vec<(String, wl_output::WlOutput)>,
    format: Option<(wl_shm::Format, u32, u32, u32)>,
    done: bool,
    inverted: bool,
    result: Option<bool>,
}
delegate_noop!(State: ignore Copier);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_buffer::WlBuffer);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(
        s: &mut Self,
        o: &wl_output::WlOutput,
        e: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = e {
            s.outputs.push((name, o.clone()))
        }
    }
}
impl Dispatch<Frame, ()> for State {
    fn event(
        s: &mut Self,
        _: &Frame,
        e: raw::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            raw::Event::Buffer {
                format: WEnum::Value(fmt),
                width,
                height,
                stride,
            } => s.format = Some((fmt, width, height, stride)),
            raw::Event::Flags {
                flags: WEnum::Value(f),
            } => s.inverted = f.contains(raw::Flags::YInvert),
            raw::Event::BufferDone => s.done = true,
            raw::Event::Ready { .. } => s.result = Some(true),
            raw::Event::Failed => s.result = Some(false),
            _ => {}
        }
    }
}
pub fn grab(name: &str, monitor: Rect, bounds: Rect) -> Result<Shot> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut q) = registry_queue_init::<State>(&conn)?;
    let h = q.handle();
    let mut s = State::default();
    let shm: wl_shm::WlShm = globals.bind(&h, 1..=1, ())?;
    let copier: Copier = globals.bind(&h, 3..=3, ())?;
    let mut outs = vec![];
    for g in globals.contents().clone_list() {
        if g.interface == wl_output::WlOutput::interface().name && g.version >= 4 {
            outs.push(
                globals
                    .registry()
                    .bind::<wl_output::WlOutput, _, _>(g.name, 4, &h, ()),
            )
        }
    }
    q.roundtrip(&mut s)?;
    let output = &s
        .outputs
        .iter()
        .find(|(n, _)| n == name)
        .context("output disappeared")?
        .1;
    let frame = if monitor == bounds {
        copier.capture_output(0, output, &h, ())
    } else {
        copier.capture_output_region(
            0,
            output,
            bounds.x - monitor.x,
            bounds.y - monitor.y,
            bounds.w,
            bounds.h,
            &h,
            (),
        )
    };
    q.roundtrip(&mut s)?;
    let (fmt, w, height, stride) = s.format.context("screencopy unavailable")?;
    use wl_shm::Format::*;
    ensure!(
        matches!(
            fmt,
            Argb8888
                | Xrgb8888
                | Abgr8888
                | Xbgr8888
                | Xrgb2101010
                | Xbgr2101010
                | Argb2101010
                | Abgr2101010
        ),
        "unsupported pixel format {fmt:?}"
    );
    ensure!(
        s.done && w > 0 && height > 0 && w <= 32768 && height <= 32768 && stride >= 4 * w,
        "invalid capture metadata"
    );
    let len = stride as usize * height as usize;
    let (file, mut map) = memory(len)?;
    let pool = shm.create_pool(file.as_fd(), len as i32, &h, ());
    let buffer = pool.create_buffer(0, w as i32, height as i32, stride as i32, fmt, &h, ());
    pool.destroy();
    frame.copy(&buffer);
    conn.flush()?;
    let end = Instant::now() + Duration::from_millis(170);
    while s.result.is_none() {
        q.dispatch_pending(&mut s)?;
        if s.result.is_some() {
            break;
        }
        let Some(guard) = q.prepare_read() else {
            continue;
        };
        let mut fd = libc::pollfd {
            fd: guard.connection_fd().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout = end.saturating_duration_since(Instant::now()).as_millis() as i32;
        // SAFETY: fd is valid for the duration of the read guard.
        ensure!(
            timeout > 0 && unsafe { libc::poll(&mut fd, 1, timeout) } > 0,
            "capture timeout"
        );
        if let Err(error) = guard.read()
            && !matches!(&error,wayland_client::backend::WaylandError::Io(e) if e.kind()==std::io::ErrorKind::WouldBlock)
        {
            return Err(error.into());
        }
    }
    ensure!(s.result == Some(true), "capture rejected");
    frame.destroy();
    buffer.destroy();
    if s.inverted {
        for y in 0..height as usize / 2 {
            let (a, b) = map.split_at_mut((height as usize - y - 1) * stride as usize);
            a[y * stride as usize..(y + 1) * stride as usize]
                .swap_with_slice(&mut b[..stride as usize]);
        }
    }
    if matches!(fmt, Xrgb2101010 | Xbgr2101010 | Argb2101010 | Abgr2101010) {
        for p in map.as_chunks_mut::<4>().0 {
            let z = u32::from_ne_bytes([p[0], p[1], p[2], p[3]]);
            p.copy_from_slice(&[(z >> 2) as u8, (z >> 12) as u8, (z >> 22) as u8, 255]);
        }
    }
    Ok(Shot {
        map,
        width: w as usize,
        height: height as usize,
        stride: stride as usize,
        bounds,
    })
}
