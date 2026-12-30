use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::model::{RawTool, ToolCost};
use crate::token::Tokenizer;

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0100_0000_01b3;

pub fn measure_tools(tools: &[RawTool], tokenizer: &Tokenizer) -> Vec<ToolCost> {
    tools
        .iter()
        .map(|tool| measure_tool(tool, tokenizer))
        .collect()
}

pub fn measure_tool(tool: &RawTool, tokenizer: &Tokenizer) -> ToolCost {
    let mut name_tokens = tokenizer.count(&tool.name);
    if let Some(title) = tool.title.as_deref() {
        name_tokens += tokenizer.count(title);
    }

    let description_tokens = tool
        .description
        .as_deref()
        .map(|d| tokenizer.count(d))
        .unwrap_or(0);

    let mut schema_tokens = 0usize;
    for value in [&tool.input_schema, &tool.output_schema, &tool.annotations]
        .into_iter()
        .flatten()
    {
        let canonical = canonicalize_json(value);
        let compact = serde_json::to_string(&canonical).unwrap_or_default();
        schema_tokens += tokenizer.count(&compact);
    }

    let content_hash = Some(compute_tool_hash(tool));

    ToolCost {
        name: tool.name.clone(),
        total_tokens: name_tokens + description_tokens + schema_tokens,
        name_tokens,
        description_tokens,
        schema_tokens,
        content_hash,
    }
}

/// Computes a pure-Rust deterministic 64-bit FNV-1a hash over the canonicalized
/// tool definition so reworded descriptions or schemas with identical token
/// counts are still detected during `diff`.
pub fn compute_tool_hash(tool: &RawTool) -> String {
    let canonical = canonicalize_json(&json!({
        "name": tool.name,
        "title": tool.title,
        "description": tool.description,
        "inputSchema": tool.input_schema,
        "outputSchema": tool.output_schema,
        "annotations": tool.annotations,
    }));
    let bytes = serde_json::to_vec(&canonical).unwrap_or_default();
    let hash = fnv1a_64(&bytes);
    format!("{hash:016x}")
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

/// Recursively sorts JSON object keys so token measurements and content hashes
/// are deterministic regardless of the key order emitted by an MCP server.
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
            title: None,
            description: Some("Search GitHub issues by query".to_string()),
            input_schema: Some(
                json!({ "type": "object", "properties": { "q": { "type": "string" } } }),
            ),
            output_schema: None,
            annotations: None,
        };
        let cost = measure_tool(&tool, &Tokenizer::Approx);
        assert_eq!(
            cost.total_tokens,
            cost.name_tokens + cost.description_tokens + cost.schema_tokens
        );
        assert!(cost.total_tokens > 0);
        assert!(cost.content_hash.as_ref().is_some_and(|h| h.len() == 16));
    }

    #[test]
    fn measures_optional_title_output_schema_and_annotations() {
        let base = RawTool {
            name: "fetch".to_string(),
            title: None,
            description: Some("Fetch item".to_string()),
            input_schema: Some(json!({ "type": "object" })),
            output_schema: None,
            annotations: None,
        };
        let rich = RawTool {
            name: "fetch".to_string(),
            title: Some("Fetch Item".to_string()),
            description: Some("Fetch item".to_string()),
            input_schema: Some(json!({ "type": "object" })),
            output_schema: Some(
                json!({ "type": "object", "properties": { "ok": { "type": "boolean" } } }),
            ),
            annotations: Some(json!({ "readOnlyHint": true })),
        };

        let base_cost = measure_tool(&base, &Tokenizer::Approx);
        let rich_cost = measure_tool(&rich, &Tokenizer::Approx);
        assert!(rich_cost.name_tokens > base_cost.name_tokens);
        assert!(rich_cost.schema_tokens > base_cost.schema_tokens);
        assert!(rich_cost.total_tokens > base_cost.total_tokens);
        assert_ne!(rich_cost.content_hash, base_cost.content_hash);
    }

    #[test]
    fn content_hash_is_stable_across_key_order_and_detects_rewording() {
        let a = RawTool {
            name: "calc".to_string(),
            title: None,
            description: Some("Add two numbers".to_string()),
            input_schema: Some(json!({ "b": 2, "a": 1 })),
            output_schema: None,
            annotations: None,
        };
        let b = RawTool {
            name: "calc".to_string(),
            title: None,
            description: Some("Add two numbers".to_string()),
            input_schema: Some(json!({ "a": 1, "b": 2 })),
            output_schema: None,
            annotations: None,
        };
        let c = RawTool {
            name: "calc".to_string(),
            title: None,
            description: Some("Sum two numbers".to_string()),
            input_schema: Some(json!({ "a": 1, "b": 2 })),
            output_schema: None,
            annotations: None,
        };

        assert_eq!(compute_tool_hash(&a), compute_tool_hash(&b));
        assert_ne!(compute_tool_hash(&a), compute_tool_hash(&c));
    }
}
