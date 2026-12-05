-- Fictional teaching fixture, installed once inside the schema transaction.
CREATE TABLE finance_demo(version INTEGER PRIMARY KEY);
INSERT INTO finance_demo VALUES (1);
INSERT INTO transactions(account_id,kind,amount_cents,date,category,description) VALUES
(1,'income',320000,'2026-11-02','Salary','Monthly pay'),
(1,'expense',105000,'2026-11-03','Housing','Apartment rent'),
(2,'expense',4250,'2026-11-05','Groceries','Farmers market'),
(1,'expense',6800,'2026-11-08','Transport','Monthly transit pass'),
(2,'expense',2350,'2026-11-11','Dining','Lunch with friends'),
(1,'income',45000,'2026-11-15','Freelance','Design project'),
(1,'expense',8240,'2026-11-17','Utilities','Electricity bill'),
(1,'expense',11325,'2026-11-21','Groceries','Weekly shopping'),
(2,'expense',3200,'2026-11-24','Leisure','Museum tickets'),
(1,'income',320000,'2026-10-02','Salary','Monthly pay'),
(1,'expense',105000,'2026-10-03','Housing','Apartment rent'),
(2,'expense',6475,'2026-10-19','Groceries','Weekly shopping');
