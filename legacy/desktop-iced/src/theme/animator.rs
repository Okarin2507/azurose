use std::time::Instant;

use iced::Color;

use super::Tokens;
use crate::motion::{Ease, dur};

/// Fades the whole token set when the playing cover or light/dark mode changes.
#[derive(Debug, Clone)]
pub struct ThemeAnimator {
    from: Tokens,
    to: Tokens,
    pub current: Tokens,
    started_at: Option<Instant>,
}

impl ThemeAnimator {
    pub fn new(tokens: Tokens) -> Self {
        Self {
            from: tokens,
            to: tokens,
            current: tokens,
            started_at: None,
        }
    }

    pub fn target(&self) -> &Tokens {
        &self.to
    }

    pub fn set_target(&mut self, target: Tokens, animate: bool) {
        if !animate || near(&self.current, &target) {
            *self = Self::new(target);
            return;
        }
        self.from = Tokens::lerp(&self.current, &target, 0.0);
        self.current = self.from;
        self.to = target;
        self.started_at = Some(Instant::now());
    }

    pub fn is_animating(&self) -> bool {
        self.started_at.is_some()
    }

    pub fn finish(&mut self) {
        *self = Self::new(self.to);
    }

    pub fn tick_at(&mut self, now: Instant) -> bool {
        let Some(start) = self.started_at else {
            return false;
        };
        let raw = (now.saturating_duration_since(start).as_secs_f32()
            / dur::MEDIUM_4.as_secs_f32())
        .clamp(0.0, 1.0);
        if raw >= 1.0 {
            self.finish();
            return false;
        }
        let ease = Ease::Standard.apply(raw);
        self.current = Tokens::lerp(&self.from, &self.to, ease);
        true
    }
}

fn approx_eq_color(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.002 && (a.g - b.g).abs() < 0.002 && (a.b - b.b).abs() < 0.002
}

/// Same mode, and colors too close to be worth a fade.
fn near(a: &Tokens, b: &Tokens) -> bool {
    a.dark == b.dark
        && approx_eq_color(a.primary, b.primary)
        && approx_eq_color(a.glow, b.glow)
        && approx_eq_color(a.surface, b.surface)
}

#[cfg(test)]
mod tests {
    use super::*;
    use azurose_core::CoverPalette;
    use std::time::Duration;

    const TEAL: CoverPalette = CoverPalette {
        accent: [40, 200, 160],
        glow: [20, 120, 100],
        vivid: true,
    };

    #[test]
    fn snaps_without_animation_and_interpolates_with_animation() {
        let base = Tokens::material(CoverPalette::DEFAULT, true);
        let mut anim = ThemeAnimator::new(base);
        let target = Tokens::material(TEAL, true);
        anim.set_target(target, false);
        assert!(!anim.is_animating());
        assert_eq!(anim.current, target);

        anim.set_target(base, true);
        let t0 = Instant::now();
        assert!(anim.is_animating());
        assert!(anim.tick_at(t0 + Duration::from_millis(200)));
        assert_ne!(anim.current.primary, target.primary);
        assert_ne!(anim.current.primary, base.primary);
        assert!(!anim.tick_at(t0 + Duration::from_millis(450)));
        assert_eq!(anim.current, base);

        anim.set_target(target, true);
        anim.finish();
        assert!(!anim.is_animating());
        assert_eq!(anim.current, target);
    }

    #[test]
    fn a_scheme_switch_fades_colors_and_updates_target_mode() {
        let dark = Tokens::material(CoverPalette::DEFAULT, true);
        let mut anim = ThemeAnimator::new(dark);
        let light = Tokens::material(TEAL, false);
        anim.set_target(light, true);
        assert!(anim.is_animating());
        assert!(!anim.current.dark);
        assert_eq!(anim.current.radius, light.radius);
        assert_eq!(anim.current.surface, dark.surface);
        assert_eq!(anim.target(), &light);
    }
}
