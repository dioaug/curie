use std::time::{Duration, Instant};

use gpui::{Div, Rgba, Styled, Window, div, rgb};

use crate::theme::BORDER_WIDTH;
use crate::theme::colors::text;

/// How long something just added flashes for.
pub const FLASH_DURATION: Duration = Duration::from_millis(800);

/// White's opacity as the flash starts.
const PEAK_OPACITY: f32 = 0.15;

/// Over something added at `added_at`, while it lasts: white, fading
/// out, so the eye finds what was added. It covers its parent, border and
/// all, so the parent must be relatively positioned; the caller rounds it to
/// match. Asks for the next frame, to fade on.
///
/// Timed from `added_at` rather than from when it's first drawn, as gpui's
/// animations are, so it carries on when its item is drawn under a new id,
/// as when it moves.
pub fn flash(added_at: Option<Instant>, window: &mut Window) -> Option<Div> {
    let opacity = opacity(added_at?.elapsed())?;
    window.request_animation_frame();
    Some(
        div()
            .absolute()
            // Its parent's border is outside the box it's placed in.
            .top(-BORDER_WIDTH)
            .bottom(-BORDER_WIDTH)
            .left(-BORDER_WIDTH)
            .right(-BORDER_WIDTH)
            .bg(Rgba {
                a: opacity,
                ..rgb(text::STRONG)
            }),
    )
}

/// The flash's opacity `elapsed` after it began: at its peak at once, then
/// fading, quickly at first. `None` once it's over.
fn opacity(elapsed: Duration) -> Option<f32> {
    let progress = elapsed.as_secs_f32() / FLASH_DURATION.as_secs_f32();
    (progress < 1.).then(|| PEAK_OPACITY * (1. - progress).powi(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flash_starts_at_its_peak_and_fades_away() {
        assert_eq!(opacity(Duration::ZERO), Some(PEAK_OPACITY));
        let half = opacity(FLASH_DURATION / 2).unwrap();
        assert!(0. < half && half < PEAK_OPACITY);
        assert_eq!(opacity(FLASH_DURATION), None);
        assert_eq!(opacity(FLASH_DURATION * 2), None);
    }
}
