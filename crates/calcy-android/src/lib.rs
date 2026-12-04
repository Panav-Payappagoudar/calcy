//! Calcy Android Slint library crate and `NativeActivity` entry point.

pub mod controller;

pub use controller::{AndroidController, MobileHistoryItem, MobileSnapshot};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

slint::include_modules!();

fn sync_mobile(window: &MobileWindow, ctrl: &AndroidController) {
    let snap = ctrl.snapshot();
    window.set_angle_label(snap.angle_label.into());
    window.set_numeric_label(snap.numeric_label.into());
    window.set_format_label(snap.format_label.into());
    window.set_precision(snap.precision);
    window.set_is_dark(snap.is_dark);
    window.set_expression(snap.expression.into());
    window.set_result_text(snap.result_text.into());
    window.set_approx_hint(snap.approx_hint.into());
    window.set_exact_badge(snap.exact_badge.into());
    window.set_is_error(snap.is_error);

    let history: Vec<MobileHistoryEntry> = ctrl
        .history_items()
        .into_iter()
        .map(|h| MobileHistoryEntry {
            expression: h.expression.into(),
            output: h.output.into(),
            is_error: h.is_error,
        })
        .collect();
    window.set_history_model(ModelRc::new(VecModel::from(history)));
}

fn update_mobile_units(window: &MobileWindow, cat_idx: usize) {
    let units: Vec<SharedString> = AndroidController::unit_symbols_for_category(cat_idx)
        .into_iter()
        .map(SharedString::from)
        .collect();
    let max_idx = units.len().saturating_sub(1) as i32;
    window.set_category_units(ModelRc::new(VecModel::from(units)));
    window.set_from_unit_idx(0);
    window.set_to_unit_idx(if max_idx >= 1 { 1 } else { 0 });
}

fn run_mobile_conversion(
    window: &MobileWindow,
    ctrl: &AndroidController,
    val_str: &str,
    from_idx: i32,
    to_idx: i32,
) {
    let cat_idx = window.get_selected_category_idx().max(0) as usize;
    let units = AndroidController::unit_symbols_for_category(cat_idx);
    let Some(from) = units.get(from_idx.max(0) as usize) else {
        return;
    };
    let Some(to) = units.get(to_idx.max(0) as usize) else {
        return;
    };
    let (out, is_err) = ctrl.convert_panel(val_str, from, to);
    window.set_conv_output(out.into());
    window.set_conv_error(is_err);
}

/// Constructs and wires a [`MobileWindow`] backed by [`AndroidController`].
pub fn build_mobile_window(
    initial: AndroidController,
) -> Result<MobileWindow, slint::PlatformError> {
    let window = MobileWindow::new()?;
    let controller = Rc::new(RefCell::new(initial));

    sync_mobile(&window, &controller.borrow());
    let cats: Vec<SharedString> = AndroidController::unit_category_labels()
        .into_iter()
        .map(SharedString::from)
        .collect();
    window.set_unit_categories(ModelRc::new(VecModel::from(cats)));
    window.set_selected_category_idx(2);
    update_mobile_units(&window, 2);
    run_mobile_conversion(&window, &controller.borrow(), "100", 0, 1);

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_evaluate_clicked(move |raw| {
            let mut ctrl = c.borrow_mut();
            let _ = ctrl.evaluate_expression(&raw);
            if let Some(win) = w.upgrade() {
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_append_token(move |tok| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.append_token(&tok);
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_backspace_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.backspace();
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_clear_all_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.clear_all();
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_toggle_angle(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.toggle_angle_mode();
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_cycle_numeric(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.cycle_numeric_mode();
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_cycle_format(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.cycle_number_format();
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_set_precision_preset(move |p| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.set_precision(p.max(1) as usize);
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_toggle_theme(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.toggle_theme();
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_recall_history(move |idx| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.recall_history(idx.max(0) as usize);
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_clear_history_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.clear_history();
                sync_mobile(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_select_unit_category(move |idx| {
            if let Some(win) = w.upgrade() {
                update_mobile_units(&win, idx.max(0) as usize);
                let val = win.get_conv_input().to_string();
                let from_idx = win.get_from_unit_idx();
                let to_idx = win.get_to_unit_idx();
                run_mobile_conversion(&win, &c.borrow(), &val, from_idx, to_idx);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_convert_units(move |val, from_idx, to_idx| {
            if let Some(win) = w.upgrade() {
                run_mobile_conversion(&win, &c.borrow(), &val, from_idx, to_idx);
            }
        });
    }

    Ok(window)
}

/// Android NDK `NativeActivity` entry point invoked by `android-activity`.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    let config_path = app.internal_data_path().map(|dir| dir.join("config.toml"));
    slint::android::init(app).expect("failed to initialize Slint Android backend");
    let controller = AndroidController::new_with_config(config_path, true);
    let window = build_mobile_window(controller).expect("failed to initialize mobile UI");
    window.run().expect("Android Slint event loop failed");
}
