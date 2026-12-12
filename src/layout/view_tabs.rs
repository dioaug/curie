//! The tabs in a view's footer that switch what it shows: the task list's
//! filters, the board's cards or columns. Tab and Shift+Tab move through
//! them.

use gpui::prelude::FluentBuilder;
use gpui::{App, Div, ElementId, IntoElement, ParentElement, Styled, Window, div, px, rgb, svg};

use crate::assets::REPEAT_ICON;
use crate::components::tabs::Tabs;
use crate::components::tooltip::Tooltip;
use crate::theme::colors::text;

pub trait ViewTab: Copy + PartialEq + 'static {
    /// In the order they're shown.
    const ALL: &'static [Self];
    /// Tab on the last goes back to the first, and Shift+Tab on the first to
    /// the last; an icon after the tabs says so. Otherwise they stop there.
    const CYCLIC_NAVIGATION: bool = false;

    fn label(self) -> &'static str;

    /// The next one along `ALL`, or the previous.
    fn step(self, forward: bool) -> Self {
        let i = Self::ALL.iter().position(|&tab| tab == self).unwrap_or(0);
        let last = Self::ALL.len() - 1;
        let i = match (forward, Self::CYCLIC_NAVIGATION) {
            (true, _) if i < last => i + 1,
            (true, true) => 0,
            (false, _) if i > 0 => i - 1,
            (false, true) => last,
            _ => i,
        };
        Self::ALL[i]
    }

    /// As `step`, past any tab not `enabled`; where there's none to go to,
    /// this one.
    fn step_among(self, forward: bool, enabled: impl Fn(Self) -> bool) -> Self {
        let mut tab = self;
        loop {
            let next = tab.step(forward);
            // At an end, or round to this one.
            if next == tab || next == self {
                return self;
            }
            if enabled(next) {
                return next;
            }
            tab = next;
        }
    }
}

/// Each tab with its `count`, dimmed if `disabled`; a click on one that isn't
/// calls `on_select` with the tab.
pub fn view_tabs<T: ViewTab>(
    id: &'static str,
    selected: T,
    count: impl Fn(T) -> usize,
    disabled: impl Fn(T) -> bool,
    on_select: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Div {
    let index = T::ALL.iter().position(|&tab| tab == selected);
    let mut tabs = Tabs::new(id, index.unwrap_or(0));
    for &tab in T::ALL {
        tabs = tabs.tab(tab.label(), count(tab)).disabled(disabled(tab));
    }
    let tabs = tabs.on_select(move |i, window, cx| on_select(T::ALL[i], window, cx));
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(tabs)
        .when(T::CYCLIC_NAVIGATION, |d| {
            d.child(cyclic_navigation_icon(id))
        })
}

fn cyclic_navigation_icon(id: &'static str) -> impl IntoElement {
    let icon = div().flex().child(
        svg()
            .path(REPEAT_ICON)
            .size(px(14.))
            .text_color(rgb(text::MUTED)),
    );
    Tooltip::new(
        ElementId::Name(format!("{id}-cyclic-navigation").into()),
        "Cyclic Navigation",
    )
    .child(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Stops {
        A,
        B,
        C,
    }

    impl ViewTab for Stops {
        const ALL: &'static [Self] = &[Stops::A, Stops::B, Stops::C];

        fn label(self) -> &'static str {
            ""
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Cycles {
        A,
        B,
    }

    impl ViewTab for Cycles {
        const ALL: &'static [Self] = &[Cycles::A, Cycles::B];
        const CYCLIC_NAVIGATION: bool = true;

        fn label(self) -> &'static str {
            ""
        }
    }

    #[test]
    fn step_stops_at_the_ends() {
        assert_eq!(Stops::A.step(true), Stops::B);
        assert_eq!(Stops::B.step(true), Stops::C);
        assert_eq!(Stops::C.step(true), Stops::C);
        assert_eq!(Stops::C.step(false), Stops::B);
        assert_eq!(Stops::A.step(false), Stops::A);
    }

    #[test]
    fn step_among_skips_tabs_not_enabled() {
        assert_eq!(Stops::A.step_among(true, |tab| tab != Stops::B), Stops::C);
        assert_eq!(Stops::C.step_among(false, |tab| tab != Stops::B), Stops::A);
        assert_eq!(Stops::B.step_among(true, |tab| tab != Stops::C), Stops::B);
        assert_eq!(Cycles::A.step_among(true, |tab| tab != Cycles::B), Cycles::A);
        assert_eq!(Cycles::B.step_among(false, |tab| tab != Cycles::A), Cycles::B);
    }

    #[test]
    fn step_goes_around_with_cyclic_navigation() {
        assert_eq!(Cycles::A.step(true), Cycles::B);
        assert_eq!(Cycles::B.step(true), Cycles::A);
        assert_eq!(Cycles::A.step(false), Cycles::B);
        assert_eq!(Cycles::B.step(false), Cycles::A);
    }
}
