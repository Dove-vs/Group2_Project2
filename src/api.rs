//! Actix JSON routes and SQLite persistence.
use crate::{Account, Entry, Kind, Transaction, User};
use actix_web::{HttpResponse, ResponseError, http::StatusCode, web};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// Database location shared by HTTP handlers.
pub struct Store(PathBuf);

impl Store {
    /// Initialize the schema and default local accounts.
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let store = Self(path.as_ref().to_owned());
        let mut connection = store.connect()?;
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("schema.sql"))?;
        transaction.commit()?;
        Ok(store)
    }

    /// Seed an empty demonstration database atomically; reject unrelated existing files.
    pub fn open_demo(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let store = Self(path.as_ref().to_owned());
        let mut connection = store.connect()?;
        let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let existing: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table')",
            [],
            |r| r.get(0),
        )?;
        if existing {
            let marked: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM finance_demo WHERE version=1)",
                [],
                |r| r.get(0),
            )?;
            if !marked {
                return Err(rusqlite::Error::InvalidQuery);
            }
        } else {
            tx.execute_batch(include_str!("schema.sql"))?;
            tx.execute_batch(include_str!("demo.sql"))?;
        }
        tx.commit()?;
        Ok(store)
    }

    fn connect(&self) -> rusqlite::Result<Connection> {
        let connection = Connection::open(&self.0)?;
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(connection)
    }
}

fn error(status: StatusCode, message: &str) -> HttpResponse {
    HttpResponse::build(status).json(json!({ "error": message }))
}

fn missing() -> Reply {
    Reply::json(
        StatusCode::NOT_FOUND,
        json!({"error": "Transaction not found."}),
    )
}

struct Reply {
    status: StatusCode,
    body: Option<serde_json::Value>,
}

impl Reply {
    fn json(status: StatusCode, value: impl serde::Serialize) -> Self {
        Self {
            status,
            body: Some(json!(value)),
        }
    }

    fn into_response(self) -> HttpResponse {
        let mut response = HttpResponse::build(self.status);
        match self.body {
            Some(body) => response.json(body),
            None => response.finish(),
        }
    }
}
async fn database(
    store: web::Data<Store>,
    action: impl FnOnce(Connection) -> rusqlite::Result<Reply> + Send + 'static,
) -> HttpResponse {
    match web::block(move || action(store.connect()?)).await {
        Ok(Ok(reply)) => reply.into_response(),
        Ok(Err(cause)) => {
            eprintln!("SQLite: {cause}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not access the ledger.",
            )
        }
        Err(cause) => {
            eprintln!("Database worker: {cause}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Database worker unavailable.",
            )
        }
    }
}

fn row_to_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<Transaction> {
    Ok(Transaction {
        id: row.get(0)?,
        entry: Entry {
            account_id: row.get(1)?,
            kind: if row.get::<_, String>(2)? == "income" {
                Kind::Income
            } else {
                Kind::Expense
            },
            amount_cents: row.get(3)?,
            date: row.get(4)?,
            category: row.get(5)?,
            description: row.get(6)?,
        },
    })
}

async fn users(store: web::Data<Store>) -> HttpResponse {
    database(store, |connection| {
        let mut statement = connection.prepare("SELECT id, name FROM users ORDER BY id")?;
        let rows = statement
            .query_map([], |row| {
                Ok(User {
                    id: row.get(0)?,
                    name: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Reply::json(StatusCode::OK, rows))
    })
    .await
}

async fn accounts(store: web::Data<Store>) -> HttpResponse {
    database(store, |connection| {
        let mut statement =
            connection.prepare("SELECT id, user_id, name FROM accounts ORDER BY id")?;
        let rows = statement
            .query_map([], |row| {
                Ok(Account {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    name: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Reply::json(StatusCode::OK, rows))
    })
    .await
}

const SELECT: &str =
    "SELECT id, account_id, kind, amount_cents, date, category, description FROM transactions";

async fn list(store: web::Data<Store>) -> HttpResponse {
    database(store, |connection| {
        let mut statement = connection.prepare(&format!("{SELECT} ORDER BY date DESC, id DESC"))?;
        let rows = statement
            .query_map([], row_to_entry)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Reply::json(StatusCode::OK, rows))
    })
    .await
}

async fn get(store: web::Data<Store>, id: web::Path<i64>) -> HttpResponse {
    database(store, move |connection| {
        let row = connection
            .query_row(
                &format!("{SELECT} WHERE id=?1"),
                [id.into_inner()],
                row_to_entry,
            )
            .optional()?;
        Ok(row
            .map(|row| Reply::json(StatusCode::OK, row))
            .unwrap_or_else(missing))
    })
    .await
}

async fn save(store: web::Data<Store>, id: Option<i64>, entry: Entry) -> HttpResponse {
    let entry = match entry.validated() {
        Ok(entry) => entry,
        Err(message) => return error(StatusCode::BAD_REQUEST, message),
    };
    database(store, move |connection| {
        let account_exists: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1)", [entry.account_id], |row| row.get(0),
        )?;
        if !account_exists { return Ok(Reply::json(StatusCode::BAD_REQUEST, json!({"error": "Account does not exist."}))); }
        let kind = entry.kind.as_str();
        let (id, status) = match id {
            Some(id) => {
                let affected = connection.execute(
                    "UPDATE transactions SET account_id=?1,kind=?2,amount_cents=?3,date=?4,category=?5,description=?6 WHERE id=?7",
                    params![entry.account_id, kind, entry.amount_cents, entry.date, entry.category, entry.description, id],
                )?;
                if affected == 0 { return Ok(missing()); }
                (id, StatusCode::OK)
            }
            None => {
                connection.execute(
                    "INSERT INTO transactions(account_id,kind,amount_cents,date,category,description) VALUES (?1,?2,?3,?4,?5,?6)",
                    params![entry.account_id, kind, entry.amount_cents, entry.date, entry.category, entry.description],
                )?;
                (connection.last_insert_rowid(), StatusCode::CREATED)
            }
        };
        Ok(Reply::json(status, Transaction { id, entry }))
    }).await
}

async fn create(store: web::Data<Store>, entry: web::Json<Entry>) -> HttpResponse {
    save(store, None, entry.into_inner()).await
}

async fn replace(
    store: web::Data<Store>,
    id: web::Path<i64>,
    entry: web::Json<Entry>,
) -> HttpResponse {
    save(store, Some(id.into_inner()), entry.into_inner()).await
}

async fn delete(store: web::Data<Store>, id: web::Path<i64>) -> HttpResponse {
    database(store, move |connection| {
        let affected =
            connection.execute("DELETE FROM transactions WHERE id=?1", [id.into_inner()])?;
        Ok(if affected == 0 {
            missing()
        } else {
            Reply {
                status: StatusCode::NO_CONTENT,
                body: None,
            }
        })
    })
    .await
}

/// Register the complete local API under /api.
pub fn configure(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/api")
            .app_data(
                web::JsonConfig::default()
                    .limit(8192)
                    .error_handler(|cause, _| {
                        let response = error(cause.status_code(), "Invalid JSON request body.");
                        actix_web::error::InternalError::from_response(cause, response).into()
                    }),
            )
            .app_data(web::PathConfig::default().error_handler(|cause, _| {
                let response = error(StatusCode::BAD_REQUEST, "Invalid transaction ID.");
                actix_web::error::InternalError::from_response(cause, response).into()
            }))
            .route("/users", web::get().to(users))
            .route("/accounts", web::get().to(accounts))
            .service(
                web::resource("/transactions")
                    .route(web::get().to(list))
                    .route(web::post().to(create)),
            )
            .service(
                web::resource("/transactions/{id}")
                    .route(web::get().to(get))
                    .route(web::put().to(replace))
                    .route(web::delete().to(delete)),
            ),
    );
}
