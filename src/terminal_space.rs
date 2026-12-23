//! An animated, full-screen binary universe drawn in the terminal.
#[path = "terminal_platform.rs"]
mod platform;
use crate::{config::Config, cortex, cosmos};
use platform::{Console, Key};
use std::{
    collections::HashSet,
    io::{self, IsTerminal, Write},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub(crate) struct Planet {
    pub key: String,
    pub kind: &'static str,
    pub label: String,
    pub source: String,
    pub dynamic: bool,
}
#[derive(Clone, Debug)]
pub(crate) struct SolarSystem {
    pub key: String,
    pub name: String,
    pub planets: Vec<Planet>,
}
#[derive(Clone, Debug)]
pub(crate) struct Galaxy {
    pub key: u64,
    pub name: String,
    pub systems: Vec<SolarSystem>,
}
#[derive(Default)]
struct Scene {
    galaxies: Vec<Galaxy>,
    workers: usize,
    holes: usize,
}
impl Scene {
    fn load(cfg: &Config) -> Result<Self, String> {
        let (mut galaxies, holes) = cosmos::terminal_galaxies(cfg)?;
        if let Some(media) = cortex::terminal_galaxy()? {
            galaxies.push(media);
        }
        Ok(Self {
            galaxies,
            workers: cortex::terminal_activity(),
            holes,
        })
    }
    fn keys(&self) -> HashSet<String> {
        self.galaxies
            .iter()
            .flat_map(|g| &g.systems)
            .flat_map(|s| &s.planets)
            .map(|p| p.key.clone())
            .collect()
    }
    fn planets(&self) -> usize {
        self.galaxies
            .iter()
            .flat_map(|g| &g.systems)
            .map(|s| s.planets.len())
            .sum()
    }
}
#[derive(Default)]
struct Navigation {
    level: usize,
    galaxy: usize,
    system: usize,
    planet: usize,
    paused: bool,
    tick: u64,
}
impl Navigation {
    fn system<'a>(&self, scene: &'a Scene) -> Option<&'a SolarSystem> {
        scene.galaxies.get(self.galaxy)?.systems.get(self.system)
    }
    fn planet<'a>(&self, scene: &'a Scene) -> Option<&'a Planet> {
        self.system(scene)?.planets.get(self.planet)
    }
    fn clamp(&mut self, scene: &Scene) {
        if scene.galaxies.is_empty() {
            self.level = 0;
            self.galaxy = 0;
            self.system = 0;
            self.planet = 0;
            return;
        }
        self.galaxy = self.galaxy.min(scene.galaxies.len() - 1);
        let n = scene.galaxies[self.galaxy].systems.len();
        self.system = self.system.min(n.saturating_sub(1));
        let n = self.system(scene).map_or(0, |s| s.planets.len());
        self.planet = self.planet.min(n.saturating_sub(1));
        if n == 0 {
            self.level = self.level.min(1);
        }
    }
    fn key(&mut self, key: Key, scene: &Scene) {
        match key {
            Key::In => {
                if !scene.galaxies.is_empty() {
                    self.level = (self.level + 1).min(3);
                }
            }
            Key::Out => self.level = self.level.saturating_sub(1),
            Key::Universe => self.level = 0,
            Key::Pause => self.paused = !self.paused,
            Key::Left | Key::Right => {
                let (value, n) = match self.level {
                    0 => (&mut self.galaxy, scene.galaxies.len()),
                    1 => {
                        let n = scene
                            .galaxies
                            .get(self.galaxy)
                            .map_or(0, |g| g.systems.len());
                        (&mut self.system, n)
                    }
                    _ => {
                        let n = self.system(scene).map_or(0, |s| s.planets.len());
                        (&mut self.planet, n)
                    }
                };
                if n > 0 {
                    *value = if key == Key::Left {
                        (*value + n - 1) % n
                    } else {
                        (*value + 1) % n
                    };
                }
                if self.level == 0 {
                    self.system = 0;
                    self.planet = 0;
                }
                if self.level == 1 {
                    self.planet = 0;
                }
            }
            _ => (),
        }
        self.clamp(scene);
    }
}
#[derive(Clone, Copy)]
struct Cell {
    ch: u8,
    color: u8,
}
struct Frame {
    w: usize,
    h: usize,
    cells: Vec<Cell>,
}
const COLORS: [&str; 11] = [
    "22;43;43",
    "30;65;62",
    "42;96;87",
    "43;125;115",
    "74;185;160",
    "115;224;195",
    "166;147;255",
    "100;174;255",
    "255;182;86",
    "238;255;245",
    "5;12;13",
];
fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58476d1ce4e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn unit(n: u64) -> f64 {
    (mix(n) >> 11) as f64 / ((1u64 << 53) as f64)
}
impl Frame {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            cells: vec![Cell { ch: b' ', color: 0 }; w * h],
        }
    }
    fn put(&mut self, x: i32, y: i32, ch: u8, color: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.cells[y as usize * self.w + x as usize] = Cell { ch, color };
        }
    }
    fn binary(&mut self, x: f64, y: f64, seed: u64, color: u8) {
        self.put(
            x.round() as i32,
            y.round() as i32,
            if mix(seed) & 1 == 0 { b'0' } else { b'1' },
            color,
        );
    }
    fn text(&mut self, x: usize, y: usize, s: &str, color: u8) {
        if y >= self.h {
            return;
        }
        for (i, c) in s.chars().take(self.w.saturating_sub(x)).enumerate() {
            self.put(
                (x + i) as i32,
                y as i32,
                if c.is_ascii_graphic() || c == ' ' {
                    c as u8
                } else {
                    b'?'
                },
                color,
            );
        }
    }
    fn line(&mut self, a: (f64, f64), b: (f64, f64), seed: u64, color: u8) {
        let n = ((a.0 - b.0).abs().max((a.1 - b.1).abs()) as usize).clamp(1, 600);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            self.binary(
                a.0 + (b.0 - a.0) * t,
                a.1 + (b.1 - a.1) * t,
                seed.wrapping_add(i as u64),
                color,
            );
        }
    }
    fn plain(&self) -> String {
        let mut out = String::with_capacity((self.w + 1) * self.h);
        for row in self.cells.chunks(self.w) {
            for c in row {
                out.push(c.ch as char);
            }
            out.push('\n');
        }
        out
    }
    fn ansi(&self) -> String {
        let mut out = String::with_capacity((self.w + 1) * self.h + 4000);
        out.push_str("\x1b[H\x1b[40m");
        let mut last = 255;
        for (y, row) in self.cells.chunks(self.w).enumerate() {
            if y > 0 {
                out.push_str(&format!("\x1b[{};1H", y + 1));
            }
            for c in row {
                if c.color != last {
                    out.push_str("\x1b[38;2;");
                    out.push_str(COLORS[c.color as usize]);
                    out.push('m');
                    last = c.color;
                }
                out.push(c.ch as char);
            }
        }
        out
    }
}
fn vortex(f: &mut Frame, tick: u64, top: usize, bottom: usize) {
    let h = bottom.saturating_sub(top).max(1);
    let phase = tick as f64 * 0.035;
    for y in top..bottom {
        for x in 0..f.w {
            let nx = (2.0 * x as f64 / f.w as f64) - 1.0;
            let ny = (2.0 * (y - top) as f64 / h as f64) - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let a = ny.atan2(nx);
            let spiral = (3.0 * a - 14.0 * r + phase).cos();
            let brain = ((nx * 17.0 + (ny * 8.0 + phase * 0.2).sin() * 2.0).sin()
                * (ny * 15.0 - nx * 3.0).cos())
            .abs();
            let seed =
                (y as u64).wrapping_mul(0x100000001b3) ^ x as u64 ^ (tick / 5).rotate_left(17);
            let noise = unit(seed);
            let strength = (spiral * 0.5 + 0.5) * (1.0 - r.min(1.0) * 0.42);
            let color = if r < 0.12 {
                3
            } else if strength > 0.78 && noise > 0.63 {
                2
            } else if brain > 0.83 && noise > 0.72 {
                1
            } else {
                0
            };
            f.put(
                x as i32,
                y as i32,
                if mix(seed) & 1 == 0 { b'0' } else { b'1' },
                color,
            );
        }
    }
    // Two folded hemispheres form a dim neural layer behind the vortex.
    let cx = f.w as f64 / 2.0;
    let cy = top as f64 + h as f64 / 2.0;
    for side in 0usize..2 {
        let bx = cx + if side == 0 { -cx * 0.31 } else { cx * 0.31 };
        let rx = cx * 0.29;
        let ry = h as f64 * 0.34;
        for i in 0..180 {
            let a = i as f64 * std::f64::consts::TAU / 180.0;
            let fold = 1.0 + 0.045 * (a * 7.0 + side as f64).sin();
            f.binary(
                bx + rx * a.cos() * fold,
                cy + ry * a.sin() * fold,
                (i + side * 180) as u64,
                2,
            );
        }
        let nodes: Vec<_> = (0..16)
            .map(|i| {
                let a = i as f64 * 2.39996 + phase * 0.035;
                let r = unit((i * 31 + side * 701 + 8) as u64).sqrt() * 0.9;
                (bx + rx * r * a.cos(), cy + ry * r * a.sin())
            })
            .collect();
        for i in 0..nodes.len() {
            let mut near: Vec<_> = (0..nodes.len())
                .filter(|&j| j != i)
                .map(|j| {
                    let d = (nodes[i].0 - nodes[j].0).hypot(2.0 * (nodes[i].1 - nodes[j].1));
                    (j, d)
                })
                .collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1));
            for &(j, _) in near.iter().take(2) {
                if j > i {
                    f.line(nodes[i], nodes[j], (i * 71 + j * 13) as u64, 1);
                }
            }
            f.binary(nodes[i].0, nodes[i].1, (i + side * 16) as u64, 3);
        }
        for fold in -2i32..=2 {
            for j in 0..60 {
                let x = -0.82 + 1.64 * j as f64 / 59.0;
                let y = fold as f64 * 0.27 + 0.10 * (x * 9.0 + fold as f64).sin();
                if x * x + y * y < 0.85 {
                    f.binary(bx + rx * x, cy + ry * y, (j + 60 * (fold + 2)) as u64, 1);
                }
            }
        }
    }
}
#[derive(Clone, Copy)]
struct View {
    x: f64,
    y: f64,
    r: f64,
}
impl View {
    fn point(self, x: f64, y: f64, z: f64) -> (f64, f64) {
        let depth = 1.0 / (1.0 + z * 0.18);
        (
            self.x + 2.0 * self.r * x * depth,
            self.y + self.r * y * depth,
        )
    }
}
fn orbit(f: &mut Frame, v: View, radius: f64, seed: u64, color: u8) {
    for i in 0..160 {
        let a = i as f64 * std::f64::consts::TAU / 160.0;
        let (x, y) = v.point(
            radius * a.cos(),
            radius * a.sin() * 0.53,
            radius * a.sin() * 0.4,
        );
        f.binary(x, y, seed.wrapping_add(i), color);
    }
}
fn sphere(f: &mut Frame, x: f64, y: f64, r: f64, seed: u64, color: u8, tick: u64) {
    let r = r.max(0.7);
    for dy in -(r.ceil() as i32)..=r.ceil() as i32 {
        for dx in -((r * 2.0).ceil() as i32)..=(r * 2.0).ceil() as i32 {
            let nx = dx as f64 / (r * 2.0);
            let ny = dy as f64 / r;
            let d = nx * nx + ny * ny;
            if d <= 1.0 {
                let lit = (-nx * 0.55 - ny * 0.4 + (1.0 - d).sqrt() * 0.6).clamp(0.0, 1.0);
                let c = if lit < 0.28 {
                    2
                } else if lit > 0.82 {
                    9
                } else {
                    color
                };
                f.binary(
                    x + dx as f64,
                    y + dy as f64,
                    seed ^ (dx as i64 as u64).rotate_left(11)
                        ^ (dy as i64 as u64).rotate_left(29)
                        ^ (tick / 9),
                    c,
                );
            }
        }
    }
}
fn galaxy_shape(f: &mut Frame, v: View, seed: u64, tick: u64, mass: usize, selected: bool) {
    let count = (100.0 + (mass as f64).sqrt() * 42.0).min(2600.0) as u64;
    for i in 0..count {
        let t = unit(seed.wrapping_add(i * 19)).powf(0.72);
        let a = (i % 3) as f64 * std::f64::consts::TAU / 3.0
            + t * 8.0
            + tick as f64 * 0.012
            + (unit(seed.wrapping_add(i * 37)) - 0.5) * 0.65;
        let (x, y) = v.point(t * a.cos(), t * a.sin() * 0.53, t * a.sin() * 0.45);
        let c = if t < 0.14 {
            8
        } else if selected {
            if i % 5 == 0 {
                9
            } else {
                5
            }
        } else if i % 7 == 0 {
            6
        } else {
            4
        };
        f.binary(x, y, seed ^ i ^ (tick / 6), c);
    }
    if mass >= 2 {
        sphere(f, v.x, v.y, (v.r * 0.065).clamp(1.0, 5.0), seed, 8, tick);
    }
}
fn mass(g: &Galaxy) -> usize {
    g.systems.iter().map(|s| s.planets.len()).sum()
}
fn black_hole(f: &mut Frame, v: View, tick: u64) {
    let r = (v.r * 0.14).max(1.5);
    for dy in -(r.ceil() as i32)..=r.ceil() as i32 {
        for dx in -((r * 2.0).ceil() as i32)..=(r * 2.0).ceil() as i32 {
            let d = ((dx as f64 / (2.0 * r)).powi(2) + (dy as f64 / r).powi(2)).sqrt();
            if d < 1.0 {
                let color = if d > 0.72 { 8 } else { 10 };
                f.binary(
                    v.x + dx as f64,
                    v.y + dy as f64,
                    (dx as i64 as u64) ^ (dy as i64 as u64).rotate_left(9) ^ (tick / 4),
                    color,
                );
            }
        }
    }
}
fn system_shape(
    f: &mut Frame,
    v: View,
    s: &SolarSystem,
    nav: &Navigation,
    dynamic: &HashSet<String>,
) {
    let seed = s
        .key
        .bytes()
        .fold(1u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
    let tick = nav.tick;
    let n = s.planets.len();
    let visible = n.min(72);
    for i in 0..visible {
        let idx = i * n / visible;
        let p = &s.planets[idx];
        let r = 0.20 + 0.74 * (1.0 - (-((idx + 1) as f64) / 16.0).exp());
        if i % 4 == 0 || visible <= 12 {
            orbit(f, v, r, seed.wrapping_add(i as u64), 2);
        }
        let moving = p.dynamic;
        let a = unit(seed.wrapping_add(idx as u64)) * std::f64::consts::TAU
            + if moving {
                tick as f64 * (0.025 + 0.012 / (r + 0.1))
            } else {
                0.0
            };
        let (x, y) = v.point(r * a.cos(), r * a.sin() * 0.53, r * a.sin() * 0.4);
        let c = match p.kind {
            "image" => 6,
            "video" => 7,
            "audio" => 8,
            _ => 5,
        };
        let selected = idx == nav.planet;
        sphere(
            f,
            x,
            y,
            if selected { 2.5 } else { 1.15 },
            seed.wrapping_add(i as u64),
            if dynamic.contains(&p.key) { 9 } else { c },
            tick,
        );
        if selected {
            f.text((x as usize).saturating_add(3), y.max(0.0) as usize, "P", 9);
        }
    }
    if n > visible && !((0..visible).any(|i| i * n / visible == nav.planet)) {
        let p = &s.planets[nav.planet];
        let r = 0.20 + 0.74 * (1.0 - (-((nav.planet + 1) as f64) / 16.0).exp());
        let a = unit(seed.wrapping_add(nav.planet as u64)) * std::f64::consts::TAU
            + if p.dynamic {
                tick as f64 * (0.025 + 0.012 / (r + 0.1))
            } else {
                0.0
            };
        let (x, y) = v.point(r * a.cos(), r * a.sin() * 0.53, r * a.sin() * 0.4);
        sphere(f, x, y, 2.5, seed, 9, tick);
    }
    let r = (v.r * (0.07 + (n as f64 + 1.0).ln() * 0.015)).clamp(1.5, 12.0);
    sphere(f, v.x, v.y, r, seed, if n >= 2 { 8 } else { 3 }, tick);
}
fn render(
    scene: &Scene,
    nav: &Navigation,
    dynamic: &HashSet<String>,
    w: usize,
    h: usize,
    note: &str,
) -> Frame {
    let mut f = Frame::new(w.max(1), h.max(1));
    let (w, h) = (f.w, f.h);
    if h < 12 || w < 35 {
        f.text(0, 0, "Resize terminal to at least 35x12", 9);
        return f;
    }
    let bottom = h - 4;
    vortex(&mut f, nav.tick, 3, bottom);
    let cx = w as f64 / 2.0;
    let cy = (3 + bottom) as f64 / 2.0;
    let r = ((w as f64 / 4.0).min((bottom - 3) as f64 / 2.0) * 0.92).max(1.0);
    let v = View { x: cx, y: cy, r };
    match nav.level {
        0 => {
            let n = scene.galaxies.len();
            for (i, g) in scene.galaxies.iter().enumerate().take(100) {
                let gv = if n == 1 {
                    View {
                        r: r * (0.68 + (mass(g) as f64 + 1.0).ln() * 0.06).min(1.0),
                        ..v
                    }
                } else {
                    let a = i as f64 * 2.39996 + nav.tick as f64 * 0.002;
                    let d = 0.70 * ((i as f64 + 0.5) / n as f64).sqrt();
                    let (x, y) = v.point(d * a.cos(), d * a.sin() * 0.72, d * a.sin() * 0.25);
                    let size = r
                        * (0.53 / (n as f64).sqrt())
                        * (1.0 + (mass(g) as f64 + 1.0).ln() * 0.06).min(1.4);
                    View { x, y, r: size }
                };
                galaxy_shape(&mut f, gv, g.key, nav.tick, mass(g), i == nav.galaxy);
                f.text(
                    (gv.x + 3.0).max(0.0) as usize,
                    gv.y.max(3.0) as usize,
                    &format!("G{}", i + 1),
                    if i == nav.galaxy { 9 } else { 5 },
                );
            }
            if scene.holes > 0 {
                black_hole(&mut f, v, nav.tick);
            }
        }
        1 => {
            if let Some(g) = scene.galaxies.get(nav.galaxy) {
                galaxy_shape(&mut f, v, g.key, nav.tick, mass(g), false);
                for (i, s) in g.systems.iter().enumerate() {
                    let a = i as f64 * 2.39996 + nav.tick as f64 * 0.004;
                    let d = 0.20 + 0.75 * (1.0 - (-((i + 1) as f64) / 4.0).exp());
                    let (x, y) = v.point(d * a.cos(), d * a.sin() * 0.53, d * a.sin() * 0.4);
                    let sv = View {
                        x,
                        y,
                        r: (r * 0.18).clamp(2.0, 14.0),
                    };
                    if s.planets.len() >= 2 {
                        orbit(&mut f, sv, 0.8, i as u64, 3);
                    }
                    sphere(
                        &mut f,
                        x,
                        y,
                        (sv.r * 0.3).max(1.5),
                        i as u64,
                        if s.planets.len() >= 2 { 8 } else { 3 },
                        nav.tick,
                    );
                    for (j, p) in s.planets.iter().take(8).enumerate() {
                        let a = j as f64 * 2.4
                            + if p.dynamic {
                                nav.tick as f64 * 0.04
                            } else {
                                0.0
                            };
                        let (px, py) = sv.point(0.8 * a.cos(), 0.8 * a.sin() * 0.53, 0.0);
                        f.binary(px, py, j as u64, 5);
                    }
                    f.text(
                        (x + 3.0).max(0.0) as usize,
                        y.max(3.0) as usize,
                        &format!("S{}", i + 1),
                        if i == nav.system { 9 } else { 5 },
                    );
                }
            }
        }
        2 => {
            if let Some(s) = nav.system(scene) {
                system_shape(&mut f, v, s, nav, dynamic);
            }
        }
        _ => {
            if let Some(p) = nav.planet(scene) {
                orbit(&mut f, v, 0.93, 7, 3);
                sphere(
                    &mut f,
                    cx,
                    cy,
                    r * 0.76,
                    p.key
                        .bytes()
                        .fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)),
                    if p.kind == "audio" { 8 } else { 6 },
                    if p.dynamic { nav.tick } else { 0 },
                );
            }
        }
    }
    // Header and footer are always legible and stay within the visible screen.
    for y in [0, 1, 2, bottom, bottom + 1, bottom + 2, bottom + 3] {
        for x in 0..w {
            f.put(x as i32, y as i32, b' ', 0);
        }
    }
    let level = ["UNIVERSE", "GALAXY", "SOLAR SYSTEM", "PLANET"][nav.level];
    f.text(
        1,
        0,
        &format!(
            "FIBU / BINARY UNIVERSE   |   {level}   |   {}",
            if nav.paused { "PAUSED" } else { "LIVE" }
        ),
        9,
    );
    f.text(
        1,
        1,
        &format!(
            "Galaxies {}   Systems {}   Planets {}   Workers {}   Black holes {}",
            scene.galaxies.len(),
            scene
                .galaxies
                .iter()
                .map(|g| g.systems.len())
                .sum::<usize>(),
            scene.planets(),
            scene.workers,
            scene.holes
        ),
        5,
    );
    let g = scene
        .galaxies
        .get(nav.galaxy)
        .map_or("forming", |g| g.name.as_str());
    let s = nav.system(scene).map_or("forming", |s| s.name.as_str());
    f.text(
        1,
        bottom,
        &format!(
            "G{} {}  /  S{} {}  /  P{}",
            nav.galaxy + 1,
            g,
            nav.system + 1,
            s,
            nav.planet + 1
        ),
        8,
    );
    if let Some(p) = nav.planet(scene) {
        let motion = if p.dynamic { "dynamic" } else { "static" };
        f.text(
            1,
            bottom + 1,
            &format!("[{} / {}] {}", p.kind, motion, p.label),
            5,
        );
        f.text(1, bottom + 2, &format!("Source: {}", p.source), 3);
    } else {
        f.text(
            1,
            bottom + 1,
            "Waiting for organized knowledge. Run cortex or add data in another terminal.",
            5,
        );
    }
    f.text(
        1,
        bottom + 3,
        &format!(
            "+/- zoom  arrows or A/D select  0 universe  space pause  R refresh  Q quit  {note}"
        ),
        5,
    );
    f
}
pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    let (mut once, mut fps, mut width, mut height) = (false, 15u64, 100usize, 32usize);
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--once" {
            once = true;
            i += 1;
            continue;
        }
        let n = args
            .get(i + 1)
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or("expected numeric option")?;
        match args[i].as_str() {
            "--fps" if (1..=30).contains(&n) => fps = n as u64,
            "--width" if (1..=500).contains(&n) => width = n,
            "--height" if (1..=200).contains(&n) => height = n,
            _ => return Err("usage: space [--once] [--fps 1..30] [--width N] [--height N]".into()),
        }
        i += 2;
    }
    let mut scene = Scene::load(cfg)?;
    let mut nav = Navigation::default();
    let mut dynamic = HashSet::new();
    if once || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        print!(
            "{}",
            render(&scene, &nav, &dynamic, width, height, "snapshot").plain()
        );
        return Ok(());
    }
    let console = Console::open()?;
    let mut out = io::stdout().lock();
    out.write_all(b"\x1b[?1049h\x1b[?25l\x1b[?7l\x1b[40m\x1b[2J")
        .map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;
    let delay = Duration::from_millis(1000 / fps);
    let mut last_refresh = Instant::now();
    let mut last_size = Instant::now();
    let mut size = console.size();
    let mut note = String::new();
    loop {
        let start = Instant::now();
        let mut refresh = false;
        for key in console.keys() {
            match key {
                Key::Quit => return Ok(()),
                Key::Refresh => refresh = true,
                _ => nav.key(key, &scene),
            }
        }
        if refresh || last_refresh.elapsed() >= Duration::from_secs(2) {
            match Scene::load(cfg) {
                Ok(next) => {
                    let old = scene.keys();
                    dynamic.clear();
                    dynamic.extend(next.keys().difference(&old).cloned());
                    scene = next;
                    nav.clamp(&scene);
                    note.clear();
                }
                Err(e) => {
                    note = format!("refresh: {e}");
                }
            }
            last_refresh = Instant::now();
        }
        if last_size.elapsed() >= Duration::from_secs(1) {
            size = console.size();
            last_size = Instant::now();
        }
        if !nav.paused {
            nav.tick = nav.tick.wrapping_add(1);
        }
        let f = render(
            &scene,
            &nav,
            &dynamic,
            size.0.clamp(1, 500),
            size.1.clamp(1, 200),
            &note,
        );
        if out
            .write_all(f.ansi().as_bytes())
            .and_then(|_| out.flush())
            .is_err()
        {
            return Ok(());
        }
        if let Some(wait) = delay.checked_sub(start.elapsed()) {
            thread::sleep(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Scene {
        let planets = (0..100)
            .map(|i| Planet {
                key: format!("media:{i}"),
                kind: "video",
                label: format!("Knowledge {i}"),
                source: "source".into(),
                dynamic: i % 2 == 0,
            })
            .collect();
        Scene {
            galaxies: vec![Galaxy {
                key: u64::MAX,
                name: "Media".into(),
                systems: vec![SolarSystem {
                    key: "video".into(),
                    name: "Video".into(),
                    planets,
                }],
            }],
            workers: 3,
            holes: 1,
        }
    }
    #[test]
    fn navigation_and_all_views_render() {
        let scene = fixture();
        let mut nav = Navigation::default();
        let recent = HashSet::new();
        for level in 0..4 {
            let frame = render(&scene, &nav, &recent, 100, 32, "");
            let plain = frame.plain();
            assert!(plain.contains("FIBU / BINARY UNIVERSE"));
            assert_eq!(plain.lines().count(), 32);
            assert!(plain.lines().all(|line| line.len() == 100));
            assert!(frame.ansi().contains("\x1b[40m") || frame.ansi().contains("\x1b[38;2;"));
            if level < 3 {
                nav.key(Key::In, &scene);
            }
        }
        nav.key(Key::Left, &scene);
        assert_eq!(nav.planet, 99);
        let _ = render(&scene, &nav, &recent, 100, 32, "");
        nav.key(Key::Universe, &scene);
        assert_eq!(nav.level, 0);
    }
    #[test]
    fn empty_and_small_screens_are_safe() {
        let scene = Scene::default();
        let nav = Navigation::default();
        assert!(render(&scene, &nav, &HashSet::new(), 20, 5, "")
            .plain()
            .contains("Resize"));
        assert!(render(&scene, &nav, &HashSet::new(), 80, 24, "")
            .plain()
            .contains("Waiting"));
    }
}
