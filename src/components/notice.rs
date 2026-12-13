use std::time::Duration;

use gpui::{
    Context, FontWeight, IntoElement, ParentElement, Pixels, SharedString, Styled, Task, Window,
    div, prelude::*, px, rgb,
};

use crate::assets::CLOSE_ICON;
use crate::components::button::{ButtonCommon, ButtonSize};
use crate::components::icon_button::IconButton;
use crate::layout::main_content::ROOT_PADDING;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{DANGER, DANGER_SURFACE, surface, text};

const WIDTH: Pixels = px(480.);
/// How long an `Info` notice stays, counted again from when the pointer
/// leaves it. An error stays until it's closed.
const INFO_DURATION: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Error,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Notice {
    kind: NoticeKind,
    title: SharedString,
    /// Under the title, smaller: e.g. a file's path.
    detail: Option<SharedString>,
}

impl Notice {
    pub fn info(title: impl Into<SharedString>) -> Self {
        Self {
            kind: NoticeKind::Info,
            title: title.into(),
            detail: None,
        }
    }

    pub fn error(title: impl Into<SharedString>) -> Self {
        Self {
            kind: NoticeKind::Error,
            ..Self::info(title)
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// Boxes at the window's top center, newest last. To be drawn last, over
/// everything, dialogs included.
pub struct Notices {
    shown: Vec<Shown>,
    next_id: u64,
}

struct Shown {
    id: u64,
    notice: Notice,
    /// Closes it when it's done. Dropped, it's cancelled: while hovered, and
    /// with the notice.
    expiry: Option<Task<()>>,
}

impl Notices {
    pub fn new() -> Self {
        Self {
            shown: Vec::new(),
            next_id: 0,
        }
    }

    /// The same notice again replaces the one shown, rather than stacking:
    /// e.g. a save that keeps failing.
    pub fn show(&mut self, notice: Notice, cx: &mut Context<Self>) {
        self.shown.retain(|shown| shown.notice != notice);
        let id = self.next_id;
        self.next_id += 1;
        let expiry = (notice.kind == NoticeKind::Info).then(|| Self::expire(id, cx));
        self.shown.push(Shown { id, notice, expiry });
        cx.notify();
    }

    fn expire(id: u64, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(INFO_DURATION).await;
            this.update(cx, |this, cx| this.dismiss(id, cx)).ok();
        })
    }

    fn hovered(&mut self, id: u64, hovered: bool, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.iter_mut().find(|shown| shown.id == id) else {
            return;
        };
        if shown.notice.kind == NoticeKind::Info {
            shown.expiry = (!hovered).then(|| Self::expire(id, cx));
        }
    }

    fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        self.shown.retain(|shown| shown.id != id);
        cx.notify();
    }
}

impl Render for Notices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let boxes = self.shown.iter().map(|shown| {
            let id = shown.id;
            let notice = &shown.notice;
            let (border, background) = match notice.kind {
                NoticeKind::Info => (surface::BORDER, surface::RAISED1),
                NoticeKind::Error => (DANGER, DANGER_SURFACE),
            };
            div()
                .id(("notice", id))
                .w_full()
                .max_w(WIDTH)
                .flex()
                .flex_col()
                .pl_4()
                .pr_2()
                .py_1()
                .rounded_xl()
                .border(BORDER_WIDTH)
                .border_color(rgb(border))
                .bg(rgb(background))
                .shadow_md()
                // Keeps the pointer from what's under it.
                .occlude()
                .on_hover(cx.listener(move |this, &hovered, _, cx| this.hovered(id, hovered, cx)))
                // The button in the title's row, so it's level with the title
                // and stays at the top above a detail.
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .py_1()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(text::PRIMARY))
                                .child(notice.title.clone()),
                        )
                        .child(
                            IconButton::new(("close-notice", id), CLOSE_ICON)
                                .ghost(true)
                                .size(ButtonSize::Small)
                                .on_click(cx.listener(move |this, _, _, cx| this.dismiss(id, cx))),
                        ),
                )
                .children(notice.detail.clone().map(|detail| {
                    div()
                        // Over the title's bottom padding, which is there to
                        // keep a notice without a detail as tall.
                        .mt_neg_1()
                        .pr_2()
                        .pb_1()
                        .text_xs()
                        .text_color(rgb(text::SECONDARY))
                        .child(detail)
                }))
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .p(ROOT_PADDING)
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .children(boxes)
    }
}
