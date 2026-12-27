//! The icon beside the clock. It says how Iris is doing while the window is closed, opens the window and quits.
use crate::control::Input;
use iris_core::APP_NAME;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Wry,
};
use tokio::sync::mpsc::UnboundedSender;

pub struct Tray {
    app: AppHandle,
    icon: TrayIcon,
    status: MenuItem<Wry>,
    said: String,
}

impl Tray {
    /// Only for the interface thread. An error means that this desktop has no way to show the icon.
    pub fn new(app: &AppHandle, tx: UnboundedSender<Input>) -> tauri::Result<Self> {
        let status = MenuItem::with_id(app, "status", APP_NAME, false, None::<&str>)?;
        let open = MenuItem::with_id(app, "open", format!("Open {APP_NAME}"), true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", format!("Quit {APP_NAME}"), true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&status, &PredefinedMenuItem::separator(app)?, &open, &quit])?;
        let mut b = TrayIconBuilder::with_id("iris")
            .title(APP_NAME)
            .tooltip(APP_NAME)
            .menu(&menu)
            .show_menu_on_left_click(false);
        if let Some(i) = app.default_window_icon() {
            b = b.icon(i.clone());
        }
        let clicked = tx.clone();
        let icon = b
            .on_menu_event(move |_, e| {
                let _ = match e.id().as_ref() {
                    "open" => tx.send(Input::Open),
                    "quit" => tx.send(Input::Quit),
                    _ => Ok(()),
                };
            })
            .on_tray_icon_event(move |_, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    let _ = clicked.send(Input::Open);
                }
            })
            .build(app)?;
        Ok(Self { app: app.clone(), icon, status, said: String::new() })
    }
    /// The first line of the menu, and what the icon says under the mouse.
    pub fn say(&mut self, text: &str) {
        if self.said == text {
            return;
        }
        self.said = text.into();
        let (icon, status, text) = (self.icon.clone(), self.status.clone(), text.to_string());
        // Not waited for: an open menu may keep the interface thread busy.
        let _ = self.app.run_on_main_thread(move || {
            // Windows underlines the letter behind a single &.
            let _ = status.set_text(text.replace('&', "&&"));
            let _ = icon.set_tooltip(Some(format!("{APP_NAME}: {text}")));
        });
    }
}
