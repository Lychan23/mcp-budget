use std::collections::BTreeMap;

/// Scrubs any secret environment variable values from error strings so
/// credentials are never printed in terminal, Markdown, or JSON output.
pub fn scrub_secrets(input: &str, env: &BTreeMap<String, String>) -> String {
    let mut secrets: Vec<&str> = env
        .values()
        .map(|val| val.trim())
        .filter(|trimmed| trimmed.len() >= 4)
        .collect();
    // Redact longest secrets first so shorter substrings cannot leave fragments.
    secrets.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    secrets.dedup();

    let mut out = input.to_string();
    for secret in secrets {
        if out.contains(secret) {
            out = out.replace(secret, "[REDACTED]");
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

    #[test]
    fn redacts_longest_secret_first() {
        let mut env = BTreeMap::new();
        env.insert("SHORT".to_string(), "secret".to_string());
        env.insert("LONG".to_string(), "secret_token_9999".to_string());
        let scrubbed = scrub_secrets("auth=secret_token_9999 fallback=secret", &env);
        assert_eq!(scrubbed, "auth=[REDACTED] fallback=[REDACTED]");
    }

    #[test]
    fn ignores_short_values_and_trims_whitespace() {
        let mut env = BTreeMap::new();
        env.insert("TINY".to_string(), "abc".to_string());
        env.insert("PADDED".to_string(), "  tok_1234  ".to_string());
        let scrubbed = scrub_secrets("abc and tok_1234", &env);
        assert_eq!(scrubbed, "abc and [REDACTED]");
    }
}
