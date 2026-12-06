# Windows visual acceptance

Baseline: 3332b30. The before/after overview, list, new and edit PNGs show the same fictional November 2026 data, all accounts, types and categories, at the top of each view. Native outer window: 1920 × 1080 pixels on the same Windows desktop at unchanged scaling. Both edit dialogs show the original apartment rent.

| Check | Observed result |
| --- | --- |
| Demo.cmd, default month | Nine matching rows. Income $3,650.00, expenses $1,411.65, net $2,238.35 before and after the visual changes. All six categories fit in the revised overview legend. |
| GUI rent edit | $1,050.00 to $950.00. The Housing slice changed from 74.4% to 72.4%. Expenses became $1,311.65 and net became $2,338.35. The isolated database stored 95000 cents. |
| Start.cmd, isolated personal-mode database | Created a $125.50 expense using the form and Tab navigation. Restart showed one matching transaction. Switching to the previous month showed zero. Returning restored the row. Opened and cancelled edit. Cancelled deletion, reopened confirmation and deleted. The list and database were empty afterward. |
| Window size | At 1920 × 1080 both charts fit side by side. Scrolling reveals the day axis. At 1280 × 720 charts stack and the ledger scrolls. The new-entry dialog showed a keyboard focus outline and both action buttons. |
| Isolation | Launchers ran from a disposable project directory with the same compiled binaries. The demo database was local to that directory. Start.cmd used an explicit test database. The working personal database had the same SHA-256 before and after. |

Coverage limits: these are window sizes on one high-DPI Windows desktop. Physical projector readability, other Windows scaling settings, and multi-monitor transitions were not tested.
