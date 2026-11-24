CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 60)
);
CREATE TABLE IF NOT EXISTS accounts (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id),
    name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 60),
    UNIQUE(user_id, name)
);
CREATE TABLE IF NOT EXISTS transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES accounts(id),
    kind TEXT NOT NULL CHECK(kind IN ('income','expense')),
    amount_cents INTEGER NOT NULL CHECK(typeof(amount_cents) = 'integer' AND amount_cents BETWEEN 1 AND 99999999999),
    date TEXT NOT NULL CHECK(length(date) = 10),
    category TEXT NOT NULL CHECK(length(category) BETWEEN 1 AND 40),
    description TEXT NOT NULL CHECK(length(description) <= 200)
);
CREATE INDEX IF NOT EXISTS transactions_account_date ON transactions(account_id, date DESC, id DESC);
INSERT OR IGNORE INTO users(id, name) VALUES (1, 'Personal');
INSERT OR IGNORE INTO accounts(id, user_id, name) VALUES (1, 1, 'Checking'), (2, 1, 'Cash');
