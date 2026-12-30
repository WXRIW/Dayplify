mod common;

use anyhow::Result;
use common::TestServer;
use dayplify_server::app_with_admin;
use reqwest::{StatusCode, blocking::Client};
use rusqlite::Connection;
use serde_json::{Value, json};

const ADMIN: &str = "test-only-directory-key-1234567890";

#[test]
fn directory_limits_pages_and_filters_ten_thousand_accounts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (server, owner) = common::provision(dir.path())?;
    drop(server);
    let db = Connection::open(dir.path().join("accounts.db"))?;
    // A disabled account can also have a future retry time. It must only
    // appear in the disabled count, leaving the three filters disjoint.
    db.execute_batch(
        "WITH RECURSIVE series(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM series WHERE n<9999)
         INSERT INTO accounts(id, username, password_hash, disabled, retry_at)
         SELECT printf('00000000-0000-4000-8000-%012d', n),
                printf('Acc_%04d', n), 'private-hash', n%10=0,
                CASE WHEN n%20 IN (0,1) THEN unixepoch()+3600 ELSE 0 END
         FROM series;
         INSERT INTO sessions(token_hash,account_id,expires)
         SELECT 'private-' || n, '00000000-0000-4000-8000-000000000001',
                CASE WHEN n=3 THEN 0 ELSE unixepoch()+3600 END
         FROM (SELECT 1 AS n UNION ALL SELECT 2 UNION ALL SELECT 3);",
    )?;
    let server = TestServer::start_router(app_with_admin(dir.path(), ADMIN)?)?;
    let http = Client::builder().no_proxy().build()?;
    let request = |query: &str| {
        http.get(format!("{}/admin/api/overview?{query}", server.url))
            .bearer_auth(ADMIN)
            .send()
    };
    let overview = |query: &str| -> Result<Value> {
        let response = request(query)?.error_for_status()?;
        assert_eq!(response.headers()["cache-control"], "no-store");
        let value: Value = response.json()?;
        assert_eq!(value["total_accounts"], 10001);
        assert_eq!(value["active_sessions"], 3);
        assert_eq!(value["disabled_accounts"], 1000);
        assert_eq!(value["locked_accounts"], 500);
        assert!(value["next_unlock"].as_i64() > value["as_of"].as_i64());
        assert!(!value.to_string().contains("private-"));
        Ok(value)
    };
    let first = overview("")?;
    assert_eq!(first["page"], 1);
    assert_eq!(first["page_size"], 50);
    assert_eq!(first["matched_accounts"], 10001);
    assert_eq!(first["accounts"].as_array().unwrap().len(), 50);
    assert_eq!(first["accounts"][1]["active_sessions"], 2);
    assert_eq!(first["accounts"][49]["username"], "Acc_0049");
    assert_eq!(overview("page=2")?["accounts"][0]["username"], "Acc_0050");
    let last = overview("page=4294967295&page_size=100")?;
    assert_eq!(last["page"], 101);
    assert_eq!(last["accounts"].as_array().unwrap().len(), 1);
    assert_eq!(last["accounts"][0]["id"], owner["account_id"]);

    for (status, count, user) in [
        ("locked", 500, "Acc_0001"),
        ("enabled", 8501, "Acc_0002"),
        ("disabled", 1000, "Acc_0000"),
    ] {
        let results = overview(&format!("status={status}&page_size=100"))?;
        assert_eq!(results["matched_accounts"], count);
        assert_eq!(results["accounts"].as_array().unwrap().len(), 100);
        assert_eq!(results["accounts"][0]["username"], user);
    }
    let matches = overview("q=CC_12&status=locked&page_size=2&page=3")?;
    assert_eq!(matches["matched_accounts"], 5);
    assert_eq!(matches["accounts"][0]["username"], "Acc_1281");
    let owner_id = owner["account_id"].as_str().unwrap();
    let uuid = overview(&format!("q={}", owner_id.to_uppercase()))?;
    assert_eq!(uuid["accounts"], last["accounts"]);
    // Keep an open dialog up to date if filtering removes the selected row.
    let off_page = overview(&format!("status=disabled&focus={owner_id}"))?;
    assert_eq!(off_page["focused_account"], last["accounts"][0]);
    for query in [
        "q=%25",
        "q=Acc_1_",
        "q=%27%20OR%201%3D1",
        "q=owner&status=locked",
    ] {
        let empty = overview(query)?;
        assert_eq!(empty["matched_accounts"], 0);
        assert_eq!(empty["accounts"], json!([]));
        assert_eq!(empty["page"], 1);
    }
    for query in [
        "page=0",
        "page=-1",
        "page_size=101",
        "page_size=0",
        "page_size=2&page_size=3",
        "status=unknown",
        "focus=bogus",
        &format!("q={}", "a".repeat(65)),
    ] {
        assert_eq!(request(query)?.status(), StatusCode::BAD_REQUEST);
    }
    Ok(())
}
