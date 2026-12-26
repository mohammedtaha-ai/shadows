// Native focus and bounds for the explicit compact editor.
use super::{model, placement, publish, snapshot, state::CompanionState, Handle};
use tauri::Manager;

#[derive(Default)]
pub(super) struct Placement {
    closed: Option<(i32, i32)>,
    opened: Option<(i32, i32)>,
    return_focus: Option<(isize, u32)>,
}
pub fn open_bounds(closed: (i32, i32), scale: f64) -> (i32, i32, u32, u32) {
    (
        closed.0 - (28.0 * scale).round() as i32,
        closed.1,
        (296.0 * scale).round() as u32,
        (320.0 * scale).round() as u32,
    )
}
pub fn closed_origin(open: (i32, i32), scale: f64) -> (i32, i32) {
    (open.0 + (28.0 * scale).round() as i32, open.1)
}
pub fn panel_bounds(closed: (i32, i32), scale: f64) -> (i32, i32, u32, u32) {
    (
        closed.0 - (400.0 * scale).round() as i32,
        closed.1 - (140.0 * scale).round() as i32,
        (640.0 * scale).round() as u32,
        (520.0 * scale).round() as u32,
    )
}
pub fn panel_closed_origin(open: (i32, i32), scale: f64) -> (i32, i32) {
    (
        open.0 + (400.0 * scale).round() as i32,
        open.1 + (140.0 * scale).round() as i32,
    )
}
pub(super) fn fit(app: &tauri::AppHandle, handle: &Handle, initial: bool) -> Result<(), String> {
    fit_to(app, handle, initial, None)
}
/// `asked`: the origin and size just given to the window. GTK takes them later, and a window
/// asked for its bounds before that answers with the old ones.
fn fit_to(
    app: &tauri::AppHandle,
    handle: &Handle,
    initial: bool,
    asked: Option<((i32, i32), (u32, u32))>,
) -> Result<(), String> {
    let asked = asked.filter(|_| cfg!(not(windows)));
    let w = app
        .get_webview_window("companion")
        .ok_or("companion_unavailable")?;
    let size = match asked {
        Some((_, (width, height))) => tauri::PhysicalSize::new(width, height),
        None => w.outer_size().map_err(|_| "companion_position_failed")?,
    };
    let mut monitors = w
        .available_monitors()
        .map_err(|_| "companion_position_failed")?;
    let preferred = w
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten());
    if let Some(preferred) = preferred {
        monitors.sort_by_key(|m| m.position() != preferred.position());
    }
    let areas: Vec<_> = monitors
        .iter()
        .map(|m| {
            let a = m.work_area();
            (a.position.x, a.position.y, a.size.width, a.size.height)
        })
        .collect();
    let origin = if let Some((origin, _)) = asked {
        Some(origin)
    } else if initial {
        let kept = *handle.store.shared.origin.lock().unwrap();
        kept.filter(|&origin| placement::on_a_screen((size.width, size.height), origin, &areas))
    } else {
        w.outer_position().ok().map(|p| (p.x, p.y))
    };
    if let Some((x, y, width, height)) =
        placement::fit_companion((size.width, size.height), origin, &areas)
    {
        if (width, height) != (size.width, size.height) {
            w.set_size(tauri::PhysicalSize::new(width, height))
                .map_err(|_| "companion_position_failed")?;
        }
        let at = asked.map_or_else(
            || w.outer_position().ok().map(|p| (p.x, p.y)),
            |(origin, _)| Some(origin),
        );
        if at != Some((x, y)) {
            w.set_position(tauri::PhysicalPosition::new(x, y))
                .map_err(|_| "companion_position_failed")?;
        }
        *handle.store.shared.origin.lock().unwrap() = Some((x, y));
    }
    Ok(())
}
/// The window may have been dragged while it was larger: her place is where it closed.
fn remember_closed(handle: &Handle) {
    let closed = *handle.store.shared.origin.lock().unwrap();
    if let Some(closed) = closed {
        super::remember_place(handle, closed);
    }
}
/// Where the window stands after `fit_to`: outside Windows, where it was just put.
fn placed(window: &tauri::WebviewWindow, handle: &Handle) -> Result<(i32, i32), &'static str> {
    if cfg!(not(windows)) {
        if let Some(origin) = *handle.store.shared.origin.lock().unwrap() {
            return Ok(origin);
        }
    }
    let at = window
        .outer_position()
        .map_err(|_| "companion_position_failed")?;
    Ok((at.x, at.y))
}
pub fn refresh(app: &tauri::AppHandle, handle: &Handle) -> Result<CompanionState, String> {
    let Some(context) = handle
        .store
        .shared
        .editor_context
        .get()
        .and_then(|read| read())
    else {
        return Ok(snapshot(handle));
    };
    apply_context(app, handle, context)
}
fn apply_context(
    app: &tauri::AppHandle,
    handle: &Handle,
    editor: super::EditorContext,
) -> Result<CompanionState, String> {
    let super::EditorContext {
        scope,
        context,
        agent,
    } = editor;
    if snapshot(handle).composer.scope != scope {
        set_input(app, handle, false)?;
    }
    model(handle, |m| m.composer_context(scope, context, agent));
    Ok(publish(app, handle))
}
pub fn set_input(
    app: &tauri::AppHandle,
    handle: &Handle,
    open: bool,
) -> Result<CompanionState, String> {
    if open && snapshot(handle).panel.open {
        set_panel(app, handle, false, vec![])?;
    }
    let current = snapshot(handle);
    if current.composer.open == open {
        return Ok(current);
    }
    let w = app
        .get_webview_window("companion")
        .ok_or("companion_unavailable")?;
    if open && (!current.visible || !current.render_allowed || current.error.is_some()) {
        return Err("companion_input_unavailable".into());
    }
    let scale = w.scale_factor().map_err(|_| "companion_position_failed")?;
    let pos = w
        .outer_position()
        .map_err(|_| "companion_position_failed")?;
    if open {
        let rect = open_bounds((pos.x, pos.y), scale);
        {
            let mut placement = handle.store.shared.input.lock().unwrap();
            placement.closed = Some((pos.x, pos.y));
            placement.return_focus = super::no_activate::previous_foreground(&w);
        }
        let result = (|| {
            w.set_size(tauri::PhysicalSize::new(rect.2, rect.3))
                .map_err(|_| "companion_position_failed")?;
            w.set_position(tauri::PhysicalPosition::new(rect.0, rect.1))
                .map_err(|_| "companion_position_failed")?;
            fit_to(
                app,
                handle,
                false,
                Some(((rect.0, rect.1), (rect.2, rect.3))),
            )?;
            let fitted = placed(&w, handle)?;
            handle.store.shared.input.lock().unwrap().opened = Some(fitted);
            w.set_focusable(true)
                .map_err(|_| "companion_focus_failed")?;
            // Background show bypasses Tao's cached visibility. Explicit open may
            // synchronize it: otherwise Tao set_focus silently treats us as hidden.
            w.show().map_err(|_| "companion_focus_failed")?;
            w.set_focus().map_err(|_| "companion_focus_failed")?;
            Ok::<_, String>(())
        })();
        if result.is_err() {
            let _ = w.set_focusable(false);
            let _ = w.set_size(tauri::LogicalSize::new(240.0, 240.0));
            let _ = w.set_position(pos);
            return result.map(|_| current);
        }
    } else {
        w.set_focusable(false)
            .map_err(|_| "companion_focus_failed")?;
        let origin = {
            let placement = handle.store.shared.input.lock().unwrap();
            if placement.opened == Some((pos.x, pos.y)) {
                placement
                    .closed
                    .unwrap_or_else(|| closed_origin((pos.x, pos.y), scale))
            } else {
                closed_origin((pos.x, pos.y), scale)
            }
        };
        w.set_size(tauri::LogicalSize::new(240.0, 240.0))
            .map_err(|_| "companion_position_failed")?;
        w.set_position(tauri::PhysicalPosition::new(origin.0, origin.1))
            .map_err(|_| "companion_position_failed")?;
        let closed = (240.0 * scale).round() as u32;
        fit_to(app, handle, false, Some((origin, (closed, closed))))?;
        let previous = handle
            .store
            .shared
            .input
            .lock()
            .unwrap()
            .return_focus
            .take();
        super::no_activate::restore_foreground(&w, previous);
    }
    model(handle, |m| m.input(open));
    if !open {
        remember_closed(handle);
    }
    Ok(publish(app, handle))
}
pub fn set_panel(
    app: &tauri::AppHandle,
    handle: &Handle,
    open: bool,
    agents: Vec<super::SurfaceAgent>,
) -> Result<CompanionState, String> {
    if open && snapshot(handle).composer.open {
        set_input(app, handle, false)?;
    }
    let current = snapshot(handle);
    if current.panel.open == open {
        if open {
            model(handle, |model| model.panel(open, agents));
        }
        return Ok(publish(app, handle));
    }
    let window = app
        .get_webview_window("companion")
        .ok_or("companion_unavailable")?;
    if open && (!current.visible || !current.render_allowed || current.error.is_some()) {
        return Err("companion_input_unavailable".into());
    }
    let scale = window
        .scale_factor()
        .map_err(|_| "companion_position_failed")?;
    let position = window
        .outer_position()
        .map_err(|_| "companion_position_failed")?;
    if open {
        let rect = panel_bounds((position.x, position.y), scale);
        {
            let mut placement = handle.store.shared.input.lock().unwrap();
            placement.closed = Some((position.x, position.y));
            placement.return_focus = super::no_activate::previous_foreground(&window);
        }
        let result = (|| {
            window
                .set_size(tauri::PhysicalSize::new(rect.2, rect.3))
                .map_err(|_| "companion_position_failed")?;
            window
                .set_position(tauri::PhysicalPosition::new(rect.0, rect.1))
                .map_err(|_| "companion_position_failed")?;
            fit_to(
                app,
                handle,
                false,
                Some(((rect.0, rect.1), (rect.2, rect.3))),
            )?;
            let fitted = placed(&window, handle)?;
            handle.store.shared.input.lock().unwrap().opened = Some(fitted);
            window
                .set_focusable(true)
                .map_err(|_| "companion_focus_failed")?;
            window.show().map_err(|_| "companion_focus_failed")?;
            window.set_focus().map_err(|_| "companion_focus_failed")?;
            Ok::<_, String>(())
        })();
        if result.is_err() {
            let _ = window.set_focusable(false);
            let _ = window.set_size(tauri::LogicalSize::new(240.0, 240.0));
            let _ = window.set_position(position);
            return result.map(|_| current);
        }
    } else {
        window
            .set_focusable(false)
            .map_err(|_| "companion_focus_failed")?;
        let origin = {
            let placement = handle.store.shared.input.lock().unwrap();
            if placement.opened == Some((position.x, position.y)) {
                placement
                    .closed
                    .unwrap_or_else(|| panel_closed_origin((position.x, position.y), scale))
            } else {
                panel_closed_origin((position.x, position.y), scale)
            }
        };
        window
            .set_size(tauri::LogicalSize::new(240.0, 240.0))
            .map_err(|_| "companion_position_failed")?;
        window
            .set_position(tauri::PhysicalPosition::new(origin.0, origin.1))
            .map_err(|_| "companion_position_failed")?;
        let closed = (240.0 * scale).round() as u32;
        fit_to(app, handle, false, Some((origin, (closed, closed))))?;
        let previous = handle
            .store
            .shared
            .input
            .lock()
            .unwrap()
            .return_focus
            .take();
        super::no_activate::restore_foreground(&window, previous);
    }
    model(handle, |model| model.panel(open, agents));
    if !open {
        remember_closed(handle);
    }
    Ok(publish(app, handle))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_bounds_preserve_the_character_anchor_and_fit_the_whole_surface() {
        for scale in [1.0, 1.25, 2.0] {
            let closed = (-500, 300);
            let rect = panel_bounds(closed, scale);
            assert_eq!(panel_closed_origin((rect.0, rect.1), scale), closed);
            let fitted = super::super::placement::fit_companion(
                (rect.2, rect.3),
                Some((rect.0, rect.1)),
                &[(-1920, 0, 1920, 1080)],
            )
            .unwrap();
            assert!(fitted.0 >= -1920 && fitted.1 >= 0);
            assert!(fitted.0 + fitted.2 as i32 <= 0);
            assert!(fitted.1 + fitted.3 as i32 <= 1080);
        }
    }
    #[test]
    fn open_bounds_centres_the_character() {
        assert_eq!(open_bounds((1664, 784), 1.0), (1636, 784, 296, 320));
        assert_eq!(open_bounds((1664, 784), 1.5), (1622, 784, 444, 480));
    }
    #[test]
    fn open_then_close_restores_exact_origin() {
        for (x, y, scale) in [(1664, 784, 1.0), (-500, 300, 1.25), (0, 0, 2.0)] {
            let rect = open_bounds((x, y), scale);
            assert_eq!(closed_origin((rect.0, rect.1), scale), (x, y));
        }
    }
    #[test]
    fn open_at_bottom_right_edge_fits_whole_rectangle() {
        let rect = open_bounds((1664, 784), 1.0);
        let fitted = super::super::placement::fit_companion(
            (rect.2, rect.3),
            Some((rect.0, rect.1)),
            &[(0, 0, 1920, 1040)],
        )
        .unwrap();
        assert_eq!(fitted, (1608, 704, 296, 320));
        let negative = super::super::placement::fit_companion(
            (296, 320),
            Some((-500, 300)),
            &[(-1920, 0, 1920, 1080)],
        )
        .unwrap();
        assert_eq!(negative, (-500, 300, 296, 320));
    }
}
