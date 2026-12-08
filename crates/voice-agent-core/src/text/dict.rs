/// A dictionary entry: the canonical term and how speech recognition spells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub term: String,
    pub variants: Vec<String>,
}
