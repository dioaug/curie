use gpui::{Div, IntoElement, ParentElement, Pixels, Styled, div, px};

use crate::mode::WorkspaceMode;

pub const ROOT_PADDING: Pixels = px(16.);
/// At every view's sides, roomier than `ROOT_PADDING`; the titles line up
/// with it.
pub const WIDE_PADDING: Pixels = px(40.);
/// At every view's footer's sides.
pub const FOOTER_PADDING: Pixels = px(24.);

const HEADER_HEIGHT: Pixels = px(58.);
const FOOTER_HEIGHT: Pixels = px(50.);

/// The column of bands, filling the space beside the sidebar.
pub fn main_content_wrapper() -> Div {
    div().flex_1().min_w(px(0.)).h_full().flex().flex_col()
}

pub fn main_content_header(
    content: impl Styled + IntoElement,
    max_width: impl Into<Option<Pixels>>,
) -> Div {
    fixed_band(HEADER_HEIGHT, content, max_width.into())
}

/// Takes the height the header and footer leave, and the band's full width,
/// edge to edge: the content sets its own padding (`ROOT_PADDING`, to line up
/// with the header and footer) and width, e.g. so a scroll area's scrollbar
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

/// Fades a band while Switch mode has the keys in the sidebar.
pub fn faded_in_switch_mode<E: Styled>(band: E, workspace_mode: Option<WorkspaceMode>) -> E {
    if workspace_mode == Some(WorkspaceMode::Switch) {
        band.opacity(0.4)
    } else {
        band
    }
}

pub fn main_content_footer(
    content: impl Styled + IntoElement,
    max_width: impl Into<Option<Pixels>>,
) -> Div {
    fixed_band(FOOTER_HEIGHT, content, max_width.into())
}

fn fixed_band(
    height: Pixels,
    content: impl Styled + IntoElement,
    max_width: Option<Pixels>,
) -> Div {
    div()
        .w_full()
        .h(height)
        .flex_none()
        .flex()
        .items_center()
        .px(ROOT_PADDING)
        .child(constrain(content, max_width))
}

fn constrain<E: Styled>(content: E, max_width: Option<Pixels>) -> E {
    let content = content.w_full();
    match max_width {
        Some(width) if width > px(0.) => content.max_w(width).mx_auto(),
        _ => content,
    }
}

pub const CONTENT_MAX_WIDTH: Pixels = px(720.);

/// A row of the task list: the list spans the band, its rows the column the
/// header and footer use.
pub fn in_column<E: Styled>(row: E) -> E {
    row.w_full().max_w(CONTENT_MAX_WIDTH).mx_auto()
}
