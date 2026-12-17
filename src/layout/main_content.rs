use gpui::{Div, IntoElement, ParentElement, Pixels, Styled, div, px, rgba};

use crate::mode::WorkspaceMode;
use crate::theme::colors::surface;

pub const ROOT_PADDING: Pixels = px(16.);
/// At every view's sides, roomier than `ROOT_PADDING`; the titles line up
/// with it.
pub const WIDE_PADDING: Pixels = px(40.);

const HEADER_HEIGHT: Pixels = px(58.);

/// The column of bands, filling the space over the footer.
pub fn main_content_wrapper() -> Div {
    div().flex_1().w_full().min_h_0().flex().flex_col()
}

pub fn main_content_header(
    content: impl Styled + IntoElement,
    max_width: impl Into<Option<Pixels>>,
) -> Div {
    div()
        .w_full()
        .h(HEADER_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .px(ROOT_PADDING)
        .child(constrain(content, max_width.into()))
}

/// Takes the height the header leaves, and the band's full width,
/// edge to edge: the content sets its own padding (`ROOT_PADDING`, to line up
/// with the header) and width, e.g. so a scroll area's scrollbar
/// sits at the window's edge. A scrolling list scrolls inside it.
pub fn main_content(content: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex_1()
        // Lets the content shrink and scroll instead of growing the band.
        .min_h(px(0.))
        .flex()
        .child(content)
}

/// Fades a band while Switch mode has the keys in the sidebar. Painted over it,
/// in the view's background: gpui applies an opacity to each thing painted, not
/// to the band as a whole, so one would weaken a scroll area's edge fades too,
/// and show the content they hide.
pub fn faded_in_switch_mode(band: Div, workspace_mode: Option<WorkspaceMode>) -> Div {
    if workspace_mode == Some(WorkspaceMode::Switch) {
        band.relative().child(
            div()
                .absolute()
                .inset_0()
                // 60% opacity: leaves 40% of the band.
                .bg(rgba(surface::BASE << 8 | 0x99)),
        )
    } else {
        band
    }
}

fn constrain<E: Styled>(content: E, max_width: Option<Pixels>) -> E {
    let content = content.w_full();
    match max_width {
        Some(width) if width > px(0.) => content.max_w(width).mx_auto(),
        _ => content,
    }
}

pub const CONTENT_MAX_WIDTH: Pixels = px(560.);

/// A row of the task list: the list spans the band, its rows the column the
/// header uses.
pub fn in_column<E: Styled>(row: E) -> E {
    row.w_full().max_w(CONTENT_MAX_WIDTH).mx_auto()
}
