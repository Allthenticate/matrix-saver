use std::collections::{HashSet, VecDeque};

pub const LEVELS: u8 = 12;
pub const HEAD: u8 = LEVELS + 1;
const FAR_TOP_LEVEL: u8 = 6;
const FAR_FRACTION: f64 = 0.35;
const MUTATIONS_PER_CELL_SECOND: f64 = 0.04;
const LOGO_QUIET_LEVEL: u8 = 2;
const LOGO_REVEAL_SECONDS: f64 = 6.0;
const LOGO_RAMP_STEP_SECONDS: f64 = 0.07;
const MESSAGE_SPACING: usize = 2;

// Outline of app/flutter-app/assets/icons/allthenticate_standalone_green.svg, in its 341x147 viewBox.
const LOGO_SIZE: (f64, f64) = (341.0, 147.0);
const LOGO_POLYGONS: &[&[(f64, f64)]] = &[
    &[(42.8, 74.6), (0.0, 49.7), (0.2, 99.6), (42.8, 124.5), (80.5, 146.5), (80.6, 96.6), (64.7, 87.4)],
    &[(298.6, 75.1), (276.7, 87.9), (260.8, 97.1), (260.8, 147.1), (298.6, 125.0), (341.2, 100.1), (341.3, 50.2)],
    &[(221.8, 69.7), (255.9, 49.8), (290.3, 69.8), (332.9, 44.8), (256.0, -0.1), (179.2, 44.7)],
    &[
        (213.4, 74.6),
        (170.8, 49.6),
        (85.5, -0.2),
        (8.5, 44.7),
        (51.1, 69.7),
        (85.6, 49.6),
        (251.2, 147.1),
        (251.2, 96.6),
    ],
    &[(90.2, 96.7), (90.2, 146.6), (162.5, 104.3), (119.8, 79.3)],
];

/// One cell as the shader reads it: glyph index into the atlas, brightness level (0 = dark), 1 when mirrored.
pub type Cell = [u8; 4];

fn uniform(low: f64, high: f64) -> f64 {
    low + (high - low) * fastrand::f64()
}

fn randint(low: i64, high: i64) -> i64 {
    fastrand::i64(low..=high)
}

/// (distance behind the head, level) at each distance where the trail's level changes.
fn fade_steps(length: i64, top: u8) -> Vec<(i64, u8)> {
    let mut steps = Vec::new();
    let mut previous = None;
    for distance in 1..=length {
        let level = (f64::from(top) * (1.0 - distance as f64 / length as f64)).ceil() as u8;
        if previous != Some(level) {
            steps.push((distance, level));
            previous = Some(level);
        }
    }
    steps
}

/// Even-odd ray cast.
fn inside(polygon: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut hit = false;
    for (i, &(x0, y0)) in polygon.iter().enumerate() {
        let (x1, y1) = polygon[(i + 1) % polygon.len()];
        if (y0 > y) != (y1 > y) && x < x0 + (y - y0) * (x1 - x0) / (y1 - y0) {
            hit = !hit;
        }
    }
    hit
}

struct Drop {
    pos: f64,
    head: i64,
    length: i64,
    fades: Vec<(i64, u8)>,
}

/// Simulation for one monitor, writing what each cell shows into `cells`.
pub struct Rain {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    cell_w: f64,
    cell_h: f64,
    rain_glyphs: usize,
    glyphs: Vec<u8>,
    levels: Vec<u8>,
    far: Vec<bool>,
    speed: Vec<f64>,
    drops: Vec<VecDeque<Drop>>,
    spawn_in: Vec<f64>,
    messages: Vec<Vec<Option<u8>>>,
    locked: HashSet<usize>,
    pending: Vec<(usize, u8)>,
    fading: HashSet<usize>,
    message_in: f64,
    reveal_in: f64,
    hold: f64,
    fade_in: f64,
    logo_enabled: bool,
    logo: HashSet<usize>,
    quiet: HashSet<usize>,
    logo_pending: Vec<usize>,
    rising: HashSet<usize>,
    revealed: HashSet<usize>,
    dimming: HashSet<usize>,
    ramp_in: f64,
    logo_on: bool,
}

impl Rain {
    /// `messages` holds each message as atlas indices, None for a space; glyphs 0..rain_glyphs make the rain.
    pub fn new(
        width: u32,
        height: u32,
        cell: (u32, u32),
        rain_glyphs: usize,
        messages: Vec<Vec<Option<u8>>>,
        logo: bool,
    ) -> Self {
        let cols = (width / cell.0 + 1) as usize;
        let rows = (height / cell.1 + 1) as usize;
        let far: Vec<bool> = (0..cols).map(|_| fastrand::f64() < FAR_FRACTION).collect();
        let speed = far.iter().map(|&f| if f { uniform(6.0, 13.0) } else { uniform(14.0, 34.0) }).collect();
        Rain {
            cols,
            rows,
            cells: vec![[0; 4]; cols * rows],
            cell_w: f64::from(cell.0),
            cell_h: f64::from(cell.1),
            rain_glyphs,
            glyphs: (0..cols * rows).map(|_| fastrand::usize(..rain_glyphs) as u8).collect(),
            levels: vec![0; cols * rows],
            far,
            speed,
            drops: (0..cols).map(|_| VecDeque::new()).collect(),
            spawn_in: (0..cols).map(|_| uniform(0.0, 4.0)).collect(),
            messages,
            locked: HashSet::new(),
            pending: Vec::new(),
            fading: HashSet::new(),
            message_in: uniform(5.0, 12.0),
            reveal_in: 0.0,
            hold: 0.0,
            fade_in: 0.0,
            logo_enabled: logo,
            logo: HashSet::new(),
            quiet: HashSet::new(),
            logo_pending: Vec::new(),
            rising: HashSet::new(),
            revealed: HashSet::new(),
            dimming: HashSet::new(),
            ramp_in: 0.0,
            logo_on: false,
        }
    }

    fn idx(&self, col: usize, row: usize) -> usize {
        row * self.cols + col
    }

    fn random_glyph(&self) -> u8 {
        fastrand::usize(..self.rain_glyphs) as u8
    }

    pub fn step(&mut self, dt: f64) {
        for col in 0..self.cols {
            self.step_column(col, dt);
        }
        let mutations = ((self.cols * self.rows) as f64 * MUTATIONS_PER_CELL_SECOND * dt) as usize;
        for _ in 0..mutations.max(1) {
            let i = fastrand::usize(..self.cols * self.rows);
            if self.levels[i] != 0 {
                self.glyphs[i] = self.random_glyph();
                self.put(i, self.levels[i]);
            }
        }
        if !self.messages.is_empty() {
            self.step_message(dt);
        }
        if self.logo_enabled {
            self.step_logo(dt);
        }
        self.step_fading(dt);
    }

    fn step_column(&mut self, col: usize, dt: f64) {
        let top = if self.far[col] { FAR_TOP_LEVEL } else { LEVELS };
        let mut drops = std::mem::take(&mut self.drops[col]);
        self.spawn_in[col] -= dt;
        if self.spawn_in[col] <= 0.0 {
            let length = randint(6, 8.max((self.rows as f64 * 0.55) as i64));
            drops.push_back(Drop { pos: 0.0, head: -1, length, fades: fade_steps(length, top) });
            self.spawn_in[col] =
                length as f64 / self.speed[col] * uniform(0.6, 1.4) + uniform(0.2, 2.5);
        }
        for drop in drops.iter_mut() {
            drop.pos += self.speed[col] * dt;
            while drop.head < drop.pos as i64 {
                drop.head += 1;
                self.advance(col, drop, top);
            }
        }
        if drops.front().is_some_and(|d| d.head - d.length >= self.rows as i64) {
            drops.pop_front();
        }
        self.drops[col] = drops;
    }

    fn advance(&mut self, col: usize, drop: &Drop, top: u8) {
        let rows = self.rows as i64;
        if drop.head < rows {
            let i = self.idx(col, drop.head as usize);
            self.glyphs[i] = self.random_glyph();
            self.put(i, if self.far[col] { top } else { HEAD });
        }
        for &(distance, level) in &drop.fades {
            let row = drop.head - distance;
            if (0..rows).contains(&row) {
                self.put(self.idx(col, row as usize), level);
            }
        }
    }

    fn put(&mut self, i: usize, mut level: u8) {
        if self.logo_on {
            if self.revealed.contains(&i) {
                level = HEAD;
            } else if self.rising.contains(&i) {
                level = level.max(self.levels[i]);
            } else if self.quiet.contains(&i) {
                level = level.min(LOGO_QUIET_LEVEL);
            }
        }
        self.set(i, level);
    }

    fn set(&mut self, i: usize, level: u8) {
        self.levels[i] = level;
        if !self.locked.contains(&i) {
            self.cells[i] = [self.glyphs[i], level, 1, 0];
        }
    }

    fn step_message(&mut self, dt: f64) {
        if !self.pending.is_empty() {
            self.reveal_in -= dt;
            if self.reveal_in <= 0.0 {
                let (i, glyph) = self.pending.pop().unwrap();
                self.locked.insert(i);
                self.cells[i] = [glyph, HEAD, 0, 0];
                self.reveal_in = 0.07;
                self.hold = 4.0;
            }
        } else if !self.locked.is_empty() {
            self.hold -= dt;
            if self.hold <= 0.0 {
                let cells: Vec<usize> = self.locked.drain().collect();
                for &i in &cells {
                    self.put(i, LEVELS);
                }
                self.fading.extend(cells);
                self.message_in = uniform(12.0, 25.0);
            }
        } else {
            self.message_in -= dt;
            if self.message_in <= 0.0 {
                self.start_message();
            }
        }
    }

    fn start_message(&mut self) {
        let text = self.messages[fastrand::usize(..self.messages.len())].clone();
        let span = text.len() * MESSAGE_SPACING;
        if span + 2 >= self.cols {
            self.message_in = 30.0;
            return;
        }
        let first_col = randint(1, (self.cols - span - 1) as i64) as usize;
        let row = randint((self.rows / 5) as i64, (self.rows * 4 / 5) as i64) as usize;
        self.pending = text
            .iter()
            .enumerate()
            .filter_map(|(k, glyph)| glyph.map(|g| (self.idx(first_col + k * MESSAGE_SPACING, row), g)))
            .collect();
        fastrand::shuffle(&mut self.pending);
    }

    fn step_logo(&mut self, dt: f64) {
        if !self.logo_pending.is_empty() {
            let batch = ((self.logo.len() as f64 * dt / LOGO_REVEAL_SECONDS).round() as usize).max(1);
            for _ in 0..batch.min(self.logo_pending.len()) {
                let i = self.logo_pending.pop().unwrap();
                self.rising.insert(i);
            }
        }
        self.ramp_in -= dt;
        if self.ramp_in <= 0.0 {
            self.ramp_in = LOGO_RAMP_STEP_SECONDS;
            self.ramp();
        }
    }

    /// Reveal the logo at a new random position.
    pub fn start_logo(&mut self) {
        (self.logo, self.quiet) = self.logo_cells();
        self.logo_on = true;
        self.dimming = self.quiet.iter().copied().filter(|&i| self.levels[i] > LOGO_QUIET_LEVEL).collect();
        let mut order: Vec<usize> = self.logo.iter().copied().collect();
        fastrand::shuffle(&mut order);
        self.logo_pending = order;
    }

    /// Dissolve the logo back into the rain.
    pub fn stop_logo(&mut self) {
        let mut lit: Vec<usize> = self.revealed.iter().copied().collect();
        lit.extend(self.rising.iter().copied().filter(|&i| self.levels[i] != 0));
        self.logo_on = false;
        self.logo_pending.clear();
        self.rising.clear();
        self.revealed.clear();
        self.dimming.clear();
        for &i in &lit {
            self.put(i, LEVELS);
        }
        self.fading.extend(lit);
    }

    fn ramp(&mut self) {
        for i in self.rising.clone() {
            let level = HEAD.min(self.levels[i] + 1);
            self.set(i, level);
            if level == HEAD {
                self.rising.remove(&i);
                self.revealed.insert(i);
            }
        }
        for i in self.dimming.clone() {
            let level = self.levels[i];
            if level <= LOGO_QUIET_LEVEL {
                self.dimming.remove(&i);
            } else {
                self.set(i, level - 1);
            }
        }
    }

    fn step_fading(&mut self, dt: f64) {
        self.fade_in -= dt;
        if self.fade_in > 0.0 {
            return;
        }
        self.fade_in = 0.1;
        for i in self.fading.clone() {
            let level = self.levels[i].saturating_sub(1);
            self.put(i, level);
            if level == 0 {
                self.fading.remove(&i);
            }
        }
    }

    /// (logo cells, the one-cell halo around them) for the logo at a random spot on the display.
    fn logo_cells(&self) -> (HashSet<usize>, HashSet<usize>) {
        let (cols, rows) = (self.cols, self.rows);
        if cols < 40 {
            return (HashSet::new(), HashSet::new());
        }
        let (cw, ch) = (self.cell_w, self.cell_h);
        let (width, height) = (cols as f64 * cw, rows as f64 * ch);
        let scale = (0.6 * width / LOGO_SIZE.0).min(0.3 * height / LOGO_SIZE.1);
        let left = uniform(cw, width - LOGO_SIZE.0 * scale - cw);
        let top = uniform(ch, height - LOGO_SIZE.1 * scale - ch);
        let mut logo = HashSet::new();
        let row_end = rows.min(((top + LOGO_SIZE.1 * scale) / ch) as usize + 1);
        let col_end = cols.min(((left + LOGO_SIZE.0 * scale) / cw) as usize + 1);
        for row in (top / ch) as usize..row_end {
            let y = ((row as f64 + 0.5) * ch - top) / scale;
            for col in (left / cw) as usize..col_end {
                let x = ((col as f64 + 0.5) * cw - left) / scale;
                if LOGO_POLYGONS.iter().any(|polygon| inside(polygon, x, y)) {
                    logo.insert((col, row));
                }
            }
        }
        let mut halo = HashSet::new();
        for &(col, row) in &logo {
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (c, r) = (col as i64 + dx, row as i64 + dy);
                    if (0..cols as i64).contains(&c) && (0..rows as i64).contains(&r) {
                        halo.insert((c as usize, r as usize));
                    }
                }
            }
        }
        let to_idx = |&(c, r): &(usize, usize)| r * cols + c;
        let halo = halo.difference(&logo).map(to_idx).collect();
        (logo.iter().map(to_idx).collect(), halo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_steps_end_dark() {
        let steps = fade_steps(10, LEVELS);
        assert_eq!(steps.first(), Some(&(1, 11)));
        assert_eq!(steps.last(), Some(&(10, 0)));
    }

    #[test]
    fn rain_lights_cells_and_logo_fits() {
        let mut rain = Rain::new(2160, 3840, (15, 23), 76, vec![vec![Some(80), None, Some(81)]], true);
        for _ in 0..300 {
            rain.step(1.0 / 30.0);
        }
        assert!(rain.cells.iter().any(|c| c[1] == HEAD));
        rain.start_logo();
        assert!(!rain.logo.is_empty());
        assert!(rain.logo.iter().all(|&i| i < rain.cols * rain.rows));
    }
}
