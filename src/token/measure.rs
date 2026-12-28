use std::collections::BTreeMap;

use serde_json::Value;

use crate::model::{RawTool, ToolCost};
use crate::token::Tokenizer;

pub fn measure_tools(tools: &[RawTool], tokenizer: &Tokenizer) -> Vec<ToolCost> {
    tools
        .iter()
        .map(|tool| measure_tool(tool, tokenizer))
        .collect()
}

pub fn measure_tool(tool: &RawTool, tokenizer: &Tokenizer) -> ToolCost {
    let name_tokens = tokenizer.count(&tool.name);
    let description_tokens = tool
        .description
        .as_deref()
        .map(|d| tokenizer.count(d))
        .unwrap_or(0);
    let schema_tokens = tool
        .input_schema
        .as_ref()
        .map(|schema| {
            let canonical = canonicalize_json(schema);
            let compact = serde_json::to_string(&canonical).unwrap_or_default();
            tokenizer.count(&compact)
        })
        .unwrap_or(0);

    ToolCost {
        name: tool.name.clone(),
        total_tokens: name_tokens + description_tokens + schema_tokens,
        name_tokens,
        description_tokens,
        schema_tokens,
    }
}

/// Recursively sorts JSON object keys so token measurements are deterministic
/// regardless of the key order emitted by an MCP server.
pub fn canonicalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k.clone(), canonicalize_json(v));
            }
            let mut out = serde_json::Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonicalization_is_order_independent() {
        let a = json!({ "z": 1, "a": { "d": 2, "c": 3 } });
        let b = json!({ "a": { "c": 3, "d": 2 }, "z": 1 });
        let sa = serde_json::to_string(&canonicalize_json(&a)).unwrap();
        let sb = serde_json::to_string(&canonicalize_json(&b)).unwrap();
        assert_eq!(sa, sb);
    }

    #[test]
    fn counts_tool_components() {
        let tool = RawTool {
            name: "search_issues".to_string(),
            description: Some("Search GitHub issues by query".to_string()),
            input_schema: Some(json!({ "type": "object", "properties": { "q": { "type": "string" } } })),
        };
        let cost = measure_tool(&tool, &Tokenizer::Approx);
        assert_eq!(
            cost.total_tokens,
            cost.name_tokens + cost.description_tokens + cost.schema_tokens
        );
        assert!(cost.total_tokens > 0);
    }
}
