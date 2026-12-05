//! API contract, restart persistence and analytics regression checks.
use actix_web::{App, test, web};
use chrono::NaiveDate;
use finance_tracker::{
    Entry, Kind, Transaction,
    api::{Store, configure},
    parse_amount, summarize,
};

fn entry(kind: Kind, amount_cents: i64, date: &str, category: &str) -> Entry {
    Entry {
        account_id: 1,
        kind,
        amount_cents,
        date: date.into(),
        category: category.into(),
        description: "Test transaction".into(),
    }
}

#[actix_web::test]
async fn rest_crud_survives_reopening_the_database() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("test.sqlite");
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(Store::open(&path).unwrap()))
            .configure(configure),
    )
    .await;
    let url = "/api/transactions";
    for endpoint in ["/api/users", "/api/accounts"] {
        let response: serde_json::Value = test::call_and_read_body_json(
            &app,
            test::TestRequest::get().uri(endpoint).to_request(),
        )
        .await;
        assert!(!response.as_array().unwrap().is_empty());
    }
    let mut payload = entry(Kind::Expense, 1599, "2024-02-29", "  Groceries  ");
    let response = test::call_service(
        &app,
        test::TestRequest::post()
            .uri(url)
            .set_json(&payload)
            .to_request(),
    )
    .await;
    assert_eq!(response.status(), 201);
    let created: Transaction = test::read_body_json(response).await;
    assert_eq!(created.entry.category, "Groceries");
    let item = format!("{url}/{}", created.id);
    payload.date = "2023-02-29".into();
    let response = test::call_service(
        &app,
        test::TestRequest::put()
            .uri(&item)
            .set_json(&payload)
            .to_request(),
    )
    .await;
    assert_eq!(response.status(), 400);
    let row: Transaction =
        test::call_and_read_body_json(&app, test::TestRequest::get().uri(&item).to_request()).await;
    assert_eq!(row.entry.date, "2024-02-29");
    payload.date = "2024-02-28".into();
    payload.account_id = 99;
    let response = test::call_service(
        &app,
        test::TestRequest::put()
            .uri(&item)
            .set_json(&payload)
            .to_request(),
    )
    .await;
    assert_eq!(response.status(), 400);
    payload.account_id = 2;
    payload.amount_cents = 2400;
    let response = test::call_service(
        &app,
        test::TestRequest::put()
            .uri(&item)
            .set_json(&payload)
            .to_request(),
    )
    .await;
    assert_eq!(response.status(), 200);
    drop(app);
    let reopened = test::init_service(
        App::new()
            .app_data(web::Data::new(Store::open(path).unwrap()))
            .configure(configure),
    )
    .await;
    let rows: Vec<Transaction> =
        test::call_and_read_body_json(&reopened, test::TestRequest::get().uri(url).to_request())
            .await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, created.id);
    assert_eq!(rows[0].entry.account_id, 2);
    assert_eq!(rows[0].entry.amount_cents, 2400);
    assert_eq!(
        test::call_service(
            &reopened,
            test::TestRequest::delete().uri(&item).to_request()
        )
        .await
        .status(),
        204
    );
    assert_eq!(
        test::call_service(&reopened, test::TestRequest::get().uri(&item).to_request())
            .await
            .status(),
        404
    );
    let rows: Vec<Transaction> =
        test::call_and_read_body_json(&reopened, test::TestRequest::get().uri(url).to_request())
            .await;
    assert!(rows.is_empty());
    let response = test::call_service(
        &reopened,
        test::TestRequest::post()
            .uri(url)
            .insert_header(("content-type", "application/json"))
            .set_payload("{")
            .to_request(),
    )
    .await;
    assert_eq!(response.status(), 400);
    let error: serde_json::Value = test::read_body_json(response).await;
    assert!(error["error"].is_string());
}

#[::core::prelude::v1::test]
fn calendar_totals_are_exact_and_ignore_other_months() {
    let rows = [
        entry(Kind::Expense, 199, "2024-02-01", "Food"),
        entry(Kind::Expense, 1, "2024-02-29", "Food"),
        entry(Kind::Expense, 350, "2024-02-29", "Transit"),
        entry(Kind::Income, 5000, "2024-02-29", "Food"),
        entry(Kind::Expense, 1000, "2024-03-01", "Food"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, entry)| Transaction {
        id: i as i64,
        entry,
    })
    .collect::<Vec<_>>();
    let summary = summarize(&rows, NaiveDate::from_ymd_opt(2024, 2, 1).unwrap());
    assert_eq!(summary.daily_net.len(), 29);
    assert_eq!(summary.daily_net[0], -199);
    assert_eq!(summary.daily_net[1], 0);
    assert_eq!(summary.daily_net[28], 4649);
    assert_eq!(summary.income, 5000);
    assert_eq!(summary.expenses, 550);
    assert_eq!(summary.spending["Food"], 200);
    assert_eq!(summary.daily_net.iter().sum::<i128>(), 4450);
}

#[::core::prelude::v1::test]
fn amount_parser_does_not_round() {
    for (input, expected) in [
        ("1", Some(100)),
        ("1.2", Some(120)),
        ("0.01", Some(1)),
        ("999999999.99", Some(99_999_999_999)),
        ("1000000000", None),
        ("0", None),
        ("0.001", None),
        ("-1", None),
        ("1e2", None),
        ("1.", None),
    ] {
        assert_eq!(parse_amount(input), expected, "{input}");
    }
}

#[actix_web::test]
async fn demo_seed_isolated_repeatable_and_editable() {
    let dir = tempfile::tempdir().unwrap();
    let personal = dir.path().join("finance.sqlite");
    let demo = dir.path().join("demo.sqlite");
    Store::open(&personal).unwrap();
    assert!(Store::open_demo(&personal).is_err());
    Store::open_demo(&demo).unwrap();
    let store = Store::open_demo(&demo).unwrap();
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(store))
            .configure(configure),
    )
    .await;
    let url = "/api/transactions";
    let rows: Vec<Transaction> =
        test::call_and_read_body_json(&app, test::TestRequest::get().uri(url).to_request()).await;
    assert_eq!(rows.len(), 12);
    let nov = summarize(&rows, NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
    assert_eq!((nov.income, nov.expenses), (365000, 141165));
    assert_eq!(nov.spending["Groceries"], 15575);
    assert_eq!(nov.daily_net.iter().sum::<i128>(), 223835);
    let oct = summarize(&rows, NaiveDate::from_ymd_opt(2026, 10, 1).unwrap());
    assert_eq!((oct.income, oct.expenses), (320000, 111475));
    let uri = format!("{url}/{}", rows[0].id);
    assert_eq!(
        test::call_service(&app, test::TestRequest::delete().uri(&uri).to_request())
            .await
            .status(),
        204
    );
    drop(app);
    let reopened = test::init_service(
        App::new()
            .app_data(web::Data::new(Store::open_demo(demo).unwrap()))
            .configure(configure),
    )
    .await;
    assert_eq!(
        test::call_service(&reopened, test::TestRequest::get().uri(&uri).to_request())
            .await
            .status(),
        404
    );
    let normal = test::init_service(
        App::new()
            .app_data(web::Data::new(Store::open(personal).unwrap()))
            .configure(configure),
    )
    .await;
    let normal_rows: Vec<Transaction> =
        test::call_and_read_body_json(&normal, test::TestRequest::get().uri(url).to_request())
            .await;
    assert!(normal_rows.is_empty());
}
