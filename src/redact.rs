use std::collections::BTreeMap;

/// Scrubs any secret environment variable values from error strings so
/// credentials are never printed in terminal or JSON output.
pub fn scrub_secrets(input: &str, env: &BTreeMap<String, String>) -> String {
    let mut out = input.to_string();
    for val in env.values() {
        let trimmed = val.trim();
        if trimmed.len() >= 4 && out.contains(trimmed) {
            out = out.replace(trimmed, "[REDACTED]");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secret_values() {
        let mut env = BTreeMap::new();
        env.insert("API_KEY".to_string(), "sk_test_123456".to_string());
        let scrubbed = scrub_secrets("failed with key sk_test_123456", &env);
        assert_eq!(scrubbed, "failed with key [REDACTED]");
    }
}
