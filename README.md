# Personal Finance Tracker with Analytics

Programming Language Principles (35-380) · Group 2 · Project 2

## Start on Windows 11

Double-click **Demo.cmd** to explore the fictional sample ledger, or **Start.cmd** to open your personal ledger. Each launcher opens a native window and its own local API. Close the window to stop that instance. A new personal ledger starts empty. Existing ledgers reopen with their saved transactions.

The launchers use the local executables under `target/desktop`. A fresh source checkout builds them on first use. Install stable Rust for Windows MSVC and the Visual Studio C++ build tools and Windows SDK for a source build. Cargo needs registry access for any dependencies missing from its cache. From PowerShell, the equivalent commands are:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\Start.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\Start.ps1 -Demo
```

Use `-Rebuild` to force a Cargo build. The launcher otherwise rebuilds if a binary is missing or the sources are newer. It uses a free loopback port by default. For a personal ledger in a different location, set `FINANCE_DB`; set `FINANCE_ADDRESS` to select a particular loopback endpoint.

## Try the ledger

1. Select **New transaction**, choose **Income** and enter an amount such as **1000**. Choose a category from **Common categories**, or enter your own. The date uses YYYY-MM-DD. Description is optional.
2. Add an **Expense** of **125.50** for the same account and calendar month. With the same two rows visible, the overview shows **$874.50** net. Open **Transactions**, select **Edit**, change the expense to **150**, and return to **Overview** to see **$850.00** net.
3. Change the month or select an account, type or category. Both tabs use the same filters. The pie ranks expenses by category and shows their share of filtered spending. The line plots income minus expenses for each calendar day. Green points indicate positive daily net and red points indicate negative daily net.
4. Close and reopen the app to check persistence. Use **Delete** in the ledger and confirm the transaction details to remove a row.

## Demo and storage

Personal data defaults to `data/finance.sqlite`. Demo mode always opens `data/demo.sqlite` and labels the window **Demo ledger / Fictional data**. Both modes use the same JSON endpoints and GUI. The demo opens on November 2026, with October available via the previous-month button. The initial November fixture has $3,650.00 income, $1,411.65 spending and $2,238.35 net. Housing accounts for $1,050.00 of spending (74.4%).

The seed and marker are committed together. Reopening the demo preserves your edits and deletions. A pre-existing, unmarked database at the demo location is rejected. For backups, copy the desired database after closing all windows using it.

## Implementation and verification

The desktop sends HTTP requests from a worker thread. Actix-web validates input and runs rusqlite operations off the request worker. SQLite stores positive integer cents, kind, date, category and description with an account foreign key. The GUI computes summaries from the returned transactions and renders Plotters bitmaps for the charts.

```powershell
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo build --locked --profile desktop --bins
cargo test --locked --profile desktop --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo doc --locked --no-deps --open
```

See the [final English report](submission/Group2_Project2_Report.pdf) for the API contract and the $874.50 to $850.00 Windows acceptance check. The root-level PDF is an earlier report. Historical [Windows verification](TESTING.md) provides additional operating scenarios. After running cargo doc, open target/doc/finance_tracker/index.html. The [hosted repository](https://github.com/Dove-vs/Group2_Project2) is private and requires reviewer access.
