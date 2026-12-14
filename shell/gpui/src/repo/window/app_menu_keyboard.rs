#[cfg(not(target_os = "macos"))]
use gpui::App;
use gpui::{Context, Keystroke, Window};

use super::RepoWindow;
#[cfg(not(target_os = "macos"))]
use crate::repo::window::app_menu::{MenuRow, WindowMenuState};

impl RepoWindow {
    #[cfg(not(target_os = "macos"))]
    pub(super) fn window_menu_state(&self, cx: &App) -> WindowMenuState {
        WindowMenuState {
            steps: self.vm.read(cx).operation_steps().cloned(),
            restores_operation: self.selected_restorable_operation(cx).is_some(),
            operation_log_shown: self.layout.operation_log_visible(),
        }
    }

    /// Arrow keys walk the open menu, Enter runs the selected item; Escape is the window's Dismiss. Under the tab strip the menus cascade, so Up and Down pick a menu until Right or Enter steps into it.
    #[cfg(not(target_os = "macos"))]
    pub(super) fn handle_app_menu_key(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = self.app_menu.as_ref() else {
            return false;
        };
        // A shortcut moves on to whatever it opens, so the menu shouldn't keep claiming keys.
        if key.modifiers.modified() {
            self.close_app_menu(cx);
            return false;
        }
        let state = self.window_menu_state(cx);
        let rows = MenuRow::for_menu(&menu.menu_name, &state, cx);
        let picking_menu = self.shows_tab_strip(cx) && menu.selected.is_none();
        match key.key.as_str() {
            "down" | "up" if picking_menu => {
                self.step_app_menu(key.key == "down", false, &state, cx);
            }
            "right" | "enter" if picking_menu => {
                let first = MenuRow::step(&rows, None, true);
                if let Some(menu) = self.app_menu.as_mut() {
                    menu.selected = first;
                }
                cx.notify();
            }
            "left" | "right" if self.shows_tab_strip(cx) => {
                if key.key == "left"
                    && let Some(menu) = self.app_menu.as_mut()
                {
                    menu.selected = None;
                    cx.notify();
                }
            }
            "down" | "up" => {
                let selected = MenuRow::step(&rows, menu.selected, key.key == "down");
                if let Some(menu) = self.app_menu.as_mut() {
                    menu.selected = selected;
                }
                cx.notify();
            }
            "enter" => {
                let Some(MenuRow::Action { action, .. }) = menu
                    .selected
                    .and_then(|ix| rows.get(ix))
                    .filter(|row| row.is_selectable())
                else {
                    return false;
                };
                let action = action.boxed_clone();
                self.close_app_menu(cx);
                window.dispatch_action(action, cx);
            }
            "left" | "right" => self.step_app_menu(key.key == "right", true, &state, cx),
            _ => return false,
        }
        true
    }

    /// Opens the menu after or before the open one, wrapping at the ends.
    #[cfg(not(target_os = "macos"))]
    fn step_app_menu(
        &mut self,
        forward: bool,
        select_first: bool,
        state: &WindowMenuState,
        cx: &mut Context<Self>,
    ) {
        let names: Vec<_> = cx
            .get_menus()
            .unwrap_or_default()
            .into_iter()
            .map(|menu| menu.name)
            .collect();
        let Some(current) = self
            .open_app_menu_name()
            .and_then(|open| names.iter().position(|name| name == open))
        else {
            return;
        };
        let next = if forward {
            (current + 1) % names.len()
        } else {
            current.checked_sub(1).unwrap_or(names.len() - 1)
        };
        let name = names[next].clone();
        let first = select_first
            .then(|| MenuRow::step(&MenuRow::for_menu(&name, state, cx), None, true))
            .flatten();
        self.open_named_app_menu(name, first, cx);
    }

    #[cfg(target_os = "macos")]
    pub(super) fn handle_app_menu_key(
        &mut self,
        _key: &Keystroke,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> bool {
        false
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn select_app_menu_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(menu) = self.app_menu.as_mut()
            && menu.selected != Some(ix)
        {
            menu.selected = Some(ix);
            cx.notify();
        }
    }
}
