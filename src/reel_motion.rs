//! How the reel moves: a position in fonts (2.0 = the third font), pushed by wheel, hand and keys.
//! No drawing and no egui here, so the feel can be tested with plain numbers.

/// What drives the reel right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Standing on a font.
    Rest,
    /// Following a hand or a touchpad.
    Held,
    /// Coasting, with a notch at every font.
    Free,
    /// Springing to `want`.
    Aim,
}

/// Fonts per second a hard flick of the wheel or the hand can reach.
const WHEEL_TOP: f32 = 46.0;
const HAND_TOP: f32 = 60.0;
/// Wheel notches closer together than this belong to one quick turn.
const QUICK: f64 = 0.09;
/// This many quick notches in a row throw the reel instead of stepping it.
const THROW_AFTER: u32 = 2;
/// Touchpad travel, in points, for one font.
const TOUCH_UNIT: f32 = 90.0;
/// A touchpad quiet for this long has let go.
const TOUCH_IDLE: f64 = 0.07;
/// Farther jumps land this close and spring the rest, so the fonts between are never loaded.
const JUMP: f32 = 6.0;
/// Integration steps per frame; keeps the stiff springs steady at 30 fps.
const SUBSTEPS: u32 = 8;
/// Longest frame the physics believes in; a stall must not fling the reel.
const MAX_DT: f32 = 0.034;

pub struct Motion {
    pub pos: f32,
    want: f32,
    vel: f32,
    mode: Mode,
    last_wheel: f64,
    quick: u32,
    /// Set while a touchpad moves the reel: when it counts as let go.
    touch_until: Option<f64>,
    /// The person asked the system for less motion: nothing coasts or springs.
    pub calm: bool,
}

impl Motion {
    pub fn new() -> Self {
        Self { pos: 0.0, want: 0.0, vel: 0.0, mode: Mode::Rest, last_wheel: f64::NEG_INFINITY, quick: 0, touch_until: None, calm: false }
    }

    pub fn at_rest(&self) -> bool {
        self.mode == Mode::Rest
    }

    /// Fonts per second, in either direction.
    pub fn speed(&self) -> f32 {
        self.vel.abs()
    }

    /// Whether the reel ran into either end of `len` fonts.
    pub fn past_end(&self, len: usize) -> bool {
        self.pos < -0.06 || self.pos > last(len) + 0.06
    }

    /// The font nearest the middle of a reel of `len` fonts.
    pub fn nearest(&self, len: usize) -> usize {
        (self.pos.round().max(0.0) as usize).min(len.saturating_sub(1))
    }

    /// Stands still on font `k`.
    pub fn place(&mut self, k: usize) {
        self.pos = k as f32;
        self.want = self.pos;
        self.stop(Mode::Rest);
    }

    /// The list under the reel changed and the same font moved from `from` to `to`.
    pub fn shift(&mut self, from: usize, to: usize) {
        let by = to as f32 - from as f32;
        self.pos += by;
        self.want += by;
    }

    /// Springs to font `k`, clamped to the ends.
    pub fn spin_to(&mut self, k: i64, len: usize) {
        self.want = k.clamp(0, last(len) as i64) as f32;
        self.touch_until = None;
        self.mode = Mode::Aim;
        let gap = self.want - self.pos;
        if gap.abs() > JUMP {
            self.pos = self.want - JUMP * gap.signum();
            self.vel = 0.0;
        }
    }

    /// `by` fonts on from where the reel is headed, so quick key presses add up.
    pub fn step_by(&mut self, by: i64, len: usize) {
        let from = if self.mode == Mode::Aim { self.want } else { self.pos.round() };
        self.spin_to(from as i64 + by, len);
    }

    /// Mouse wheel turned `notches` (positive goes down the list): one notch, one font; turning
    /// it quickly throws the reel.
    pub fn wheel(&mut self, notches: f32, now: f64, len: usize) {
        self.quick = if now - self.last_wheel < QUICK { self.quick + 1 } else { 0 };
        self.last_wheel = now;
        self.touch_until = None;
        let sign = notches.signum();
        if self.quick <= THROW_AFTER || self.calm {
            return self.step_by((sign * notches.abs().round().max(1.0)) as i64, len);
        }
        if self.mode != Mode::Free {
            self.vel = self.vel.abs().max(6.0) * sign;
        }
        self.mode = Mode::Free;
        let kept = if self.vel.signum() == sign { self.vel } else { 0.0 };
        self.vel = (kept + sign * 5.0).clamp(-WHEEL_TOP, WHEEL_TOP);
    }

    /// Fingers on a touchpad moved the list by `points`: the reel follows them.
    pub fn touch(&mut self, points: f32, now: f64, len: usize) {
        let by = points / TOUCH_UNIT;
        self.mode = Mode::Held;
        self.pos = (self.pos + by).clamp(-0.35, last(len) + 0.35);
        self.vel = by * 40.0;
        self.touch_until = Some(now + TOUCH_IDLE);
    }

    /// A hand takes hold: whatever was moving stops.
    pub fn grab(&mut self) {
        self.stop(Mode::Held);
    }

    /// The hand is at `pos`; past the ends the reel gives, but less and less.
    pub fn drag_to(&mut self, pos: f32, len: usize) {
        let end = last(len);
        self.pos = if pos < 0.0 {
            pos * 0.3
        } else if pos > end {
            end + (pos - end) * 0.3
        } else {
            pos
        };
    }

    /// The hand lets go at `vel` fonts per second.
    pub fn release(&mut self, vel: f32) {
        self.mode = Mode::Free;
        self.vel = vel.clamp(-HAND_TOP, HAND_TOP);
    }

    /// Moves on by `dt` seconds. True while more frames are needed.
    pub fn advance(&mut self, dt: f32, now: f64, len: usize) -> bool {
        if len == 0 {
            self.place(0);
            return false;
        }
        if self.touch_until.is_some_and(|t| now >= t) {
            self.touch_until = None;
            self.mode = Mode::Free;
            self.vel *= 0.4;
        }
        if self.calm && matches!(self.mode, Mode::Free | Mode::Aim) {
            let k = if self.mode == Mode::Aim { self.want } else { self.pos.round() };
            self.place(k.clamp(0.0, last(len)) as usize);
            return false;
        }
        match self.mode {
            Mode::Rest => return false,
            Mode::Held => return self.touch_until.is_some(),
            Mode::Free | Mode::Aim => {}
        }
        let end = last(len);
        self.want = self.want.min(end);
        let h = dt.clamp(0.0, MAX_DT) / SUBSTEPS as f32;
        for _ in 0..SUBSTEPS {
            self.vel += self.pull(end) * h;
            self.pos += self.vel * h;
        }
        let goal = if self.mode == Mode::Aim { self.want } else { self.pos.round().clamp(0.0, end) };
        if (self.pos - goal).abs() < 0.004 && self.vel.abs() < 0.06 {
            self.place(goal as usize);
        }
        self.mode != Mode::Rest
    }

    /// Acceleration at the current position: the end stop, the spring to `want`, or the notches.
    fn pull(&self, end: f32) -> f32 {
        if self.pos < 0.0 || self.pos > end {
            let edge = self.pos.clamp(0.0, end);
            -420.0 * (self.pos - edge) - 24.0 * self.vel
        } else if self.mode == Mode::Aim {
            -260.0 * (self.pos - self.want) - 23.0 * self.vel
        } else {
            let drag = if self.vel.abs() < 4.6 { 6.5 } else { 1.5 };
            -30.0 * (std::f32::consts::TAU * self.pos.fract()).sin() - drag * self.vel
        }
    }

    fn stop(&mut self, mode: Mode) {
        self.vel = 0.0;
        self.touch_until = None;
        self.mode = mode;
    }
}

fn last(len: usize) -> f32 {
    len.saturating_sub(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Runs until the reel stands still; panics when it never does.
    fn settle(m: &mut Motion, now: f64, len: usize) -> f32 {
        for i in 0..3000 {
            if !m.advance(DT, now + i as f64 * DT as f64, len) {
                return i as f32 * DT;
            }
        }
        panic!("still moving at {} ({:?})", m.pos, m.mode);
    }

    #[test]
    fn one_notch_is_one_font() {
        let mut m = Motion::new();
        m.wheel(1.0, 0.0, 50);
        let took = settle(&mut m, 0.0, 50);
        assert_eq!(m.pos, 1.0);
        assert!(took < 1.0, "a step should feel immediate, took {took}s");
        m.wheel(-1.0, 5.0, 50);
        settle(&mut m, 5.0, 50);
        assert_eq!(m.pos, 0.0);
    }

    #[test]
    fn quick_turning_throws_the_reel_and_it_lands_on_a_font() {
        let mut m = Motion::new();
        for i in 0..8 {
            let now = i as f64 * 0.03;
            m.wheel(1.0, now, 500);
            m.advance(0.03, now, 500);
        }
        settle(&mut m, 1.0, 500);
        assert!(m.pos > 9.0, "coasted past the 8 notches turned, got {}", m.pos);
        assert_eq!(m.pos, m.pos.round());
    }

    #[test]
    fn the_ends_hold() {
        for (start, vel) in [(1, -60.0), (8, 60.0)] {
            let mut m = Motion::new();
            m.place(start);
            m.release(vel);
            settle(&mut m, 0.0, 10);
            assert!((0.0..=9.0).contains(&m.pos), "{}", m.pos);
        }
        let mut m = Motion::new();
        m.step_by(-5, 10);
        settle(&mut m, 0.0, 10);
        assert_eq!(m.pos, 0.0);
        m.spin_to(99, 10);
        settle(&mut m, 0.0, 10);
        assert_eq!(m.pos, 9.0);
    }

    #[test]
    fn far_jumps_skip_the_fonts_between() {
        let mut m = Motion::new();
        m.spin_to(900, 1000);
        assert_eq!(m.pos, 894.0);
        settle(&mut m, 0.0, 1000);
        assert_eq!(m.pos, 900.0);
    }

    #[test]
    fn a_touchpad_moves_it_smoothly_then_it_drops_into_a_notch() {
        let mut m = Motion::new();
        m.place(3);
        m.touch(45.0, 0.0, 50);
        assert_eq!(m.pos, 3.5);
        assert!(m.advance(DT, 0.02, 50), "keeps asking for frames until the fingers stop");
        settle(&mut m, 0.1, 50);
        assert_eq!(m.pos, m.pos.round());
    }

    #[test]
    fn a_held_reel_stays_put_and_gives_at_the_ends() {
        let mut m = Motion::new();
        m.release(20.0);
        m.grab();
        assert!(!m.advance(DT, 0.0, 10));
        m.drag_to(-1.0, 10);
        assert_eq!(m.pos, -0.3);
        m.drag_to(10.0, 10);
        assert!((m.pos - 9.3).abs() < 1e-4);
    }

    #[test]
    fn less_motion_means_no_coasting_and_no_springs() {
        let mut m = Motion::new();
        m.calm = true;
        for i in 0..6 {
            m.wheel(1.0, i as f64 * 0.01, 50);
            assert!(!m.advance(DT, i as f64 * 0.01, 50));
        }
        assert_eq!(m.pos, 6.0);
        m.drag_to(8.4, 50);
        m.release(40.0);
        assert!(!m.advance(DT, 1.0, 50));
        assert_eq!(m.pos, 8.0);
    }

    #[test]
    fn a_changed_list_keeps_the_font_and_an_empty_one_is_safe() {
        let mut m = Motion::new();
        m.place(4);
        m.shift(4, 40);
        assert_eq!((m.pos, m.nearest(100)), (40.0, 40));
        m.step_by(1, 100);
        assert!(!m.advance(DT, 0.0, 0));
        assert_eq!((m.pos, m.nearest(0)), (0.0, 0));
    }

    #[test]
    fn a_stalled_frame_does_not_fling_it() {
        let mut m = Motion::new();
        m.place(5);
        m.step_by(1, 50);
        for _ in 0..200 {
            m.advance(4.0, 0.0, 50);
            assert!((4.0..=7.5).contains(&m.pos), "{}", m.pos);
        }
        assert_eq!(m.pos, 6.0);
    }
}
