//! A small neutral registry: a catalog of items. Four public `GET` tools
//! (one with a path parameter) and two token tools with a JSON body. The
//! backend is made for each request; its page cap depends on the caller.

use std::cell::RefCell;

use agent_surface::{
    Access, Effects, Link, Method, Param, ParamKind, Paths, Registry, Rest, RestOutput, Service,
    TokenHelp, Tool, ToolDef, ToolError,
};

use super::types::{
    GetInput, Item, ItemPage, ListInput, NoInput, RenameInput, Saved, SearchInput, TagList,
};

/// The product's backend: one method per tool.
pub trait Catalog {
    /// The largest page for this caller.
    fn cap(&self) -> u32;
    /// Every item.
    fn items(&self) -> Vec<Item>;
    /// Add or change an item.
    fn put(&self, item: Item) -> bool;
}

/// A catalog in memory.
pub struct Memory {
    /// The page cap of this request's caller.
    pub cap: u32,
    /// The items.
    pub items: RefCell<Vec<Item>>,
}

impl Memory {
    /// Three items, and this page cap.
    pub fn new(cap: u32) -> Self {
        let item = |id, slug: &str, title: &str| Item {
            id,
            slug: slug.into(),
            title: title.into(),
            tags: vec!["tools".into()],
        };
        Self {
            cap,
            items: RefCell::new(vec![
                item(1, "hammer", "Hammer"),
                item(2, "saw", "Saw"),
                item(3, "drill", "Drill"),
            ]),
        }
    }
}

impl Catalog for Memory {
    fn cap(&self) -> u32 {
        self.cap
    }
    fn items(&self) -> Vec<Item> {
        self.items.borrow().clone()
    }
    fn put(&self, item: Item) -> bool {
        let mut items = self.items.borrow_mut();
        let created = !items.iter().any(|i| i.id == item.id);
        items.retain(|i| i.id != item.id);
        items.push(item);
        created
    }
}

type B = dyn Catalog;

const LIMIT: Param = Param {
    name: "limit",
    description: "Page size, 1 to 50.",
    required: false,
    kind: ParamKind::Integer,
    example: "2",
};
const TAG: Param = Param {
    name: "tag",
    description: "Only items with this tag.",
    required: false,
    kind: ParamKind::Text,
    example: "tools",
};
const Q: Param = Param {
    name: "q",
    description: "Text to find in titles.",
    required: true,
    kind: ParamKind::Text,
    example: "saw",
};
const REF: Param = Param {
    name: "id",
    description: "A numeric id or a slug.",
    required: true,
    kind: ParamKind::IdOrSlug,
    example: "1",
};
const ID: Param = Param {
    name: "id",
    description: "The numeric id.",
    required: true,
    kind: ParamKind::Integer,
    example: "1",
};

fn page(backend: &B, items: Vec<Item>, limit: Option<u32>) -> ItemPage {
    let limit = limit.unwrap_or(10).min(backend.cap());
    ItemPage {
        items: items.into_iter().take(limit as usize).collect(),
        limit,
    }
}

macro_rules! tool {
    ($ty:ident, $name:literal, $title:literal, $access:ident, $effects:expr, $rest:expr, $example:literal,
     $input:ty => $output:ty, |$b:ident, $i:ident| $body:expr) => {
        #[doc = concat!("`", $name, "`.")]
        pub struct $ty;
        impl Tool<B> for $ty {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $title;
            const DESCRIPTION: &'static str = concat!(
                $title,
                " in the catalog. Used by the tests of agent-surface."
            );
            const ACCESS: Access = Access::$access;
            const REST: Rest = $rest;
            const EFFECTS: Effects = $effects;
            const TAGS: &'static [&'static str] = &["catalog"];
            const EXAMPLE: &'static str = $example;
            type Input = $input;
            type Output = $output;
            async fn call($b: &B, $i: $input) -> Result<$output, ToolError> {
                $body
            }
        }
    };
}

tool!(ListItems, "list_items", "List items", Public, Effects::READ,
Rest::get("/api/v1/items", &[], &[LIMIT, TAG]), r#"{"limit":2,"tag":"tools"}"#,
ListInput => ItemPage, |b, i| {
    let items = b.items().into_iter().filter(|x| i.tag.as_ref().is_none_or(|t| x.tags.contains(t))).collect();
    Ok(page(b, items, i.limit))
});
tool!(SearchItems, "search_items", "Search items", Public, Effects::READ,
Rest::get("/api/v1/search", &[], &[Q]), r#"{"q":"saw"}"#,
SearchInput => ItemPage, |b, i| {
    let q = i.q.to_lowercase();
    Ok(page(b, b.items().into_iter().filter(|x| x.title.to_lowercase().contains(&q)).collect(), None))
});
tool!(GetItem, "get_item", "Get an item", Public, Effects::READ,
Rest::get("/api/v1/items/{id}", &[REF], &[]), r#"{"id":1}"#,
GetInput => Item, |b, i| {
    b.items().into_iter().find(|x| Some(x.id) == i.id || Some(&x.slug) == i.slug.as_ref())
        .ok_or_else(|| ToolError::not_found("No such item"))
});
tool!(ListTags, "list_tags", "List tags", Public, Effects::READ,
Rest::get("/api/v1/tags", &[], &[]), "{}",
NoInput => TagList, |b, _i| {
    let mut tags: Vec<String> = b.items().into_iter().flat_map(|x| x.tags).collect();
    tags.sort();
    tags.dedup();
    Ok(TagList { tags })
});
tool!(SaveItem, "save_item", "Save an item", Token, Effects::WRITE,
Rest { output: RestOutput::JsonCreated, ..Rest::body(Method::Post, "/api/v1/items", &[]) },
r#"{"id":9,"slug":"plane","title":"Plane","tags":["tools"]}"#,
Item => Saved, |b, i| {
    let created = b.put(i.clone());
    Ok(Saved { created, item: i })
});
tool!(RenameItem, "rename_item", "Rename an item", Token, Effects::WRITE,
Rest::body(Method::Patch, "/api/v1/items/{id}", &[ID]), r#"{"id":1,"title":"Big hammer"}"#,
RenameInput => Item, |b, i| {
    let mut item = b.items().into_iter().find(|x| x.id == i.id).ok_or_else(|| ToolError::not_found("No such item"))?;
    item.title = i.title;
    b.put(item.clone());
    Ok(item)
});

/// The tools, reads first.
pub static TOOLS: [ToolDef<B>; 6] = [
    ToolDef::of::<ListItems>(),
    ToolDef::of::<SearchItems>(),
    ToolDef::of::<GetItem>(),
    ToolDef::of::<ListTags>(),
    ToolDef::of::<SaveItem>(),
    ToolDef::of::<RenameItem>(),
];

/// The registry.
pub static REGISTRY: Registry<B> = Registry::new(
    Service {
        name: "catalog",
        title: "Catalog",
        version: "1.0.0",
        summary: "A catalog of items for agents.",
        instructions: "The catalog lists items. list_items, search_items, get_item and list_tags are public; save_item and rename_item need a token.",
        provider: Some(Link {
            title: "Example",
            url: "https://example.com",
        }),
        links: &[Link {
            title: "Guide",
            url: "https://example.com/guide",
        }],
        token: TokenHelp {
            how: "Make one at /tokens.",
            variable: "CATALOG_TOKEN",
            challenge: "Bearer realm=\"catalog\"",
        },
        paths: Paths::DEFAULT,
    },
    &TOOLS,
);
