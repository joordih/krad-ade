use serde_json::Value;

const SUMMARY_KEYS: &[&str] = &[
    "file_path",
    "filePath",
    "path",
    "command",
    "pattern",
    "query",
    "url",
    "description",
];

pub(crate) fn tool_summary(input: Option<&Value>) -> String {
    input
        .and_then(|input| {
            SUMMARY_KEYS
                .iter()
                .find_map(|key| input.get(key).and_then(Value::as_str))
        })
        .unwrap_or_default()
        .to_owned()
}
