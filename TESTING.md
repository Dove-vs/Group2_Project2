# Local software acceptance on Windows 11

Run date: December 5, 2026. Tested application source: `d1c6876`. Earlier submission recovery point: `9e26e56`. Testing used a separate normal-mode SQLite file so that existing personal transactions stayed outside the fixture.

## Native GUI walkthrough

The Windows desktop ran through the project launcher. Input was entered with native mouse and keyboard events. HTTP reads independently checked transaction identities, kinds, integer-cent amounts and deletion responses. Both CMD entry points were also launched directly and verified to open a native window and stop their own API after normal window exit.

| Check | Observed result |
| --- | --- |
| Create and query | In Checking for December 2026, entered income of $1,000.00 (Salary, December 2) and expense of $125.50 (Groceries, December 8). The ledger and API returned both rows. The overview showed $874.50 net, a 100% Groceries slice and daily movements on the two transaction dates. |
| Edit | Changed the expense to $150.00 in the GUI. The table showed the edited value, the category total became $150.00 and monthly net became $850.00. Editing the income category and description was also exercised. |
| Restart and delete | Reopened the same normal-mode file. Verified 100000 and 15000 cents by HTTP, and confirmed the rows in the GUI. Canceling a delete retained both records. Confirmed deletion removed the expense and then the income. Individual GETs returned 404 and the overview returned to zero. |
| Invalid amount and empty states | Saving zero produced an inline validation message and retained the saved amount. A new empty ledger and the emptied ledger showed zero totals and explicit empty chart states. Cash plus Income in the demo returned zero matching ledger rows. |
| Demo arithmetic | November had $3,650.00 income and $1,411.65 expenses, for $2,238.35 net. October had $3,200.00 income and $1,114.75 expenses. November Cash expenses were $98.00. Restricting Cash to Groceries yielded one $42.50 expense, a $42.50 category total and net of -$42.50. |
| Demo isolation | Created and removed a disposable row through the running demo API. The normal-mode test database had the same SHA-256 before and after. Reopening the demo returned the 12 original fixture rows. |
| Resize and outage | Resized the native window from 1790 × 1220 to 1130 × 1190 physical pixels. Charts switched to a vertical layout in the narrower viewport. Stopped only the isolated test API and selected Refresh: the GUI displayed Ledger unavailable and disabled new entries. |
| Launcher lifecycle | Start.cmd restored the two-row normal fixture before deletion; Demo.cmd reopened the twelve-row fictional fixture. Each started its own loopback listener on a different automatically assigned port and shut it down after closing its window. |

## Automated checks

All six Cargo commands passed, including Clippy with warnings denied and Rustdoc generation. Four regression tests cover exact decimal parsing, leap-month and cross-month arithmetic, REST CRUD and validation with persistence, and repeatable demo seeding with isolation and retained edits. The full command output is in [cargo-checks.txt](evidence/software/cargo-checks.txt).

## Review evidence

[Demo overview](evidence/software/demo-overview.png) · [Editor](evidence/software/transaction-entry.png) · [Ledger](evidence/software/transactions.png) · [Before edit](evidence/software/before-edit.png) · [After edit](evidence/software/after-edit.png) · [Delete confirmation](evidence/software/delete-confirmation.png) · [Empty ledger](evidence/software/empty-ledger.png) · [Filtered ledger](evidence/software/filtered-ledger.png) · [No matches](evidence/software/no-matches.png) · [Invalid input](evidence/software/invalid-amount.png) · [Narrow window](evidence/software/narrow-window.png) · [Disconnected API](evidence/software/api-offline.png).

Captures show the running application with fictional data or the acceptance fixture. The edges were cropped to exclude the surrounding Windows desktop. Tests cover the available Windows display and the recorded window sizes. Moving the app between monitors with different scaling factors was not tested.
