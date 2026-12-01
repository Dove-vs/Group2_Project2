# Personal Finance Tracker with Analytics

Programming Language Principles (35-380) · Group 2 · Project 2

A Windows desktop ledger with a loopback Actix-web JSON API and a persistent SQLite database. The desktop reads and changes data through HTTP. Plotters draws the charts from the transactions returned by the API.

## Repository and instructor access

[GitHub repository](https://github.com/Dove-vs/Group2_Project2) (private). Confirm the instructor's GitHub account has repository access before submission. If access is missing, invite the account and have the instructor accept the invitation.

## Start on Windows 11

Install stable Rust with the MSVC toolchain and Visual Studio Build Tools with **Desktop development with C++**. From PowerShell in the project directory, run:

```powershell
powershell -ExecutionPolicy Bypass -File .\Start.ps1
```

The script builds both executables, starts the API, waits for it to respond, and stops it when the desktop exits. Cargo downloads dependencies on the first build. The database is stored in `data/finance.sqlite`. Copy it while the app is closed to back up your ledger. Set `FINANCE_DB` to use another file and `FINANCE_ADDRESS` to use a different loopback address and port.

## Use the ledger

Choose Checking or Cash, select Expense or Income, then enter an amount in dollars, a date in YYYY-MM-DD, a category, and an optional description. Use the row actions to edit or delete. Select a YYYY-MM month and optionally an account to view spending by category and net cash flow for every day of that month. The account filter also filters the transaction table. The month applies to analytics.

## Verify and inspect

```powershell
cargo test --locked --all-targets
cargo fmt --all -- --check
cargo doc --locked --no-deps --open
```

See [the project report](Group2_Project2_Report.pdf) for the schema, API contract and verification record.
