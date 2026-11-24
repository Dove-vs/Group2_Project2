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
    month: String,
    account_filter: Option<i64>,
    charts: Option<charts::Charts>,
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

impl Ledger {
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
            self.reset();
        }
        match outcome.result {
            Ok(snapshot) => {
                self.accounts = snapshot.accounts;
                self.rows = snapshot.rows;
                if !self.accounts.iter().any(|a| a.id == self.form.account_id) {
                    self.form.account_id = self.accounts.first().map_or(0, |a| a.id);
                }
                self.charts = None;
                self.status = if outcome.committed {
                    "Ledger updated."
                } else {
                    "Ledger loaded."
                }
                .into();
            }
            Err(message) => {
                self.error = true;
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
                    .width(150.0)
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
                            .desired_width(150.0)
                            .hint_text(hint),
                    );
                    ui.end_row();
                }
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
                    egui::Button::new(label).fill(Color32::from_rgb(37, 99, 100)),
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
            if ui.button("Clear").clicked() {
                self.reset();
            }
        });
    }

    fn ledger(&mut self, ui: &mut egui::Ui) {
        ui.heading("Transactions");
        if self.rows.is_empty() {
            ui.label("Add a transaction to start your ledger.");
        }
        let mut selected = None;
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .id_salt("ledger")
            .show(ui, |ui| {
                egui::Grid::new("transactions")
                    .striped(true)
                    .spacing([13.0, 8.0])
                    .show(ui, |ui| {
                        for title in [
                            "Date",
                            "Account",
                            "Type",
                            "Category",
                            "Amount",
                            "Description",
                            "Actions",
                        ] {
                            ui.strong(title);
                        }
                        ui.end_row();
                        for row in self.rows.iter().filter(|r| {
                            self.account_filter
                                .is_none_or(|id| id == r.entry.account_id)
                        }) {
                            let e = &row.entry;
                            ui.label(&e.date);
                            ui.label(
                                self.accounts
                                    .iter()
                                    .find(|a| a.id == e.account_id)
                                    .map_or("Unknown", |a| &a.name),
                            );
                            ui.label(if e.kind == Kind::Income {
                                "Income"
                            } else {
                                "Expense"
                            });
                            ui.add(egui::Label::new(&e.category).truncate())
                                .on_hover_text(&e.category);
                            ui.label(money(i128::from(e.amount_cents)));
                            ui.add(egui::Label::new(&e.description).truncate())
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
            self.editing = Some(row.id);
            self.form = row.entry;
            self.amount = money(i128::from(self.form.amount_cents))
                .trim_start_matches('$')
                .into();
            self.status = format!("Editing transaction #{}.", row.id);
            self.error = false;
        }
    }
}

impl eframe::App for Ledger {
    fn update(&mut self, context: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        egui::TopBottomPanel::top("header").show(context, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.heading(RichText::new("Personal Finance Tracker").size(25.0));
                if ui
                    .add_enabled(self.pending.is_none(), egui::Button::new("Refresh"))
                    .clicked()
                {
                    self.start(context, Operation::Load);
                }
                let color = if self.error {
                    Color32::from_rgb(255, 150, 130)
                } else {
                    ui.visuals().text_color()
                };
                ui.colored_label(color, &self.status);
            });
            ui.add_space(8.0);
        });
        egui::SidePanel::left("editor_panel")
            .exact_width(290.0)
            .show(context, |ui| {
                ui.add_space(12.0);
                ui.add_enabled_ui(self.pending.is_none(), |ui| self.editor(ui, context));
            });
        egui::CentralPanel::default().show(context, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                ui.set_min_width(675.0);
                ui.heading("Monthly analytics");
                ui.horizontal(|ui| {
                    ui.label("Month");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.month)
                                .desired_width(75.0)
                                .hint_text("YYYY-MM"),
                        )
                        .changed()
                    {
                        self.charts = None;
                    }
                    let old = self.account_filter;
                    let account_name = self
                        .accounts
                        .iter()
                        .find(|a| Some(a.id) == old)
                        .map_or("All accounts", |a| &a.name);
                    egui::ComboBox::from_id_salt("filter")
                        .selected_text(account_name)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.account_filter, None, "All accounts");
                            for a in &self.accounts {
                                ui.selectable_value(&mut self.account_filter, Some(a.id), &a.name);
                            }
                        });
                    if old != self.account_filter {
                        self.charts = None;
                    }
                });
                let date = NaiveDate::parse_from_str(&format!("{}-01", self.month), "%Y-%m-%d")
                    .ok()
                    .filter(|date| {
                        self.month.len() == 7
                            && date.format("%Y-%m").to_string() == self.month
                            && !self.month.starts_with("0000")
                    });
                if let Some(date) = date {
                    let charts = self.charts.get_or_insert_with(|| {
                        let rows: Vec<_> = self
                            .rows
                            .iter()
                            .filter(|r| {
                                self.account_filter
                                    .is_none_or(|id| id == r.entry.account_id)
                            })
                            .cloned()
                            .collect();
                        charts::Charts::new(context, summarize(&rows, date))
                    });
                    charts.show(ui);
                } else {
                    ui.label("Enter a valid month in YYYY-MM format.");
                }
                ui.separator();
                ui.add_enabled_ui(self.pending.is_none(), |ui| self.ledger(ui));
            });
        });
        if let Some(id) = self.confirm {
            egui::Window::new("Delete transaction?")
                .collapsible(false)
                .resizable(false)
                .show(context, |ui| {
                    ui.label(format!("Transaction #{id} will be permanently removed."));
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
                .with_inner_size([1120.0, 760.0])
                .with_min_inner_size([990.0, 600.0]),
            ..Default::default()
        },
        Box::new(move |creation| {
            creation.egui_ctx.set_theme(egui::ThemePreference::Dark);
            let mut ledger = Ledger {
                client,
                api: format!("http://{address}/api"),
                pending: None,
                accounts: Vec::new(),
                rows: Vec::new(),
                form: blank(0),
                amount: String::new(),
                editing: None,
                confirm: None,
                month: Local::now().format("%Y-%m").to_string(),
                account_filter: None,
                charts: None,
                status: String::new(),
                error: false,
            };
            ledger.start(&creation.egui_ctx, Operation::Load);
            Ok(Box::new(ledger))
        }),
    )
}
