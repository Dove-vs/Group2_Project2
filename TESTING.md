# Windows verification record

Run date: 2026-11-24. Toolchain: stable x86_64-pc-windows-msvc, Cargo 1.99.1.

- `cargo test --locked --all-targets` compiled the library, server and desktop and passed all 3 integration tests. Coverage includes exact decimal parsing, leap-month and cross-month aggregation, CRUD, invalid date and account, malformed JSON, missing transaction and SQLite reopen.
- Native desktop with a live loopback API and temporary SQLite file displayed $100.00 income, $25.00 expenses and $75.00 net. The pie showed Food at 100.0% and the line showed the $100.00 and −$25.00 movements on days 2 and 5.
- Desktop form created a $12.34 Transit expense and edited it to $19.87. HTTP reads verified the exact amounts in cents under the same ID. The displayed monthly net after editing was $55.13.
- A separate native GUI run confirmed deletion of a seeded expense. GET on its ID returned 404. After stopping and restarting the server on the same SQLite file, the income remained and the expense was still absent.
- `cargo doc --locked --no-deps` generated Rustdoc and `cargo fmt --all -- --check` passed. The test machine used a Cargo registry mirror because its default registry connection stalled.

- The PowerShell launcher built both executables, opened the desktop with the API available and stopped the API after a normal window exit.
