//! Shared ledger types and exact monthly analytics.
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod api;
/// Default loopback endpoint for standalone processes. The launcher supplies its selected port.
pub const ADDRESS: &str = "127.0.0.1:3802";

/// Local ledger owner.
#[derive(Debug, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub name: String,
}

/// Account belonging to a local owner.
#[derive(Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
}

/// Transaction direction, independent of the positive amount.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Income,
    #[default]
    Expense,
}

impl Kind {
    /// Return the lowercase direction stored in SQLite and represented in JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
        }
    }
}

/// JSON fields used for creation and replacement.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub account_id: i64,
    pub kind: Kind,
    pub amount_cents: i64,
    pub date: String,
    pub category: String,
    pub description: String,
}

/// Persisted ledger entry with immutable identifier.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transaction {
    pub id: i64,
    #[serde(flatten)]
    pub entry: Entry,
}

impl Entry {
    /// Trim text and validate all fields before a write.
    pub fn validated(mut self) -> Result<Self, &'static str> {
        self.category = self.category.trim().into();
        self.description = self.description.trim().into();
        if self.account_id <= 0 {
            return Err("Select an account.");
        }
        if !(1..=99_999_999_999).contains(&self.amount_cents) {
            return Err("Amount must be between 0.01 and 999,999,999.99.");
        }
        if self.date.len() != 10
            || !NaiveDate::parse_from_str(&self.date, "%Y-%m-%d")
                .is_ok_and(|date| date.year() >= 1 && date.to_string() == self.date)
        {
            return Err("Enter a valid date in YYYY-MM-DD format.");
        }
        if self.category.is_empty()
            || self.category.chars().count() > 40
            || self.category.chars().any(char::is_control)
        {
            return Err("Category must contain 1 to 40 printable characters.");
        }
        if self.description.chars().count() > 200 || self.description.chars().any(char::is_control)
        {
            return Err("Description may contain up to 200 printable characters.");
        }
        Ok(self)
    }
}

/// Parse a decimal amount using integer arithmetic.
pub fn parse_amount(input: &str) -> Option<i64> {
    let input = input.trim();
    let (whole, fraction) = input.split_once('.').unwrap_or((input, "00"));
    if whole.is_empty()
        || !(1..=2).contains(&fraction.len())
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let fraction_value = fraction.parse::<i64>().ok()? * if fraction.len() == 1 { 10 } else { 1 };
    let cents = whole
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(fraction_value)?;
    (1..=99_999_999_999).contains(&cents).then_some(cents)
}

/// Format exact cents as dollars.
pub fn money(cents: i128) -> String {
    let n = cents.unsigned_abs();
    let whole = (n / 100).to_string();
    let mut dollars = String::with_capacity(whole.len() + whole.len() / 3);
    for (index, digit) in whole.bytes().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            dollars.push(',');
        }
        dollars.push(char::from(digit));
    }
    format!(
        "{}${dollars}.{:02}",
        if cents < 0 { "-" } else { "" },
        n % 100
    )
}

/// Monthly totals and daily net flows in cents.
#[derive(Debug)]
pub struct Summary {
    pub spending: BTreeMap<String, i128>,
    pub daily_net: Vec<i128>,
    pub income: i128,
    pub expenses: i128,
}

/// Group spending by category and net cash flows by calendar day.
pub fn summarize(rows: &[Transaction], month: NaiveDate) -> Summary {
    let days = (28..=31)
        .rev()
        .find(|day| month.with_day(*day).is_some())
        .unwrap_or(28);
    let mut summary = Summary {
        spending: BTreeMap::new(),
        daily_net: vec![0; days as usize],
        income: 0,
        expenses: 0,
    };
    for row in rows {
        let entry = &row.entry;
        let Ok(date) = NaiveDate::parse_from_str(&entry.date, "%Y-%m-%d") else {
            continue;
        };
        if date.year() != month.year() || date.month() != month.month() {
            continue;
        }
        let cents = i128::from(entry.amount_cents);
        let day = &mut summary.daily_net[date.day0() as usize];
        match entry.kind {
            Kind::Income => {
                summary.income += cents;
                *day += cents;
            }
            Kind::Expense => {
                summary.expenses += cents;
                *day -= cents;
                *summary.spending.entry(entry.category.clone()).or_default() += cents;
            }
        }
    }
    summary
}
