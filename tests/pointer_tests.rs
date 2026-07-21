use std::io::Cursor;

use jptr_core::{parse_pointer, resolve, Json, Parser};

const DOC: &str = r#"{
  "items": [
    {"name": "order.created", "attempts": 2},
    {"name": "invoice.paid", "attempts": 1}
  ],
  "meta": {"source": "webhook"},
  "a/b": {"c~d": true}
}"#;

fn load() -> Json {
    Parser::new(Cursor::new(DOC.as_bytes()))
        .parse_document()
        .expect("fixture should parse")
}

fn pick<'a>(doc: &'a Json, pointer: &str) -> Result<&'a Json, String> {
    let tokens = parse_pointer(pointer).map_err(|err| err.to_string())?;
    resolve(doc, &tokens).map_err(|err| err.to_string())
}

#[test]
fn reads_object_keys() {
    let doc = load();
    assert_eq!(pick(&doc, "/meta/source").unwrap(), &Json::String("webhook".into()));
}

#[test]
fn reads_array_indexes() {
    let doc = load();
    assert_eq!(pick(&doc, "/items/1/name").unwrap(), &Json::String("invoice.paid".into()));
    assert_eq!(pick(&doc, "/items/0/attempts").unwrap(), &Json::Number(2.0));
}

#[test]
fn empty_pointer_is_root() {
    let doc = load();
    assert_eq!(pick(&doc, "").unwrap(), &doc);
}

#[test]
fn unescapes_tilde_and_slash() {
    let doc = load();
    assert_eq!(pick(&doc, "/a~1b/c~0d").unwrap(), &Json::Bool(true));
}

#[test]
fn rejects_bad_pointers() {
    let doc = load();
    assert!(pick(&doc, "items/0").is_err());
    assert!(pick(&doc, "/items/9").is_err());
    assert!(pick(&doc, "/items/-").is_err());
    assert!(pick(&doc, "/a~2b").is_err());
}
