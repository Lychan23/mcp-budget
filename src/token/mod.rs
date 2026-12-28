use anyhow::Result;
use tiktoken_rs::{cl100k_base, o200k_base, CoreBPE};

pub mod measure;
pub use measure::measure_tools;

pub enum Tokenizer {
    Cl100k(CoreBPE),
    O200k(CoreBPE),
    Approx,
}

impl Tokenizer {
    pub fn from_name(name: &str) -> Result<Self> {
        match name {
            "cl100k_base" | "cl100k" => Ok(Self::Cl100k(cl100k_base()?)),
            "o200k_base" | "o200k" => Ok(Self::O200k(o200k_base()?)),
            "approx" => Ok(Self::Approx),
            other => anyhow::bail!(
                "unsupported tokenizer `{other}` (use cl100k_base, o200k_base, or approx)"
            ),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Cl100k(_) => "cl100k_base",
            Self::O200k(_) => "o200k_base",
            Self::Approx => "approx",
        }
    }

    pub fn count(&self, text: &str) -> usize {
        if text.is_empty() {
            return 0;
        }
        match self {
            Self::Cl100k(bpe) | Self::O200k(bpe) => bpe.encode_with_special_tokens(text).len(),
            Self::Approx => text.chars().count().div_ceil(4),
        }
    }
}
