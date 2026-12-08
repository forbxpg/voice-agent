//! A dictionary entry: the canonical term and how speech recognition spells it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// How the term must be written, e.g. «Kubernetes».
    pub term: String,
    /// What recognition produces instead, e.g. «кубернетис».
    pub variants: Vec<String>,
}
