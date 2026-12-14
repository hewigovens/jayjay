use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window, div};

use super::RepoTabs;
use crate::app::actions::{
    ActivateRepoTab, CloseWindow, NextRepoTab, PreviousRepoTab, ReopenClosedRepoTab,
};

impl Render for RepoTabs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .key_context("RepoTabs")
            .on_action(cx.listener(|tabs, _: &CloseWindow, window, cx| {
                tabs.close(tabs.active, window, cx);
            }))
            .on_action(cx.listener(|tabs, _: &NextRepoTab, window, cx| {
                tabs.activate_relative(1, window, cx);
            }))
            .on_action(cx.listener(|tabs, _: &PreviousRepoTab, window, cx| {
                tabs.activate_relative(-1, window, cx);
            }))
            .on_action(cx.listener(|tabs, action: &ActivateRepoTab, window, cx| {
                tabs.activate(action.index, window, cx);
            }))
            .on_action(cx.listener(|tabs, _: &ReopenClosedRepoTab, _, cx| {
                tabs.reopen_closed(cx);
            }))
            .child(self.active_tab().clone())
    }
}
