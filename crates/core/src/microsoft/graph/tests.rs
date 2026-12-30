use super::*;
use serde_json::json;

const TASKS: &str = "https://graph.microsoft.com/v1.0/me/todo/lists/L%2B%3D/tasks";
const EXPANDED: &str = "https://graph.microsoft.com/v1.0/me/todo/lists/L%2B%3D/tasks?$expand=checklistItems,linkedResources&$top=100";
const STEPS: &str = "https://graph.microsoft.com/v1.0/me/todo/lists/L%2B%3D/tasks/a/checklistItems";
const FILES: &str = "https://graph.microsoft.com/v1.0/me/todo/lists/L%2B%3D/tasks/a/attachments";

fn reply(status: u16, data: Value) -> Reply {
    Reply {
        status,
        retry_after: Some(0),
        length: None,
        body: Box::new(std::io::Cursor::new(serde_json::to_vec(&data).unwrap())),
    }
}

fn ok(data: Value) -> Reply {
    reply(200, data)
}

fn mock(script: Vec<(&str, Reply)>) -> Graph<'_> {
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    let mut script = script.into_iter();
    Graph {
        get: Box::new(move |url| {
            let (expected, response) = script.next().expect("unexpected Graph request");
            assert_eq!(url.as_str(), expected);
            Ok(response)
        }),
        remaining: LIMIT,
        cancelled: &ACTIVE,
    }
}

fn selected() -> Vec<Value> {
    vec![json!({"id":"L+=", "displayName":"Travel"})]
}

#[test]
fn pages_expanded_steps_and_attachment_details_are_merged_in_order() -> Result<()> {
    let list_next = format!("{LISTS}?$skiptoken=a%2B%3D");
    let tasks_next = format!("{TASKS}?$skiptoken=b");
    let steps_next = format!("{STEPS}?$skip=1").replace("%2B%3D", "+=");
    let files_next = format!("{FILES}?$skip=1");
    let detail = format!("{FILES}/f%3D");
    let mut graph = mock(vec![
        (
            LISTS,
            ok(
                json!({"value":[{"id":"L+=", "displayName":"旅行", "isShared":true,"wellknownListName":"defaultList"}],
           "@odata.nextLink":list_next}),
            ),
        ),
        (
            &list_next,
            ok(json!({"value":[{"id":"B","displayName":"Other"}]})),
        ),
        (EXPANDED, reply(429, Value::Null)),
        (
            EXPANDED,
            ok(json!({"value":[{
            "id":"a", "title":"Walk", "status":"notStarted", "hasAttachments":true,
            "linkedResources":[],"checklistItems":[{"id":"s","displayName":"Hat","isChecked":true}],
            "checklistItems@odata.nextLink":steps_next
        }],"@odata.nextLink":tasks_next})),
        ),
        (
            &tasks_next,
            ok(
                json!({"value":[{"id":"b","title":"Rest","status":"completed",
            "hasAttachments":false,"linkedResources":[],"checklistItems":[]}]}),
            ),
        ),
        (
            &steps_next,
            ok(json!({"value":[{"id":"t","displayName":"Boots","isChecked":false}]})),
        ),
        (FILES, ok(json!({"value":[], "@odata.nextLink":files_next}))),
        (
            &files_next,
            ok(json!({"value":[{"id":"f=","name":"Invoice.txt","size":7}]})),
        ),
        (
            &detail,
            ok(json!({"id":"f=", "contentBytes":"SW52b2ljZQ=="})),
        ),
    ]);
    let lists = graph.lists()?;
    assert_eq!(lists.len(), 2);
    assert_eq!(lists[0]["isShared"], true);
    assert!(lists[1]["isShared"].is_null());
    let snapshot = graph.snapshot(&lists[..1], true)?;
    assert_eq!(snapshot["value"].as_array().unwrap().len(), 1);
    let list = &snapshot["value"][0];
    assert_eq!(list["displayName"], "旅行");
    assert_eq!(list["wellknownListName"], "defaultList");
    assert_eq!(list["tasks"][0]["checklistItems"][0]["isChecked"], true);
    assert_eq!(list["tasks"][0]["checklistItems"][1]["id"], "t");
    assert_eq!(
        list["tasks"][0]["attachments"][0]["contentBytes"],
        "SW52b2ljZQ=="
    );
    assert_eq!(list["tasks"][1]["id"], "b");
    assert!(!snapshot.to_string().contains("@odata.nextLink"));
    Ok(())
}

#[test]
fn expand_fallback_and_file_choices_do_not_cause_unwanted_downloads() -> Result<()> {
    let links = format!("{TASKS}/a/linkedResources");
    let mut graph = mock(vec![
        (EXPANDED, reply(400, Value::Null)),
        (TASKS, ok(json!({"value":[{"id":"a"}]}))),
        (STEPS, ok(json!({"value":[{"id":"s"}]}))),
        (
            &links,
            ok(json!({"value":[{"id":"link","displayName":"Details"}]})),
        ),
        (
            FILES,
            ok(json!({"value":[{"id":"f","size": MAX_FILE + 1}]})),
        ),
        (
            EXPANDED,
            ok(
                json!({"value":[{"id":"a","linkedResources":[],"checklistItems":[],
            "hasAttachments":true, "attachments":[{"id":"f"}]}]}),
            ),
        ),
    ]);
    let data = graph.snapshot(&selected(), true)?;
    let task = &data["value"][0]["tasks"][0];
    assert_eq!(task["checklistItems"][0]["id"], "s");
    assert_eq!(task["linkedResources"][0]["displayName"], "Details");
    assert_eq!(task["attachments"][0]["size"], MAX_FILE + 1);
    let data = graph.snapshot(&selected(), false)?;
    let task = &data["value"][0]["tasks"][0];
    assert_eq!(task["hasAttachments"], true);
    assert!(task.get("attachments").is_none());
    Ok(())
}

#[test]
fn bad_links_and_paging_loops_are_rejected_before_another_request() {
    for link in [
        "https://graph.microsoft.com.example.org/v1.0/me/todo/lists",
        "http://graph.microsoft.com/v1.0/me/todo/lists",
        "https://test@graph.microsoft.com/v1.0/me/todo/lists",
        "https://graph.microsoft.com:444/v1.0/me/todo/lists",
        "https://graph.microsoft.com/v1.0/me/todo/lists#fragment",
        "https://graph.microsoft.com/v1.0/me/todo/lists/wrong",
        "relative",
        LISTS,
    ] {
        let mut graph = mock(vec![(
            LISTS,
            ok(json!({"value":[], "@odata.nextLink":link})),
        )]);
        assert_eq!(graph.lists().unwrap_err().to_string(), INVALID);
    }
    let mut graph = mock(vec![(
        EXPANDED,
        ok(json!({"value":[], "@odata.nextLink":EXPANDED})),
    )]);
    assert_eq!(
        graph.snapshot(&selected(), false).unwrap_err().to_string(),
        INVALID
    );
    let mut graph = mock(vec![(
        EXPANDED,
        ok(json!({"value":[{
            "id":"a", "linkedResources":[],"checklistItems":[], "checklistItems@odata.nextLink":FILES
        }]})),
    )]);
    assert_eq!(
        graph.snapshot(&selected(), true).unwrap_err().to_string(),
        INVALID
    );
}

#[test]
fn attachment_details_cannot_hide_a_size_mismatch_or_an_unverified_empty_body() -> Result<()> {
    let detail = format!("{FILES}/f");
    let load = |listed: Value, reported: Value, bytes: &str| {
        mock(vec![
            (
                FILES,
                ok(json!({"value":[{"id":"f","name":"Receipt","size":listed}]})),
            ),
            (
                &detail,
                ok(json!({"id":"f","size":reported,"contentBytes":bytes})),
            ),
        ])
        .files(&mut json!({"hasAttachments":true}), &format!("{TASKS}/a"))
    };
    // The listing agrees with the single byte, but the detail says two.
    for (listed, reported, bytes) in [
        (json!(1), json!(2), "AQ=="),
        (json!(1), json!("1"), "AQ=="),
        (json!("1"), json!(1), "AQ=="),
        (Value::Null, Value::Null, ""),
        (json!(1), Value::Null, ""),
    ] {
        assert_eq!(
            load(listed, reported, bytes).unwrap_err().to_string(),
            INVALID
        );
    }
    load(json!(0), Value::Null, "")?;
    load(Value::Null, json!(0), "")?;
    load(json!(1), json!(1), "AQ==")?;
    load(Value::Null, Value::Null, "AQ==")?;
    Ok(())
}

#[test]
fn invalid_or_missing_data_never_produces_a_partial_snapshot() {
    for data in [
        json!({"value":[{}]}),
        json!({"value":[{"id":"L","displayName":"A","isShared":"not a boolean"}]}),
        json!({"value":[{"id":"L","displayName":"A"},{"id":"L","displayName":"B"}]}),
        json!({"value":null}),
    ] {
        assert_eq!(
            mock(vec![(LISTS, ok(data))])
                .lists()
                .unwrap_err()
                .to_string(),
            INVALID
        );
    }
    let detail = format!("{FILES}/f");
    for data in [
        json!({"id":"f"}),
        json!({"id":"other","contentBytes":"AQ=="}),
    ] {
        let mut graph = mock(vec![
            (
                EXPANDED,
                ok(
                    json!({"value":[{"id":"a","linkedResources":[],"checklistItems":[],"hasAttachments":true}]}),
                ),
            ),
            (FILES, ok(json!({"value":[{"id":"f"}]}))),
            (&detail, ok(data)),
        ]);
        assert_eq!(
            graph.snapshot(&selected(), true).unwrap_err().to_string(),
            INVALID
        );
    }
    let next = format!("{TASKS}?$skip=1");
    let mut graph = mock(vec![
        (
            EXPANDED,
            ok(json!({"value":[{"id":"a"}], "@odata.nextLink":next})),
        ),
        (&next, reply(401, json!({"error":"sensitive information"}))),
    ]);
    assert_eq!(
        graph.snapshot(&selected(), true).unwrap_err().to_string(),
        REJECTED
    );
}

#[test]
fn redirect_throttling_cancellation_and_byte_budget_are_enforced() {
    for (status, message) in [(302, UNAVAILABLE), (403, REJECTED)] {
        let mut graph = mock(vec![(LISTS, reply(status, Value::Null))]);
        assert_eq!(graph.lists().unwrap_err().to_string(), message);
    }
    let mut graph = mock((0..4).map(|_| (LISTS, reply(503, Value::Null))).collect());
    assert_eq!(graph.lists().unwrap_err().to_string(), BUSY);
    let cancelled = AtomicBool::new(true);
    let mut graph = mock(vec![]);
    graph.cancelled = &cancelled;
    assert_eq!(graph.lists().unwrap_err().to_string(), CANCELLED);

    let next = format!("{LISTS}?$skip=1");
    let first = json!({"value":[], "@odata.nextLink":next});
    let first_size = first.to_string().len();
    let mut graph = mock(vec![(LISTS, ok(first)), (&next, ok(json!({"value":[]})))]);
    graph.remaining = first_size + 1;
    assert_eq!(graph.lists().unwrap_err().to_string(), TOO_LARGE);
    let mut large = ok(json!({"value":[]}));
    large.length = Some((LIMIT + 1) as u64);
    assert_eq!(
        mock(vec![(LISTS, large)]).lists().unwrap_err().to_string(),
        TOO_LARGE
    );
}
