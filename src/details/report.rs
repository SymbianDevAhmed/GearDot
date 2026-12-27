//! The window that shows a device report before a page opens with it.
use super::*;
use wireless_battery_monitor::diagnostics::{ReportDraft, PROBLEMS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReportAction {
    Form,
    GitHub,
    Copy,
    Cancel,
}

/// Draws the report and returns the chosen button. Without a report form, GitHub leads.
fn report_editor(
    ui: &mut egui::Ui,
    draft: &mut ReportDraft,
    has_form: bool,
) -> Option<ReportAction> {
    ui.set_width(340.0);
    ui.heading("Report a device");
    ui.add_space(4.0);
    let label = ui.label("Device brand and model");
    ui.add(
        egui::TextEdit::singleline(&mut draft.device)
            .char_limit(80)
            .hint_text("For example: RIG WX1")
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id);
    ui.add_space(4.0);
    let label = ui.label("What is wrong?");
    egui::ComboBox::from_id_salt("report-problem")
        .width(ui.available_width())
        .selected_text(draft.problem.unwrap_or("Choose one"))
        .show_ui(ui, |ui| {
            for problem in PROBLEMS {
                ui.selectable_value(&mut draft.problem, Some(problem), problem);
            }
        })
        .response
        .labelled_by(label.id);
    ui.add_space(4.0);
    let label = ui.label("Report data");
    egui::ScrollArea::vertical()
        .id_salt("report-data")
        .max_height(140.0)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut draft.data)
                    .font(egui::TextStyle::Small)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
        });
    ui.label(
        egui::RichText::new(
            "Delete anything you do not want to share. The page opens in your browser with this \
             report filled in, and you submit it there.",
        )
        .size(CAPTION_SIZE)
        .weak(),
    );
    ui.add_space(4.0);
    let form = ("Open form", "Send it without a GitHub account.", true);
    let github = ("GitHub", "Open a GitHub issue. Needs an account.", true);
    let copy = ("Copy", "Copy the report to paste it in a message.", true);
    let cancel = ("Cancel", "Close without reporting.", true);
    if has_form {
        button_row(ui, [form, github, copy, cancel]).map(|index| {
            [
                ReportAction::Form,
                ReportAction::GitHub,
                ReportAction::Copy,
                ReportAction::Cancel,
            ][index]
        })
    } else {
        button_row(ui, [github, copy, cancel]).map(|index| {
            [
                ReportAction::GitHub,
                ReportAction::Copy,
                ReportAction::Cancel,
            ][index]
        })
    }
}

impl DetailsCard {
    pub(super) fn show_report_dialog(&mut self, ctx: &egui::Context) {
        let Some(draft) = self.report_dialog.as_mut() else {
            return;
        };
        let form = draft.form_url();
        let modal = egui::Modal::new(egui::Id::new("report-device"))
            .show(ctx, |ui| report_editor(ui, draft, form.is_some()));
        let page = match modal.inner {
            Some(ReportAction::Form) => form,
            Some(ReportAction::GitHub) => Some(draft.github_url()),
            Some(ReportAction::Copy) => {
                ctx.copy_text(draft.text());
                None
            }
            Some(ReportAction::Cancel) => None,
            None if modal.should_close() => None,
            None => return,
        };
        let message = if page.is_some() {
            Some((true, "Submit the report in your browser.".into()))
        } else if modal.inner == Some(ReportAction::Copy) {
            Some((true, "Report copied.".into()))
        } else {
            None
        };
        if let Some(page) = page {
            ctx.open_url(egui::OpenUrl::new_tab(page));
        }
        self.messages[self.page as usize] = message;
        self.report_dialog = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use std::{cell::RefCell, rc::Rc};

    type Seen = Rc<RefCell<(ReportDraft, Option<ReportAction>)>>;

    fn editor(has_form: bool) -> (Harness<'static>, Seen) {
        let draft = ReportDraft::unlisted("- 047F:C05F RIG WX1\n".into());
        let seen: Seen = Rc::new(RefCell::new((draft, None)));
        let state = seen.clone();
        let mut fonts_ready = false;
        let mut harness = Harness::new_ui(move |ui| {
            if !fonts_ready {
                install_typography(ui.ctx());
                fonts_ready = true;
                return;
            }
            let (draft, chosen) = &mut *state.borrow_mut();
            if let Some(action) = report_editor(ui, draft, has_form) {
                *chosen = Some(action);
            }
        });
        harness.run();
        (harness, seen)
    }

    #[test]
    fn every_way_to_send_a_report_can_be_chosen() {
        for (label, action) in [
            ("Open form", ReportAction::Form),
            ("GitHub", ReportAction::GitHub),
            ("Copy", ReportAction::Copy),
            ("Cancel", ReportAction::Cancel),
        ] {
            let (mut harness, seen) = editor(true);
            harness.get_by_label(label).click();
            harness.run();
            assert_eq!(seen.borrow().1, Some(action));
        }
    }

    #[test]
    fn without_a_form_the_report_goes_to_github() {
        let (mut harness, seen) = editor(false);
        assert!(harness.query_by_label("Open form").is_none());
        harness.get_by_label("GitHub").click();
        harness.run();
        assert_eq!(seen.borrow().1, Some(ReportAction::GitHub));
        assert_eq!(seen.borrow().0.problem, Some("Device not shown"));
    }
}
