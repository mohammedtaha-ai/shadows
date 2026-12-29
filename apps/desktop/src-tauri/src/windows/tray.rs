//! One job: the words of the tray's menu, which the main page gives in the person's language.
use tauri::menu::MenuItem;
use tauri::{Manager, Wry};

/// Each line of the menu. English until the page has loaded its language file.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayTexts {
    pub open: String,
    pub show_companion: String,
    pub hide_companion: String,
    pub quit: String,
    pub quit_and_stop: String,
}

impl Default for TrayTexts {
    fn default() -> Self {
        Self {
            open: "Open Shadows".into(),
            show_companion: "Show AYLUL".into(),
            hide_companion: "Hide AYLUL".into(),
            quit: "Quit Shadows".into(),
            quit_and_stop: "Quit and stop Shadows".into(),
        }
    }
}

/// The lines whose words never change with what the app does.
pub(super) struct TrayItems {
    pub open: MenuItem<Wry>,
    pub quit: MenuItem<Wry>,
    pub quit_and_stop: MenuItem<Wry>,
}

pub fn set_texts(
    app: &tauri::AppHandle,
    companion: &super::companion::Handle,
    texts: TrayTexts,
) -> Result<(), tauri::Error> {
    if let Some(items) = app.try_state::<TrayItems>() {
        items.open.set_text(&texts.open)?;
        items.quit.set_text(&texts.quit)?;
        items.quit_and_stop.set_text(&texts.quit_and_stop)?;
    }
    super::companion::name_toggle(app, companion, texts.show_companion, texts.hide_companion);
    Ok(())
}
