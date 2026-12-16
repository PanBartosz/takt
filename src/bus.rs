//! Small, single-owner sd-bus adapter. Send whole waves before waiting for
//! replies, keyed by serial. No callbacks, varargs, remote text or global bus.
use anyhow::{Result, bail, ensure};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_void},
    ptr,
    time::Instant,
};

type Ptr = *mut c_void;
type Str = *const c_char;
#[link(name = "systemd")]
unsafe extern "C" {
    fn sd_bus_new(b: *mut Ptr) -> i32;
    fn sd_bus_open_user(b: *mut Ptr) -> i32;
    fn sd_bus_close_unref(b: Ptr) -> Ptr;
    fn sd_bus_set_address(b: Ptr, address: Str) -> i32;
    fn sd_bus_set_bus_client(b: Ptr, v: i32) -> i32;
    fn sd_bus_start(b: Ptr) -> i32;
    fn sd_bus_send(b: Ptr, m: Ptr, cookie: *mut u64) -> i32;
    fn sd_bus_process(b: Ptr, m: *mut Ptr) -> i32;
    fn sd_bus_wait(b: Ptr, us: u64) -> i32;
    fn sd_bus_message_new_method_call(
        b: Ptr,
        m: *mut Ptr,
        name: Str,
        path: Str,
        it: Str,
        op: Str,
    ) -> i32;
    fn sd_bus_message_unref(m: Ptr) -> Ptr;
    fn sd_bus_message_get_type(m: Ptr, v: *mut u8) -> i32;
    fn sd_bus_message_get_reply_cookie(m: Ptr, cookie: *mut u64) -> i32;
    fn sd_bus_message_append_basic(m: Ptr, t: c_char, p: *const c_void) -> i32;
    fn sd_bus_message_read_basic(m: Ptr, t: c_char, p: Ptr) -> i32;
    fn sd_bus_message_open_container(m: Ptr, t: c_char, sig: Str) -> i32;
    fn sd_bus_message_close_container(m: Ptr) -> i32;
    fn sd_bus_message_enter_container(m: Ptr, t: c_char, sig: Str) -> i32;
    fn sd_bus_message_exit_container(m: Ptr) -> i32;
    fn sd_bus_message_skip(m: Ptr, types: Str) -> i32;
}
fn check(n: i32) -> Result<i32> {
    if n < 0 {
        bail!(std::io::Error::from_raw_os_error(-n))
    }
    Ok(n)
}
pub struct Bus(Ptr);
pub struct Msg(Ptr);
// SAFETY: the two wrappers own exactly one reference each. Neither is
// cloneable or Send. All borrowed C strings are copied before the next read.
impl Drop for Bus {
    fn drop(&mut self) {
        unsafe {
            sd_bus_close_unref(self.0);
        }
    }
}
impl Drop for Msg {
    fn drop(&mut self) {
        unsafe {
            sd_bus_message_unref(self.0);
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Object(pub String, pub String);
pub struct CacheItem {
    pub obj: Object,
    pub parent: Object,
    pub index: i32,
    pub role: u32,
    pub state: u32,
}
impl Object {
    pub fn new(name: &str, path: &str) -> Self {
        Self(name.into(), path.into())
    }
}
impl Bus {
    pub fn session() -> Result<Self> {
        let mut b = ptr::null_mut();
        check(unsafe { sd_bus_open_user(&mut b) })?;
        Ok(Bus(b))
    }
    pub fn connect(address: &str) -> Result<Self> {
        let a = CString::new(address)?;
        let mut b = ptr::null_mut();
        check(unsafe { sd_bus_new(&mut b) })?;
        let bus = Bus(b);
        unsafe {
            check(sd_bus_set_address(b, a.as_ptr()))?;
            check(sd_bus_set_bus_client(b, 1))?;
            check(sd_bus_start(b))?;
        }
        Ok(bus)
    }
    pub fn method(&self, obj: &Object, it: &CStr, op: &CStr) -> Result<Msg> {
        let mut m = ptr::null_mut();
        let (name, path) = (CString::new(obj.0.as_str())?, CString::new(obj.1.as_str())?);
        check(unsafe {
            sd_bus_message_new_method_call(
                self.0,
                &mut m,
                name.as_ptr(),
                path.as_ptr(),
                it.as_ptr(),
                op.as_ptr(),
            )
        })?;
        Ok(Msg(m))
    }
    pub fn batch(&self, requests: Vec<Msg>, end: Instant) -> Result<Vec<Option<Msg>>> {
        let mut out: Vec<_> = (0..requests.len()).map(|_| None).collect();
        let mut serials = HashMap::with_capacity(requests.len());
        for (i, m) in requests.into_iter().enumerate() {
            let mut serial = 0;
            check(unsafe { sd_bus_send(self.0, m.0, &mut serial) })?;
            serials.insert(serial, i);
        }
        while !serials.is_empty() {
            let us = end.saturating_duration_since(Instant::now()).as_micros() as u64;
            ensure!(us > 0, "AT-SPI deadline");
            let mut raw = ptr::null_mut();
            if check(unsafe { sd_bus_process(self.0, &mut raw) })? == 0 {
                check(unsafe { sd_bus_wait(self.0, us) })?;
                continue;
            }
            if raw.is_null() {
                continue;
            }
            let msg = Msg(raw);
            let (mut serial, mut ty) = (0, 0);
            unsafe {
                if sd_bus_message_get_reply_cookie(msg.0, &mut serial) < 0 {
                    continue;
                }
                check(sd_bus_message_get_type(msg.0, &mut ty))?;
            }
            if let Some(idx) = serials.remove(&serial)
                && ty == 2
            {
                out[idx] = Some(msg)
            }
        }
        Ok(out)
    }
    pub fn call(&self, msg: Msg, end: Instant) -> Result<Msg> {
        self.batch(vec![msg], end)?
            .pop()
            .flatten()
            .ok_or_else(|| anyhow::anyhow!("unsupported request"))
    }
}
impl Msg {
    fn integer(&mut self, t: u8, n: u32) -> Result<()> {
        // sd-bus booleans and both 32-bit integer types take a 4-byte word.
        debug_assert!(matches!(t, b'u' | b'i' | b'b'));
        check(unsafe {
            sd_bus_message_append_basic(self.0, t as c_char, (&n as *const u32).cast())
        })?;
        Ok(())
    }
    pub fn int(&mut self, n: i32) -> Result<()> {
        self.integer(b'i', n as u32)
    }
    pub fn uint(&mut self, n: u32) -> Result<()> {
        self.integer(b'u', n)
    }
    pub fn string(&mut self, s: &str) -> Result<()> {
        let cs = CString::new(s)?;
        check(unsafe { sd_bus_message_append_basic(self.0, b's' as c_char, cs.as_ptr().cast()) })?;
        Ok(())
    }
    fn open(&mut self, t: u8, contents: &CStr) -> Result<()> {
        check(unsafe { sd_bus_message_open_container(self.0, t as c_char, contents.as_ptr()) })?;
        Ok(())
    }
    fn close(&mut self) -> Result<()> {
        check(unsafe { sd_bus_message_close_container(self.0) })?;
        Ok(())
    }
    fn bits(&mut self, set: &[u32], words: u32) -> Result<()> {
        self.open(b'a', c"i")?;
        for i in 0..words {
            let mask = set
                .iter()
                .filter(|&&b| b / 32 == i)
                .fold(0, |m, &b| m | (1 << (b % 32)));
            self.integer(b'i', mask)?;
        }
        self.close()
    }
    pub fn rule(&mut self, roles: &[u32]) -> Result<()> {
        // AT-SPI MatchRule, canonical pre-order. The spec fixes roles at 4 words.
        self.open(b'r', c"aiia{ss}iaiiasib")?;
        self.bits(&[8, 25, 30], 2)?;
        self.integer(b'i', 1)?;
        self.open(b'a', c"{ss}")?;
        self.close()?;
        self.integer(b'i', 1)?;
        self.bits(roles, 4)?;
        self.integer(b'i', 2)?;
        self.open(b'a', c"s")?;
        self.close()?;
        self.integer(b'i', 1)?;
        self.integer(b'b', 0)?;
        self.close()?;
        self.uint(1)?;
        self.integer(b'i', 1000)?;
        self.integer(b'b', 1)
    }
    fn enter(&mut self, t: u8, sig: &CStr) -> bool {
        unsafe { sd_bus_message_enter_container(self.0, t as c_char, sig.as_ptr()) > 0 }
    }
    fn exit(&mut self) -> bool {
        unsafe { sd_bus_message_exit_container(self.0) >= 0 }
    }
    fn number(&mut self, t: u8) -> Option<u32> {
        debug_assert!(matches!(t, b'u' | b'i'));
        let mut n = 0u32;
        (unsafe { sd_bus_message_read_basic(self.0, t as c_char, (&mut n as *mut u32).cast()) } > 0)
            .then_some(n)
    }
    pub fn u(&mut self) -> Option<u32> {
        self.number(b'u')
    }
    pub fn state(&mut self) -> Option<u32> {
        self.enter(b'a', c"u").then(|| self.u()).flatten()
    }
    pub fn extents(&mut self) -> Option<[i32; 4]> {
        if !self.enter(b'r', c"iiii") {
            return None;
        }
        self.coordinates()
    }
    pub fn coordinates(&mut self) -> Option<[i32; 4]> {
        let mut a = [0; 4];
        for n in &mut a {
            *n = self.number(b'i')? as i32
        }
        Some(a)
    }
    fn text(&mut self, t: u8) -> Option<String> {
        debug_assert!(matches!(t, b's' | b'o'));
        let mut p: Str = ptr::null();
        if unsafe { sd_bus_message_read_basic(self.0, t as c_char, (&mut p as *mut Str).cast()) }
            <= 0
            || p.is_null()
        {
            return None;
        }
        Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }
    pub fn str(&mut self) -> Option<String> {
        self.text(b's')
    }
    pub fn count(&mut self) -> Option<i32> {
        if self.enter(b'v', c"i") {
            self.number(b'i').map(|x| x as i32)
        } else {
            None
        }
    }
    pub fn name(&mut self) -> Option<String> {
        self.enter(b'v', c"s").then(|| self.str()).flatten()
    }
    fn skip(&mut self, types: &CStr) -> Option<()> {
        // SAFETY: the message stays owned here. sd-bus checks the requested
        // signature and advances only its own cursor.
        (unsafe { sd_bus_message_skip(self.0, types.as_ptr()) } > 0).then_some(())
    }
    fn object(&mut self) -> Option<Object> {
        if !self.enter(b'r', c"so") {
            return None;
        }
        let value = Object(self.str()?, self.text(b'o')?);
        self.exit().then_some(value)
    }
    // AccessKit exports the modern AT-SPI cache signature. Skip names,
    // descriptions and interface lists in place, including in error paths.
    pub fn cache_items(&mut self) -> Option<Vec<CacheItem>> {
        if !self.enter(b'a', c"((so)(so)(so)iiassusau)") {
            return None;
        }
        let mut items = Vec::new();
        while items.len() < 2000 && self.enter(b'r', c"(so)(so)(so)iiassusau") {
            let obj = self.object()?;
            self.skip(c"(so)")?;
            let parent = self.object()?;
            let index = self.number(b'i')? as i32;
            self.skip(c"iass")?;
            let role = self.u()?;
            self.skip(c"s")?;
            let state = self.state()?;
            while self.u().is_some() {}
            if !self.exit() || !self.exit() {
                return None;
            }
            items.push(CacheItem {
                obj,
                parent,
                index,
                role,
                state,
            });
        }
        Some(items)
    }
    pub fn objects(&mut self) -> Vec<Object> {
        let mut v = vec![];
        if self.enter(b'a', c"(so)") {
            while v.len() < 4096 && self.enter(b'r', c"so") {
                let (Some(n), Some(p)) = (self.str(), self.text(b'o')) else {
                    break;
                };
                if !self.exit() {
                    break;
                }
                if n.starts_with(':') && p != "/org/a11y/atspi/null" {
                    v.push(Object(n, p))
                }
            }
        }
        v
    }
}
