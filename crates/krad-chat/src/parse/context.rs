use krad_domain::{ContextOrigin, ContextSource};
use serde::Deserialize;
use serde_json::Value;

const MESSAGES: &str = "messages";

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CategoryKind {
    Used,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Category {
    id: String,
    name: String,
    tokens: u64,
    kind: CategoryKind,
}

#[derive(Deserialize)]
struct ContextUsage {
    categories: Vec<Category>,
}

pub(crate) fn claude_context_sources(reply: &Value) -> Vec<ContextSource> {
    let Ok(usage) = ContextUsage::deserialize(reply) else {
        return Vec::new();
    };
    usage
        .categories
        .into_iter()
        .filter(|category| category.kind == CategoryKind::Used && category.tokens > 0)
        .map(|category| ContextSource {
            origin: if category.id == MESSAGES {
                ContextOrigin::Conversation
            } else {
                ContextOrigin::Harness
            },
            name: category.name,
            tokens: category.tokens,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_categories_that_fill_the_window_are_read() {
        let reply = json!({"categories": [
            {"id": "system_prompt", "name": "System prompt", "tokens": 3038, "kind": "used"},
            {"id": "skills", "name": "Skills", "tokens": 0, "kind": "used"},
            {"id": "mcp_tools_deferred", "name": "MCP tools (deferred)", "tokens": 33724, "kind": "deferred"},
            {"id": "messages", "name": "Messages", "tokens": 7863, "kind": "used"},
            {"id": "free_space", "name": "Free space", "tokens": 925_188, "kind": "free"},
        ], "totalTokens": 10901});
        assert_eq!(
            claude_context_sources(&reply),
            [
                ContextSource {
                    name: "System prompt".to_owned(),
                    tokens: 3038,
                    origin: ContextOrigin::Harness,
                },
                ContextSource {
                    name: "Messages".to_owned(),
                    tokens: 7863,
                    origin: ContextOrigin::Conversation,
                },
            ]
        );
        assert_eq!(claude_context_sources(&json!({"error": "unknown"})), []);
    }
}
