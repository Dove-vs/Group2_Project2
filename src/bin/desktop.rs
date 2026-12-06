#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native ledger editor. HTTP work runs off the GUI thread.
#[path = "desktop/charts.rs"]
mod charts;

use chrono::{Local, NaiveDate};
use eframe::egui::{self, Color32, RichText};
use finance_tracker::{ADDRESS, Account, Entry, Kind, Transaction, money, parse_amount, summarize};
use reqwest::blocking::{Client, RequestBuilder, Response};
use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

struct Snapshot {
    accounts: Vec<Account>,
    rows: Vec<Transaction>,
}

enum Operation {
    Load,
    Save(Option<i64>, Entry),
    Delete(i64),
}

struct Outcome {
    committed: bool,
    result: Result<Snapshot, String>,
}

/// A single filtered API snapshot backs both the transaction list and the charts.
struct LedgerView {
    rows: std::sync::Arc<[Transaction]>,
    charts: charts::Charts,
}

struct Ledger {
    client: Client,
    api: String,
    pending: Option<Receiver<Outcome>>,
    accounts: Vec<Account>,
    rows: Vec<Transaction>,
    form: Entry,
    amount: String,
    editing: Option<i64>,
    confirm: Option<i64>,
    demo: bool,
    transactions_tab: bool,
    editor_open: bool,
    kind_filter: Option<Kind>,
    category_filter: Option<String>,
    month: String,
    account_filter: Option<i64>,
    view: Option<LedgerView>,
    loaded: bool,
    status: String,
    error: bool,
}

fn blank(account_id: i64) -> Entry {
    Entry {
        account_id,
        kind: Kind::Expense,
        amount_cents: 0,
        date: Local::now().date_naive().to_string(),
        category: String::new(),
        description: String::new(),
    }
}

fn response(request: RequestBuilder) -> Result<Response, String> {
    let response = request
        .send()
        .map_err(|e| format!("API request failed: {e}"))?;
    if response.status().is_success() {
        return Ok(response);
    }
    let status = response.status();
    Err(response
        .json::<serde_json::Value>()
        .ok()
        .and_then(|body| body["error"].as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("API returned {status}.")))
}

fn load(client: &Client, api: &str) -> Result<Snapshot, String> {
    let accounts = response(client.get(format!("{api}/accounts")))?
        .json()
        .map_err(|e| format!("Account data: {e}"))?;
    let rows = response(client.get(format!("{api}/transactions")))?
        .json()
        .map_err(|e| format!("Transaction data: {e}"))?;
    Ok(Snapshot { accounts, rows })
}

const BLUE: Color32 = Color32::from_rgb(34, 91, 166);
impl Ledger {
    fn selected_month(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(&format!("{}-01", self.month), "%Y-%m-%d")
            .ok()
            .filter(|d| {
                self.month.len() == 7
                    && d.format("%Y-%m").to_string() == self.month
                    && !self.month.starts_with("0000")
            })
    }
    fn shift_month(&mut self, forward: bool) {
        if let Some(d) = self.selected_month() {
            let step = chrono::Months::new(1);
            if let Some(next) = if forward {
                d.checked_add_months(step)
            } else {
                d.checked_sub_months(step)
            } {
                self.month = next.format("%Y-%m").to_string();
            }
        }
    }

    fn start(&mut self, context: &egui::Context, operation: Operation) {
        let (sender, receiver) = mpsc::channel();
        let (client, api, context) = (self.client.clone(), self.api.clone(), context.clone());
        self.pending = Some(receiver);
        self.status = "Working…".into();
        self.error = false;
        std::thread::spawn(move || {
            let transactions = format!("{api}/transactions");
            let request = match operation {
                Operation::Load => None,
                Operation::Save(Some(id), entry) => {
                    Some(client.put(format!("{transactions}/{id}")).json(&entry))
                }
                Operation::Save(None, entry) => Some(client.post(transactions).json(&entry)),
                Operation::Delete(id) => Some(client.delete(format!("{transactions}/{id}"))),
            };
            let outcome = match request.map(response).transpose() {
                Ok(write) => Outcome {
                    committed: write.is_some(),
                    result: load(&client, &api),
                },
                Err(message) => Outcome {
                    committed: false,
                    result: Err(format!(
                        "{message} Refresh before retrying if the connection was interrupted."
                    )),
                },
            };
            let _ = sender.send(outcome);
            context.request_repaint();
        });
    }

    fn reset(&mut self) {
        self.form = blank(self.form.account_id);
        self.amount.clear();
        self.editing = None;
    }

    fn receive(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        let outcome = match receiver.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Outcome {
                committed: false,
                result: Err("Request worker stopped.".into()),
            },
        };
        self.pending = None;
        if outcome.committed {
            self.editor_open = false;
            self.reset();
        }
        match outcome.result {
            Ok(snapshot) => {
                self.loaded = true;
                self.accounts = snapshot.accounts;
                self.rows = snapshot.rows;
                if !self.accounts.iter().any(|a| a.id == self.form.account_id) {
                    self.form.account_id = self.accounts.first().map_or(0, |a| a.id);
                }
                self.view = None;
                self.status = if outcome.committed {
                    "Ledger updated."
                } else {
                    "Ledger loaded."
                }
                .into();
            }
            Err(message) => {
                self.error = true;
                self.loaded = false;
                self.status = if outcome.committed {
                    format!("Change saved. Refresh to reload. {message}")
                } else {
                    message
                };
            }
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, context: &egui::Context) {
        ui.heading(if self.editing.is_some() {
            "Edit transaction"
        } else {
            "New transaction"
        });
        ui.add_space(8.0);
        egui::Grid::new("editor")
            .spacing([14.0, 10.0])
            .show(ui, |ui| {
                ui.label("Account");
                let name = self
                    .accounts
                    .iter()
                    .find(|a| a.id == self.form.account_id)
                    .map_or("Select account", |a| &a.name);
                egui::ComboBox::from_id_salt("account")
                    .width(202.0)
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        for a in &self.accounts {
                            ui.selectable_value(&mut self.form.account_id, a.id, &a.name);
                        }
                    });
                ui.end_row();
                ui.label("Type");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.form.kind, Kind::Expense, "Expense");
                    ui.selectable_value(&mut self.form.kind, Kind::Income, "Income");
                });
                ui.end_row();
                for (label, value, hint) in [
                    ("Amount ($)", &mut self.amount, "0.00"),
                    ("Date", &mut self.form.date, "YYYY-MM-DD"),
                    ("Category", &mut self.form.category, "e.g. Groceries"),
                    ("Description", &mut self.form.description, "Optional"),
                ] {
                    ui.label(label);
                    ui.add(
                        egui::TextEdit::singleline(value)
                            .desired_width(196.0)
                            .hint_text(hint),
                    );
                    ui.end_row();
                }
            });
        ui.horizontal(|ui| {
            if ui.small_button("Today").clicked() {
                self.form.date = Local::now().date_naive().to_string();
            }
            egui::ComboBox::from_id_salt("shortcuts")
                .selected_text("Common categories")
                .show_ui(ui, |ui| {
                    let choices: &[&str] = if self.form.kind == Kind::Expense {
                        &[
                            "Groceries",
                            "Housing",
                            "Dining",
                            "Transport",
                            "Utilities",
                            "Leisure",
                        ]
                    } else {
                        &["Salary", "Freelance", "Gift"]
                    };
                    for choice in choices {
                        if ui.selectable_label(false, *choice).clicked() {
                            self.form.category = choice.to_string();
                        }
                    }
                });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let label = if self.editing.is_some() {
                "Save changes"
            } else {
                "Add transaction"
            };
            if ui
                .add_enabled(
                    !self.accounts.is_empty(),
                    egui::Button::new(RichText::new(label).color(Color32::WHITE)).fill(BLUE),
                )
                .clicked()
            {
                let result = parse_amount(&self.amount)
                    .ok_or("Enter a positive amount with up to two decimal places.")
                    .and_then(|cents| {
                        let mut entry = self.form.clone();
                        entry.amount_cents = cents;
                        entry.validated()
                    });
                match result {
                    Ok(entry) => self.start(context, Operation::Save(self.editing, entry)),
                    Err(message) => {
                        self.status = message.into();
                        self.error = true;
                    }
                }
            }
            if ui.button("Cancel").clicked() {
                self.editor_open = false;
                self.reset();
            }
        });
    }

    fn ledger(&mut self, ui: &mut egui::Ui, rows: &[Transaction]) {
        ui.strong(format!(
            "{} matching transaction{}",
            rows.len(),
            if rows.len() == 1 { "" } else { "s" }
        ));
        if rows.is_empty() {
            ui.label("No matching transactions. Adjust filters or add a transaction.");
            return;
        }
        let mut selected = None;
        egui::ScrollArea::horizontal()
            .id_salt("ledger")
            .show(ui, |ui| {
                egui::Grid::new("transactions")
                    .striped(true)
                    .spacing([13.0, 8.0])
                    .show(ui, |ui| {
                        for (title, width) in [
                            ("Date", 82.0),
                            ("Account", 74.0),
                            ("Type", 62.0),
                            ("Category", 100.0),
                            ("Amount", 89.0),
                            ("Description", 135.0),
                            ("Actions", 88.0),
                        ] {
                            ui.vertical(|ui| {
                                ui.set_min_width(width);
                                if title == "Amount" {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.strong(title);
                                        },
                                    );
                                } else {
                                    ui.strong(title);
                                }
                            });
                        }
                        ui.end_row();
                        for row in rows {
                            let e = &row.entry;
                            ui.label(&e.date);
                            ui.label(
                                self.accounts
                                    .iter()
                                    .find(|a| a.id == e.account_id)
                                    .map_or("Unknown", |a| &a.name),
                            );
                            ui.colored_label(
                                if e.kind == Kind::Income {
                                    Color32::from_rgb(14, 111, 84)
                                } else {
                                    Color32::from_rgb(159, 65, 52)
                                },
                                if e.kind == Kind::Income {
                                    "Income"
                                } else {
                                    "Expense"
                                },
                            );
                            ui.add(egui::Label::new(&e.category).wrap())
                                .on_hover_text(&e.category);
                            ui.allocate_ui_with_layout(
                                egui::vec2(89.0, 18.0),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.monospace(money(i128::from(e.amount_cents)));
                                },
                            );
                            ui.add(egui::Label::new(&e.description).wrap())
                                .on_hover_text(&e.description);
                            ui.horizontal(|ui| {
                                if ui.small_button("Edit").clicked() {
                                    selected = Some(row.clone());
                                }
                                if ui.small_button("Delete").clicked() {
                                    self.confirm = Some(row.id);
                                }
                            });
                            ui.end_row();
                        }
                    });
            });
        if let Some(row) = selected {
            self.editor_open = true;
            self.editing = Some(row.id);
            self.form = row.entry;
            self.amount = format!(
                "{}.{:02}",
                self.form.amount_cents / 100,
                self.form.amount_cents % 100
            );
            self.status = format!("Editing transaction #{}.", row.id);
            self.error = false;
        }
    }
}

impl eframe::App for Ledger {
    fn update(&mut self, context: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(23, 56, 104))
                    .inner_margin(14),
            )
            .show(context, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Personal Finance")
                            .size(23.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(if self.demo {
                            "Demo ledger  /  Fictional data"
                        } else {
                            "Personal ledger"
                        })
                        .color(Color32::from_rgb(215, 232, 255)),
                    );
                });
            });
        egui::TopBottomPanel::top("navigation").show(context, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.transactions_tab, false, "Overview");
                ui.selectable_value(&mut self.transactions_tab, true, "Transactions");
                ui.separator();
                if ui
                    .add_enabled(self.pending.is_none(), egui::Button::new("Refresh"))
                    .clicked()
                {
                    self.start(context, Operation::Load);
                }
                if ui
                    .add_enabled(
                        self.pending.is_none() && self.loaded && !self.accounts.is_empty(),
                        egui::Button::new(RichText::new("+ New transaction").color(Color32::WHITE))
                            .fill(BLUE),
                    )
                    .clicked()
                {
                    self.reset();
                    self.error = false;
                    self.form.account_id = self.account_filter.unwrap_or(self.form.account_id);
                    if self.selected_month().is_some() && !self.form.date.starts_with(&self.month) {
                        self.form.date = format!("{}-01", self.month);
                    }
                    self.editor_open = true;
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(context, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.pending.is_some() {
                    ui.spinner();
                }
                ui.colored_label(
                    if self.error {
                        Color32::DARK_RED
                    } else {
                        Color32::from_rgb(52, 73, 98)
                    },
                    &self.status,
                );
            });
        });
        egui::CentralPanel::default().show(context, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(if self.transactions_tab {
                    "Transaction ledger"
                } else {
                    "Financial overview"
                });
                ui.label("Filters apply to the ledger, totals and charts.");
                ui.add_space(6.0);
                let before = (
                    self.month.clone(),
                    self.account_filter,
                    self.kind_filter,
                    self.category_filter.clone(),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("Month");
                    if ui
                        .small_button("<")
                        .on_hover_text("Previous month")
                        .clicked()
                    {
                        self.shift_month(false);
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.month)
                            .desired_width(67.0)
                            .hint_text("YYYY-MM"),
                    );
                    if ui.small_button(">").on_hover_text("Next month").clicked() {
                        self.shift_month(true);
                    }
                    let name = self
                        .accounts
                        .iter()
                        .find(|a| Some(a.id) == self.account_filter)
                        .map_or("All accounts", |a| a.name.as_str());
                    egui::ComboBox::from_id_salt("accounts")
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.account_filter, None, "All accounts");
                            for a in &self.accounts {
                                ui.selectable_value(&mut self.account_filter, Some(a.id), &a.name);
                            }
                        });
                    egui::ComboBox::from_id_salt("types")
                        .selected_text(match self.kind_filter {
                            Some(Kind::Income) => "Income",
                            Some(Kind::Expense) => "Expense",
                            None => "All types",
                        })
                        .show_ui(ui, |ui| {
                            for (value, name) in [
                                (None, "All types"),
                                (Some(Kind::Income), "Income"),
                                (Some(Kind::Expense), "Expense"),
                            ] {
                                ui.selectable_value(&mut self.kind_filter, value, name);
                            }
                        });
                    egui::ComboBox::from_id_salt("categories")
                        .selected_text(self.category_filter.as_deref().unwrap_or("All categories"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.category_filter, None, "All categories");
                            for name in self
                                .rows
                                .iter()
                                .map(|r| &r.entry.category)
                                .collect::<std::collections::BTreeSet<_>>()
                            {
                                ui.selectable_value(
                                    &mut self.category_filter,
                                    Some(name.clone()),
                                    name,
                                );
                            }
                        });
                });
                if before
                    != (
                        self.month.clone(),
                        self.account_filter,
                        self.kind_filter,
                        self.category_filter.clone(),
                    )
                {
                    self.view = None;
                }
                ui.separator();
                if !self.loaded {
                    ui.heading(if self.pending.is_some() {
                        "Loading ledger"
                    } else {
                        "Ledger unavailable"
                    });
                    ui.label(if self.pending.is_some() {
                        "Fetching accounts and transactions."
                    } else {
                        "Check that the local API is running, then select Refresh."
                    });
                    return;
                }
                let Some(date) = self.selected_month() else {
                    ui.label("Enter a valid month in YYYY-MM format.");
                    return;
                };
                let matches = |r: &&Transaction| {
                    r.entry.date.starts_with(&self.month)
                        && self
                            .account_filter
                            .is_none_or(|id| id == r.entry.account_id)
                        && self.kind_filter.is_none_or(|kind| kind == r.entry.kind)
                        && self
                            .category_filter
                            .as_ref()
                            .is_none_or(|name| name == &r.entry.category)
                };
                let view = self.view.get_or_insert_with(|| {
                    let rows: std::sync::Arc<[Transaction]> =
                        self.rows.iter().filter(matches).cloned().collect();
                    let charts = charts::Charts::new(context, summarize(&rows, date));
                    LedgerView { rows, charts }
                });
                if self.transactions_tab {
                    let rows = view.rows.clone();
                    ui.add_enabled_ui(self.pending.is_none(), |ui| self.ledger(ui, &rows));
                } else {
                    view.charts.show(ui);
                }
            });
        });
        if self.editor_open {
            egui::Modal::new("transaction_editor".into()).show(context, |ui| {
                ui.set_min_width(300.0);
                ui.add_enabled_ui(self.pending.is_none(), |ui| self.editor(ui, context));
                if self.error {
                    ui.colored_label(Color32::DARK_RED, &self.status);
                }
            });
        }
        if let Some(id) = self.confirm {
            egui::Modal::new("confirm_delete".into()).show(context, |ui| {
                ui.heading("Delete transaction?");
                if let Some(row) = self.rows.iter().find(|r| r.id == id) {
                    ui.label(format!(
                        "{}  /  {}  /  {}",
                        row.entry.date,
                        row.entry.category,
                        money(row.entry.amount_cents.into())
                    ));
                }
                ui.label("This transaction will be permanently removed.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm = None;
                    }
                    if ui
                        .add_enabled(
                            self.pending.is_none(),
                            egui::Button::new("Delete transaction"),
                        )
                        .clicked()
                    {
                        self.confirm = None;
                        self.start(context, Operation::Delete(id));
                    }
                });
            });
        }
    }
}

fn main() -> eframe::Result {
    let address = std::env::var("FINANCE_ADDRESS").unwrap_or_else(|_| ADDRESS.into());
    let client = Client::builder()
        .timeout(Duration::from_secs(6))
        .no_proxy()
        .build()
        .expect("create HTTP client");
    eframe::run_native(
        "Personal Finance Tracker",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1000.0, 670.0])
                .with_min_inner_size([470.0, 400.0]),
            ..Default::default()
        },
        Box::new(move |creation| {
            creation.egui_ctx.set_theme(egui::ThemePreference::Light);
            creation.egui_ctx.style_mut(|style| {
                style.visuals.selection.bg_fill = Color32::from_rgb(193, 220, 249);
                style.visuals.faint_bg_color = Color32::from_rgb(233, 240, 248);
                style.visuals.window_fill = Color32::WHITE;
                style.visuals.extreme_bg_color = Color32::from_rgb(235, 241, 248);
                style.spacing.window_margin = egui::Margin::same(12);
                style.spacing.item_spacing = egui::vec2(9.0, 7.0);
                style.spacing.button_padding = egui::vec2(9.0, 5.0);
                style.visuals.panel_fill = Color32::from_rgb(244, 247, 251);
                style.visuals.override_text_color = Some(Color32::from_rgb(30, 49, 74));
            });
            let demo = std::env::args().any(|a| a == "--demo");
            let mut ledger = Ledger {
                demo,
                transactions_tab: false,
                editor_open: false,
                kind_filter: None,
                category_filter: None,
                client,
                api: format!("http://{address}/api"),
                pending: None,
                accounts: Vec::new(),
                rows: Vec::new(),
                form: blank(0),
                amount: String::new(),
                editing: None,
                confirm: None,
                month: if demo {
                    "2026-11".into()
                } else {
                    Local::now().format("%Y-%m").to_string()
                },
                account_filter: None,
                view: None,
                loaded: false,
                status: String::new(),
                error: false,
            };
            ledger.start(&creation.egui_ctx, Operation::Load);
            Ok(Box::new(ledger))
        }),
    )
}
