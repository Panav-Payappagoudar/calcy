#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use calcy_common::default_config_path;
use calcy_core::NumericMode;
use calcy_desktop::DesktopController;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

slint::include_modules!();

fn sync_window(window: &MainWindow, ctrl: &DesktopController) {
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
    window.set_type_badge(snap.type_badge.into());
    window.set_is_error(snap.is_error);
    window.set_status_message(snap.status_message.into());

    let hist_items: Vec<SlintHistoryEntry> = ctrl
        .history_items()
        .into_iter()
        .map(|h| SlintHistoryEntry {
            expression: h.expression.into(),
            output: h.output.into(),
            is_error: h.is_error,
        })
        .collect();
    window.set_history_model(ModelRc::new(VecModel::from(hist_items)));

    let var_items: Vec<SlintVarEntry> = ctrl
        .variable_items()
        .into_iter()
        .map(|v| SlintVarEntry {
            name: v.name.into(),
            value: v.value.into(),
        })
        .collect();
    window.set_variables_model(ModelRc::new(VecModel::from(var_items)));
}

fn update_converter_units(window: &MainWindow, cat_idx: usize) {
    let units: Vec<SharedString> = DesktopController::unit_symbols_for_category(cat_idx)
        .into_iter()
        .map(SharedString::from)
        .collect();
    let max_idx = units.len().saturating_sub(1) as i32;
    window.set_category_units(ModelRc::new(VecModel::from(units)));
    window.set_from_unit_idx(0);
    window.set_to_unit_idx(if max_idx >= 1 { 1 } else { 0 });
}

fn perform_conversion(
    window: &MainWindow,
    ctrl: &DesktopController,
    val_str: &str,
    from_idx: i32,
    to_idx: i32,
) {
    let cat_idx = window.get_selected_category_idx().max(0) as usize;
    let units = DesktopController::unit_symbols_for_category(cat_idx);
    let Some(from) = units.get(from_idx.max(0) as usize) else {
        return;
    };
    let Some(to) = units.get(to_idx.max(0) as usize) else {
        return;
    };
    let (out, detail, is_err) = ctrl.convert_panel(val_str, from, to);
    window.set_conv_output(out.into());
    window.set_conv_detail(detail.into());
    window.set_conv_error(is_err);
}

fn update_functions_model(window: &MainWindow, query: &str) {
    let items: Vec<SlintFuncEntry> = DesktopController::search_functions(query)
        .into_iter()
        .map(|(name, signature, summary)| SlintFuncEntry {
            name: name.into(),
            signature: signature.into(),
            summary: summary.into(),
        })
        .collect();
    window.set_functions_model(ModelRc::new(VecModel::from(items)));
}

fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let controller = Rc::new(RefCell::new(DesktopController::new(
        default_config_path(),
        true,
    )));

    // Populate initial state, unit categories, and function catalog.
    sync_window(&window, &controller.borrow());
    let cats: Vec<SharedString> = DesktopController::unit_category_labels()
        .into_iter()
        .map(SharedString::from)
        .collect();
    window.set_unit_categories(ModelRc::new(VecModel::from(cats)));
    window.set_selected_category_idx(2); // Temperature preview (100 C -> 212 F)
    update_converter_units(&window, 2);
    perform_conversion(&window, &controller.borrow(), "100", 0, 1);
    update_functions_model(&window, "");

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_evaluate_clicked(move |raw| {
            let mut ctrl = c.borrow_mut();
            let _ = ctrl.evaluate_expression(&raw);
            if let Some(win) = w.upgrade() {
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_clear_entry_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.clear_entry();
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_select_numeric(move |name| {
            if let Ok(mode) = name.parse::<NumericMode>()
                && let Some(win) = w.upgrade()
            {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.set_numeric_mode(mode);
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_step_precision(move |delta| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.step_precision(delta as isize);
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_set_precision_preset(move |prec| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.set_precision(prec.max(1) as usize);
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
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
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_insert_variable(move |name| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.set_expression(win.get_expression().to_string());
                ctrl.insert_variable(&name);
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_clear_history_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.clear_history();
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_clear_vars_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.clear_variables();
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_save_settings_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                if let Err(msg) = ctrl.save_settings() {
                    win.set_status_message(msg.into());
                } else {
                    sync_window(&win, &ctrl);
                }
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_reset_settings_clicked(move || {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.reset_defaults();
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        window.on_filter_functions(move |q| {
            if let Some(win) = w.upgrade() {
                update_functions_model(&win, &q);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_select_unit_category(move |idx| {
            if let Some(win) = w.upgrade() {
                update_converter_units(&win, idx.max(0) as usize);
                let val = win.get_conv_input().to_string();
                let from_idx = win.get_from_unit_idx();
                let to_idx = win.get_to_unit_idx();
                perform_conversion(&win, &c.borrow(), &val, from_idx, to_idx);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_convert_units(move |val, from_idx, to_idx| {
            if let Some(win) = w.upgrade() {
                perform_conversion(&win, &c.borrow(), &val, from_idx, to_idx);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_swap_units(move || {
            if let Some(win) = w.upgrade() {
                let f = win.get_from_unit_idx();
                let t = win.get_to_unit_idx();
                win.set_from_unit_idx(t);
                win.set_to_unit_idx(f);
                let val = win.get_conv_input().to_string();
                perform_conversion(&win, &c.borrow(), &val, t, f);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_run_matrix(move |a, b, op| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                let (out, err) = ctrl.run_matrix_op(&a, &b, &op);
                win.set_matrix_output(out.into());
                win.set_matrix_error(err);
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_run_stats(move |series| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                let (report, err) = ctrl.run_stats_panel(&series);
                win.set_stats_output(report.into());
                win.set_stats_error(err);
                sync_window(&win, &ctrl);
            }
        });
    }

    {
        let w = window.as_weak();
        let c = Rc::clone(&controller);
        window.on_run_dist(move |expr| {
            if let Some(win) = w.upgrade() {
                let mut ctrl = c.borrow_mut();
                let (out, _) = ctrl.run_distribution_op(&expr);
                win.set_dist_output(out.into());
                sync_window(&win, &ctrl);
            }
        });
    }

    window.run()
}
