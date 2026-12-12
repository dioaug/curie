//! A row of tabs, each with a count, one of them selected: the task list's
//! filters, the board's cards or columns.

use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, rgb,
};

use crate::theme::colors::{surface, text};

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    tabs: Vec<(SharedString, usize)>,
    selected: usize,
    on_select: Option<SelectHandler>,
}

impl Tabs {
    /// `selected` is an index into the tabs, in the order they're added.
    pub fn new(id: impl Into<ElementId>, selected: usize) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected,
            on_select: None,
        }
    }

    pub fn tab(mut self, label: impl Into<SharedString>, count: usize) -> Self {
        self.tabs.push((label.into(), count));
        self
    }

    /// Called with the clicked tab's index.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = window.use_keyed_state(self.id.clone(), cx, |_, _| None::<usize>);
        let hovered_tab = *hovered.read(cx);
        let tabs = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(i, (label, count))| {
                let selected = i == self.selected;
                let hovered = hovered.clone();
                // The mode indicator's box, so the two match.
                div()
                    .id(i)
                    .px_2()
                    .h_6()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .pt(px(2.))
                    .rounded_md()
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgb(surface::RAISED1)))
                    .text_color(if selected || hovered_tab == Some(i) {
                        rgb(text::STRONG)
                    } else {
                        rgb(text::SECONDARY)
                    })
                    .on_hover(move |is_hovered, _, cx| {
                        hovered.update(cx, |hovered, cx| {
                            if *is_hovered {
                                *hovered = Some(i);
                            } else if *hovered == Some(i) {
                                *hovered = None;
                            }
                            cx.notify();
                        });
                    })
                    .when_some(self.on_select.clone(), |d, on_select| {
                        d.on_click(move |_, window, cx| on_select(i, window, cx))
                    })
                    .child(label)
                    .child(
                        div()
                            .text_color(rgb(text::SECONDARY))
                            .child(count.to_string()),
                    )
            });
        div()
            .id(self.id)
            .flex()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .children(tabs)
    }
}
