//! The inputs and outputs of the neutral registry.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// The numeric id.
    pub id: u64,
    /// The slug, for URLs.
    pub slug: String,
    /// The title.
    pub title: String,
    /// The tags.
    pub tags: Vec<String>,
}

/// A page of items.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ItemPage {
    /// The items on this page.
    pub items: Vec<Item>,
    /// The page size that was used (the caller's cap at most).
    pub limit: u32,
}

/// Input of `list_items`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Page size, 1 to 50.
    #[serde(default)]
    #[schemars(range(min = 1, max = 50))]
    pub limit: Option<u32>,
    /// Only items with this tag.
    #[serde(default)]
    pub tag: Option<String>,
}

/// Input of `search_items`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    /// Text to find in titles.
    #[schemars(length(min = 1, max = 100))]
    pub q: String,
}

/// Input of `get_item`: an id or a slug.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// The numeric id.
    #[serde(default)]
    pub id: Option<u64>,
    /// The slug.
    #[serde(default)]
    pub slug: Option<String>,
}

/// No input.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoInput {}

/// The tags in use.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TagList {
    /// Every tag, sorted.
    pub tags: Vec<String>,
}

/// The result of `save_item`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Saved {
    /// True when the item is new.
    pub created: bool,
    /// The item as stored.
    pub item: Item,
}

/// Input of `rename_item`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameInput {
    /// The numeric id (from the path).
    pub id: u64,
    /// The new title.
    pub title: String,
}
