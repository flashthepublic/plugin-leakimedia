//! Calls the built plugin (`cargo build --release --target wasm32-unknown-unknown` first).

use extism::*;
use rs_plugin_common_interfaces::{
    lookup::{RsLookupMovie, RsLookupPerson, RsLookupQuery, RsLookupSourceResult, RsLookupWrapper},
    request::{RsRequest, RsRequestPluginRequest},
    CredentialType, PluginCredential, RsLink, RsLinkType, RsRequestStatus, RsUserAction,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaginatedLookupSourceResult {
    result: RsLookupSourceResult,
    next_page_key: Option<String>,
}

fn build_plugin() -> Plugin {
    let wasm = Wasm::file("target/wasm32-unknown-unknown/release/plugin_leakimedia.wasm");
    let manifest = Manifest::new([wasm]).with_allowed_host("*");
    Plugin::new(&manifest, [], true).expect("Failed to create plugin")
}

fn credential(cookie: &str) -> PluginCredential {
    PluginCredential {
        kind: CredentialType::Token,
        login: None,
        password: Some(cookie.into()),
        settings: serde_json::Value::Null,
        user_ref: None,
        refresh_token: None,
        expires: None,
    }
}

fn lookup(
    query: RsLookupQuery,
    credential: Option<PluginCredential>,
) -> Result<PaginatedLookupSourceResult, Error> {
    let input = serde_json::to_string(&RsLookupWrapper {
        query,
        credential,
        params: None,
    })
    .unwrap();
    let mut plugin = build_plugin();
    let output = plugin.call::<&str, &[u8]>("lookup", &input)?;
    Ok(serde_json::from_slice(output).expect("Failed to parse lookup answer"))
}

fn process(
    function: &str,
    request: RsRequest,
    credential: Option<PluginCredential>,
) -> Result<RsRequest, Error> {
    let input = serde_json::to_string(&RsRequestPluginRequest {
        request,
        credential,
        params: None,
    })
    .unwrap();
    let mut plugin = build_plugin();
    let output = plugin.call::<&str, &[u8]>(function, &input)?;
    Ok(serde_json::from_slice(output).expect("Failed to parse request"))
}

fn thread(id: &str) -> RsLink {
    RsLink {
        platform: "leakimedia".into(),
        kind: Some(RsLinkType::Profile),
        id: id.into(),
        ..Default::default()
    }
}

fn person(socials: Option<Vec<RsLink>>, page_key: Option<String>) -> RsLookupQuery {
    RsLookupQuery::Person(RsLookupPerson {
        name: Some("Someone".into()),
        socials,
        page_key,
        ..Default::default()
    })
}

#[test]
fn infos_report_the_crate_version() {
    let mut plugin = build_plugin();
    let output = plugin
        .call::<&str, &[u8]>("infos", "")
        .expect("infos call failed");
    let info: serde_json::Value = serde_json::from_slice(output).unwrap();
    assert_eq!(info["name"], "Leakimedia");
    assert_eq!(
        info["version"],
        env!("CARGO_PKG_VERSION_MINOR").parse::<u16>().unwrap()
    );
    assert_eq!(
        info["capabilities"],
        serde_json::json!(["urlParser", "lookup", "request"])
    );
    assert_eq!(
        info["repo"],
        "https://github.com/flashthepublic/plugin-leakimedia"
    );
}

#[test]
fn parse_and_expand() {
    let mut plugin = build_plugin();
    let output = plugin
        .call::<&str, &[u8]>(
            "parse",
            "https://leakimedia.com/threads/sample_name.12345/page-2",
        )
        .expect("parse call failed");
    let link: RsLink = serde_json::from_slice(output).unwrap();
    assert_eq!(
        link,
        RsLink {
            plugin: Some("lamruil".into()),
            ..thread("sample_name.12345")
        }
    );

    let input = serde_json::to_string(&link).unwrap();
    let output = plugin
        .call::<&str, &str>("expand", &input)
        .expect("expand call failed");
    assert_eq!(output, "https://leakimedia.com/threads/sample_name.12345/");

    assert!(plugin
        .call::<&str, &[u8]>("parse", "https://example.com/threads/x.1/")
        .is_err());
}

#[test]
fn only_a_person_with_a_leakimedia_thread_applies() {
    let movie = RsLookupQuery::Movie(RsLookupMovie {
        name: Some("A movie".into()),
        ..Default::default()
    });
    let instagram = RsLink {
        platform: "instagram".into(),
        kind: Some(RsLinkType::Profile),
        id: "someone".into(),
        ..Default::default()
    };
    for query in [
        movie,
        person(None, None),
        person(Some(vec![instagram]), None),
    ] {
        let answer = lookup(query, None).expect("lookup failed");
        assert!(matches!(answer.result, RsLookupSourceResult::NotApplicable));
        assert_eq!(answer.next_page_key, None);
    }
}

#[test]
fn an_attachment_is_read_only_with_the_cookie() {
    let attachment = RsRequest {
        url: "https://leakimedia.com/attachments/clip-mp4.1477924/".into(),
        permanent: true,
        ..Default::default()
    };
    // Without the cookie, only a member's browser can get it.
    let asked = process("process", attachment.clone(), None).expect("process failed");
    assert_eq!(asked.status, RsRequestStatus::RequireUser);
    let action = asked.require_user.expect("the action");
    assert_eq!(action.action, RsUserAction::Browser);
    assert_eq!(action.url, attachment.url);
    assert_eq!(asked.headers, None);

    let read =
        process("process", attachment.clone(), Some(credential("1,abc"))).expect("process failed");
    assert_eq!(read.status, RsRequestStatus::FinalPrivate);
    assert_eq!(
        read.headers,
        Some(vec![("Cookie".to_string(), "xf_user=1,abc".to_string())])
    );
    assert!(!read.permanent);

    let kept = process("request_permanent", attachment.clone(), None).expect("permanent failed");
    assert_eq!(kept.url, attachment.url);
    assert!(kept.permanent);

    for function in ["process", "request_permanent"] {
        assert!(process(
            function,
            RsRequest::from_url("https://other.example/v/2"),
            Some(credential("1,abc"))
        )
        .is_err());
    }
}

/// Live, as a guest: `LEAKIMEDIA_THREAD=<name.12345> cargo test --test lookup_test -- --ignored`.
/// With `LEAKIMEDIA_COOKIE=<xf_user cookie>` too, as a member.
#[test]
#[ignore]
fn live_latest_posts_of_a_thread() {
    let id = std::env::var("LEAKIMEDIA_THREAD").expect("LEAKIMEDIA_THREAD");
    let credential = std::env::var("LEAKIMEDIA_COOKIE")
        .ok()
        .map(|cookie| credential(&cookie));
    let answer =
        lookup(person(Some(vec![thread(&id)]), None), credential.clone()).expect("lookup failed");
    println!("next page: {:?}", answer.next_page_key);
    let groups = match answer.result {
        RsLookupSourceResult::GroupRequest(groups) => groups,
        RsLookupSourceResult::NotFound => vec![],
        other => panic!("unexpected answer: {:?}", other),
    };
    for group in &groups {
        println!(
            "{:?} {:?}",
            group.requests[0].origin_url,
            group.group_thumbnail.as_ref().map(|t| &t.url)
        );
        for request in &group.requests {
            println!(
                "   {:?} {:?} {} {:?}",
                request.status, request.kind, request.url, request.filename
            );
        }
    }
    assert!(groups
        .iter()
        .flat_map(|g| &g.requests)
        .all(|r| r.origin_url.is_some() && r.created.is_some()));
    let dates: Vec<i64> = groups
        .iter()
        .map(|g| g.requests[0].created.unwrap())
        .collect();
    assert!(dates.windows(2).all(|w| w[0] >= w[1]), "newest first");

    if let Some(key) = answer.next_page_key {
        let previous = lookup(person(Some(vec![thread(&id)]), Some(key)), credential)
            .expect("previous page failed");
        assert!(matches!(
            previous.result,
            RsLookupSourceResult::GroupRequest(_) | RsLookupSourceResult::NotFound
        ));
    }
}
