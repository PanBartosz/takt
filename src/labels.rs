//! Identity and annotation belong to the daemon, never to the pixel detector.
//! Neither element names, terminal contents nor window titles are persisted.
use crate::{
    adapters::Access,
    config::Settings,
    desktop::{Rect, Window},
    engine::{self, Filter, Report, Target},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    time::Instant,
};

fn hash(v: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Identity {
    object: u64,
    location: u64,
    spot: u64,
    app: u64,
}
impl Identity {
    pub fn new(w: Option<&Window>, fallback: Rect, r: Rect, role: u32, access: &Access) -> Self {
        let bounds = w.map_or(fallback, |w| w.rect);
        // A web pin is local to the same origin. A matching button in another
        // tab from a different site must not accidentally inherit its code.
        let app = hash((
            w.map_or("desktop-bar", |w| w.class.as_str()),
            access.web.as_ref().map(|web| web.site),
        ));
        let window = hash((
            app,
            w.map(|w| (&w.id, w.pid)),
            w.is_none().then_some(bounds),
        ));
        // Reference the nearer edge so a right-hand toolbar survives resizing.
        let edge = |a: i32, b: i32| {
            if a <= b {
                (0, a.div_euclid(5))
            } else {
                (1, b.div_euclid(5))
            }
        };
        let spot = hash((
            app,
            role,
            edge(r.x - bounds.x, bounds.right() - r.right()),
            edge(r.y - bounds.y, bounds.bottom() - r.bottom()),
            r.h / 5,
        ));
        let location = hash((window, spot));
        let object = if let Some(token) = &access.web {
            hash((window, role, token.id))
        } else if let Some(obj) = &access.object {
            hash((window, role, obj))
        } else {
            location
        };
        Self {
            app,
            object,
            spot,
            location,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Pin {
    app: u64,
    spot: u64,
    code: String,
}
#[derive(Default, Clone, Serialize, Deserialize)]
struct Saved {
    pins: Vec<Pin>,
    usage: HashMap<u64, u32>,
}
#[derive(Default)]
pub struct Memory {
    saved: Saved,
    path: Option<PathBuf>,
    // Entries from different filters, keyboards and overlays must not compete.
    recent: HashMap<u64, (u64, String)>,
    runtime_pins: HashMap<u64, u64>,
    generation: u64,
    promote: Option<u64>,
}

fn conflicts(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}
fn usable(code: &str, s: &Settings) -> bool {
    !code.is_empty() && code.len() <= 4 && code.bytes().all(|c| s.alphabet.as_bytes().contains(&c))
}

impl Memory {
    pub fn open() -> Self {
        let path = std::env::var_os("TAKT_MEMORY")
            .map(PathBuf::from)
            .or_else(|| crate::desktop::runtime().ok().map(|p| p.join("takt")))
            .map(|p| p.join("bindings.json"));
        let saved = path
            .as_ref()
            .and_then(|p| fs::read(p).ok())
            .filter(|b| b.len() < 512 * 1024)
            .and_then(|b| serde_json::from_slice::<Saved>(&b).ok())
            .filter(|s| s.pins.len() <= 128 && s.usage.len() <= 2048)
            .unwrap_or_default();
        Self {
            path,
            saved,
            ..Self::default()
        }
    }
    fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&tmp)?;
        f.write_all(&serde_json::to_vec(&self.saved)?)?;
        fs::rename(tmp, path)
    }
    pub fn stats(&self) -> serde_json::Value {
        serde_json::json!({"pins":self.saved.pins.len(),"codes":self.saved.pins.iter().map(|p|&p.code).collect::<Vec<_>>(),"learned":self.saved.usage.len(),"recent":self.recent.len()})
    }
    pub fn clear(&mut self, what: &str) -> std::io::Result<()> {
        match what {
            "pins" => {
                self.saved.pins.clear();
                self.runtime_pins.clear()
            }
            "usage" => {
                self.saved.usage.clear();
                self.promote = None
            }
            _ => return Err(std::io::ErrorKind::InvalidInput.into()),
        }
        self.recent.clear();
        self.save()
    }
    pub fn pin(
        &mut self,
        t: &Target,
        s: &Settings,
        code: &str,
    ) -> Result<(), (&'static str, &'static str)> {
        let id = t.identity;
        let old = self
            .runtime_pins
            .get(&id.object)
            .copied()
            .unwrap_or(id.spot);
        if !code.is_empty() {
            if !usable(code, s) {
                return Err((
                    "Use 1–4 letters from your alphabet",
                    "Użyj od 1 do 4 liter ze swojego alfabetu",
                ));
            }
            if self
                .saved
                .pins
                .iter()
                .any(|p| p.spot != old && conflicts(&p.code, code))
            {
                return Err((
                    "Code conflicts with another pin",
                    "Kod koliduje z innym przypięciem",
                ));
            }
            let mut codes = Codes::default();
            let mut count = 0;
            for pin in self.saved.pins.iter().filter(|pin| pin.spot != old) {
                if usable(&pin.code, s) {
                    codes.insert(&pin.code);
                }
                count += 1;
            }
            if count >= 128 {
                return Err(("Pin limit reached", "Osiągnięto limit przypięć"));
            }
            // The one remaining free branch can be expanded arbitrarily.
            codes.insert(code);
            if codes.pool(s, 1).is_empty() {
                return Err((
                    "Keep one prefix free for other targets",
                    "Zostaw wolny prefiks dla pozostałych celów",
                ));
            }
        }
        let backup = self.saved.pins.clone();
        self.saved.pins.retain(|p| p.spot != old);
        if !code.is_empty() {
            self.saved.pins.push(Pin {
                app: id.app,
                spot: id.spot,
                code: code.into(),
            })
        }
        if self.save().is_err() {
            self.saved.pins = backup;
            return Err(("Could not save this pin", "Nie można zapisać przypięcia"));
        }
        self.runtime_pins.retain(|_, s| *s != old);
        if !code.is_empty() {
            self.runtime_pins.insert(id.object, id.spot);
        }
        self.recent
            .retain(|_, (_, c)| code.is_empty() || !conflicts(code, c));
        Ok(())
    }
    pub fn clicked(&mut self, t: &Target, s: &Settings) {
        if !s.adaptive
            || t.pinned
            || s.link_mode
            || t.source == "vision"
            || matches!(t.role, 0 | 40 | 88)
        {
            return;
        }
        let usage = &mut self.saved.usage;
        if usage.len() >= 2048
            && !usage.contains_key(&t.identity.spot)
            && let Some(key) = usage.iter().min_by_key(|(_, n)| **n).map(|(k, _)| *k)
        {
            usage.remove(&key);
        }
        let count = usage.entry(t.identity.spot).or_default();
        *count = count.saturating_add(1);
        // Only reconsider the code after deliberate, repeated use.
        if matches!(*count, 6 | 18 | 54 | 162) {
            self.promote = Some(t.identity.spot)
        }
        if self.save().is_err() {
            eprintln!("takt: cannot save anonymous usage counters")
        }
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn inspect(&mut self, r: &mut Report, s: &Settings, generation: u64) {
        // A diagnostic scan may seed the next stable layout, but cannot take
        // priority over a newer scan or count as a selection.
        let promote = self.promote.take();
        self.assign(r, s, self.generation == generation);
        self.promote = promote;
    }
    pub fn assign(&mut self, r: &mut Report, s: &Settings, commit: bool) {
        let now = Instant::now();
        if r.targets.is_empty() {
            return;
        }
        let mut used = Codes::default();
        let scoped = hash((
            &s.alphabet,
            s.alternate,
            s.spread_initials(),
            s.filter,
            s.link_mode,
            s.hover_mode,
            &s.scope,
            s.adaptive,
        ));
        let regular = !s.link_mode && s.filter != Filter::Windows;
        let apps: HashSet<_> = r.targets.iter().map(|t| t.identity.app).collect();
        if regular {
            for pin in &self.saved.pins {
                if !usable(&pin.code, s) || !apps.contains(&pin.app) || !used.insert(&pin.code) {
                    continue;
                }
                let candidate = r
                    .targets
                    .iter_mut()
                    .filter(|t| t.label.is_empty())
                    .min_by_key(|t| {
                        let id = t.identity;
                        if self.runtime_pins.get(&id.object) == Some(&pin.spot) {
                            0
                        } else if id.spot == pin.spot {
                            1
                        } else {
                            2
                        }
                    });
                if let Some(t) = candidate
                    && (self.runtime_pins.get(&t.identity.object) == Some(&pin.spot)
                        || t.identity.spot == pin.spot)
                {
                    t.label = pin.code.clone();
                    t.pinned = true;
                    if commit {
                        self.runtime_pins.retain(|_, spot| *spot != pin.spot);
                        self.runtime_pins.insert(t.identity.object, pin.spot);
                    }
                }
            }
        }
        let weight = |t: &Target| {
            if s.adaptive && regular {
                self.saved
                    .usage
                    .get(&t.identity.spot)
                    .copied()
                    .filter(|n| *n >= 6)
                    .unwrap_or(0)
            } else {
                0
            }
        };
        let mut order: Vec<_> = (0..r.targets.len())
            .filter(|&i| !r.targets[i].pinned)
            .collect();
        order.sort_by_key(|&i| std::cmp::Reverse(weight(&r.targets[i])));
        let mut retained = Vec::new();
        if s.stable {
            // Reserve real object identities before positional matches. A new
            // object inserted above a list must not steal a surviving item's code.
            for exact in [true, false] {
                for &i in &order {
                    let t = &mut r.targets[i];
                    let id = t.identity;
                    let k = hash((scoped, if exact { id.object } else { id.location }));
                    if t.label.is_empty()
                        && let Some((_, c)) = self.recent.get(&k)
                        && used.insert(c)
                    {
                        t.label = c.clone();
                        retained.push(i)
                    }
                }
            }
        }
        let mut needed = order.len() - retained.len();
        if needed > 0 {
            let mut free = used.pool(s, needed);
            // Complete tree. Expanding one unpinned leaf is enough to regain
            // capacity. Prefer the least used of the retained codes.
            if free.is_empty()
                && let Some(&i) = retained.iter().rev().min_by_key(|&&idx| {
                    let t = &r.targets[idx];
                    (t.label.len(), weight(t))
                })
            {
                let prefix = std::mem::take(&mut r.targets[i].label);
                needed += 1;
                free = expand(VecDeque::from([prefix]), s, needed);
            }
            // A large change in density must not force hundreds of targets
            // under one old prefix. Rebuild only on excessive depth and keep
            // explicit pins intact.
            let mut capacity = s.alphabet.len();
            let mut limit = 2;
            while capacity < r.targets.len() {
                capacity *= if s.alternate {
                    s.alphabet.len() / 2
                } else {
                    s.alphabet.len()
                };
                limit += 1;
            }
            if free.iter().take(needed).any(|c| c.len() > limit) {
                let mut pins = Codes::default();
                for pin in &self.saved.pins {
                    if regular && usable(&pin.code, s) && apps.contains(&pin.app) {
                        pins.insert(&pin.code);
                    }
                }
                for &i in &order {
                    r.targets[i].label.clear()
                }
                needed = order.len();
                free = pins.pool(s, needed);
            }
            if free.len() < needed {
                // A different alphabet can make old pins exhaust every root.
                // Keep all targets selectable even in that configuration.
                let count = r.targets.len();
                for (t, c) in r.targets.iter_mut().zip(engine::labels(count, s)) {
                    t.label = c;
                    t.pinned = false
                }
            } else {
                if s.adaptive && regular && order.iter().any(|&i| weight(&r.targets[i]) >= 6) {
                    free.sort_by_key(|c| effort(c, s))
                }
                let mut it = free.into_iter();
                for &i in &order {
                    let t = &mut r.targets[i];
                    if t.label.is_empty() {
                        t.label = it.next().unwrap();
                    }
                }
            }
        }
        if s.adaptive
            && regular
            && commit
            && s.filter == Filter::All
            && let Some(spot) = self.promote
            && let Some(&hot) = order.iter().find(|&&i| r.targets[i].identity.spot == spot)
        {
            let best = order
                .iter()
                .copied()
                .filter(|&i| weight(&r.targets[i]).saturating_add(4) < weight(&r.targets[hot]))
                .min_by_key(|&i| effort(&r.targets[i].label, s));
            if let Some(cold) = best
                && effort(&r.targets[cold].label, s) < effort(&r.targets[hot].label, s)
            {
                let code = r.targets[cold].label.clone();
                r.targets[cold].label = std::mem::replace(&mut r.targets[hot].label, code);
            }
            self.promote = None;
        }
        if commit && s.stable {
            self.generation += 1;
            for t in &r.targets {
                if t.pinned {
                    continue;
                }
                for key in [t.identity.object, t.identity.location] {
                    self.recent
                        .insert(hash((scoped, key)), (self.generation, t.label.clone()));
                }
            }
            if self.recent.len() > 16384 {
                let generation = self.generation;
                self.recent.retain(|_, (g, _)| *g == generation);
            }
        }
        r.total_us += now.elapsed().as_micros() as u64;
    }
}

fn effort(c: &str, s: &Settings) -> usize {
    c.len() * 128
        + c.bytes()
            .map(|ch| {
                s.alphabet
                    .as_bytes()
                    .iter()
                    .position(|&b| b == ch)
                    .unwrap_or(26)
                    % s.alphabet.len().div_ceil(2)
            })
            .sum::<usize>()
}

#[derive(Default)]
struct Codes {
    taken: HashSet<String>,
    branches: HashSet<String>,
}
impl Codes {
    fn insert(&mut self, c: &str) -> bool {
        if self.branches.contains(c) || (1..=c.len()).any(|n| self.taken.contains(&c[..n])) {
            return false;
        }
        self.taken.insert(c.to_owned());
        for n in 1..c.len() {
            self.branches.insert(c[..n].to_owned());
        }
        true
    }
    fn pool(&self, s: &Settings, n: usize) -> Vec<String> {
        if self.taken.is_empty() {
            return engine::labels(n, s);
        }
        let mut queue = VecDeque::from([String::new()]);
        let mut free = VecDeque::new();
        while let Some(prefix) = queue.pop_front() {
            for c in alphabet(s, &prefix).chars() {
                let mut code = prefix.clone();
                code.push(c);
                if self.branches.contains(&code) {
                    queue.push_back(code)
                } else if !self.taken.contains(&code) {
                    free.push_back(code)
                }
            }
        }
        expand(free, s, n)
    }
}
fn alphabet<'a>(s: &'a Settings, prefix: &str) -> &'a str {
    if !s.alternate || prefix.is_empty() {
        return &s.alphabet;
    }
    let (a, b) = s.alphabet.split_at(s.alphabet.len().div_ceil(2));
    if a.as_bytes().contains(prefix.as_bytes().last().unwrap()) {
        b
    } else {
        a
    }
}
fn expand(mut pool: VecDeque<String>, s: &Settings, n: usize) -> Vec<String> {
    while !pool.is_empty() && pool.len() < n {
        let root = pool.pop_front().unwrap();
        for ch in alphabet(s, &root).chars() {
            let mut code = root.clone();
            code.push(ch);
            pool.push_back(code);
        }
    }
    let mut out: Vec<_> = pool.into_iter().collect();
    if s.spread_initials() {
        out.sort_by_cached_key(|c| c.bytes().rev().collect::<Vec<_>>())
    } else {
        out.sort_by_key(|c| c.len())
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report(ids: impl Iterator<Item = usize>) -> Report {
        Report {
            targets: ids
                .map(|i| Target {
                    role: 43,
                    identity: Identity {
                        object: i as u64 + 1,
                        location: 10000 + i as u64,
                        spot: i as u64 + 1,
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }
    fn check(r: &Report) {
        let mut codes = r
            .targets
            .iter()
            .map(|t| t.label.as_str())
            .collect::<Vec<_>>();
        codes.sort();
        assert!(codes.iter().all(|c| !c.is_empty() && c.len() < 12));
        assert!(codes.windows(2).all(|a| !a[1].starts_with(a[0])));
    }
    #[test]
    fn diagnostics_and_preview_do_not_promote_or_change_a_newer_result() {
        let mut m = Memory::default();
        let s = Settings::default();
        let mut first = report(0..17);
        m.inspect(&mut first, &s, 0);
        let recent = m.recent.clone();
        m.inspect(&mut report(0..30), &s, 0);
        m.assign(&mut report(33..91), &s, false);
        assert_eq!(m.recent, recent);
        assert!(m.saved.usage.is_empty());
        m.promote = Some(16);
        m.inspect(&mut report(0..20), &s, m.generation());
        assert_eq!(m.promote, Some(16));
    }
    #[test]
    fn two_key_alphabet_still_keeps_a_free_branch_for_unpinned_keys() {
        let s = Settings {
            alphabet: "as".into(),
            alternate: false,
            ..Default::default()
        };
        let mut m = Memory::default();
        let mut r = report(0..30);
        m.pin(&r.targets[1], &s, "a").unwrap();
        assert!(m.pin(&r.targets[2], &s, "s").is_err());
        m.pin(&r.targets[2], &s, "sa").unwrap();
        assert!(m.pin(&r.targets[3], &s, "ss").is_err());
        m.assign(&mut r, &s, true);
        check(&r);
        assert_eq!(r.targets[2].label, "sa");
    }
    #[test]
    fn privacy_and_deliberate_adaptation() {
        let s = Settings::default();
        let mut m = Memory::default();
        let mut r = report(0..99);
        m.assign(&mut r, &s, true);
        let mut target = r.targets.last().unwrap().clone();
        for role in [40, 88, 0] {
            target.role = role;
            m.clicked(&target, &s);
        }
        assert!(m.saved.usage.is_empty());
        target.role = 43;
        for _ in 0..5 {
            m.clicked(&target, &s);
        }
        let mut fresh = report(0..99);
        m.recent.clear();
        m.assign(&mut fresh, &s, true);
        assert_eq!(target.label, fresh.targets.last().unwrap().label);
        assert!(m.promote.is_none());
    }
    #[test]
    fn reordering_objects_and_new_messages_keep_codes() {
        let mut m = Memory::default();
        let s = Settings::default();
        for n in [12, 20, 69, 100, 200, 395, 1024, 1800] {
            let mut first = report(0..n);
            m.assign(&mut first, &s, true);
            let mut second = report((0..n + 2).rev());
            for (index, t) in second.targets.iter_mut().enumerate() {
                t.identity.location = 10000 + index as u64
            }
            m.assign(&mut second, &s, true);
            check(&second);
            let churn = first
                .targets
                .iter()
                .zip(second.targets.iter().rev())
                .filter(|(a, b)| a.label != b.label)
                .count();
            assert!(churn <= 1, "{n}: {churn}");
        }
    }
    #[test]
    fn variable_load_retains_prefix_free_tree() {
        for alphabet in ["asdf", "asdfgqwerthjklyuiopn", "abcdefghijklmnopqrstuvwxyz"] {
            let s = Settings {
                alphabet: alphabet.into(),
                ..Default::default()
            };
            let mut m = Memory::default();
            for n in (1..=240).chain([13, 58, 555, 19, 68, 124, 170, 213, 215, 1000, 30, 45]) {
                let mut r = report(0..n);
                m.assign(&mut r, &s, true);
                check(&r)
            }
        }
    }
    #[test]
    fn pins_override_learning_and_reserve_their_prefix() {
        let mut m = Memory::default();
        let s = Settings::default();
        let mut r = report(0..101);
        m.pin(&r.targets[1], &s, "fa").unwrap();
        assert!(m.pin(&r.targets[3], &s, "f").is_err());
        assert!(m.pin(&r.targets[2], &s, "fan").is_err());
        m.assign(&mut r, &s, true);
        check(&r);
        assert!(r.targets[1].pinned);
        assert_eq!(r.targets[1].label, "fa");
        let expensive = r
            .targets
            .iter()
            .enumerate()
            .max_by_key(|(_, t)| effort(&t.label, &s))
            .unwrap()
            .0;
        for _ in 0..6 {
            m.clicked(&r.targets[expensive], &s)
        }
        let mut next = report(0..101);
        m.assign(&mut next, &s, true);
        assert_eq!(next.targets[1].label, "fa");
        assert!(
            effort(&next.targets[expensive].label, &s) < effort(&r.targets[expensive].label, &s)
        );
        let mut absent = report(2..50);
        m.assign(&mut absent, &s, true);
        assert!(absent.targets.iter().all(|t| !conflicts(&t.label, "fa")));
    }
}
