//! `passwordless-email` has its own copy of the rule for display text (for
//! the brand name, which is also in the subject); it cannot depend on this
//! crate. This test keeps the two equal for every Unicode character.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use passwordless_email::{Branding, LinkOnly};

/// Whether `passwordless-email` accepts `name` as a brand name.
fn brand_ok(name: &str) -> bool {
    passwordless_email::render_link_only(LinkOnly {
        brand: Branding {
            name,
            accent: "123456",
        },
        origin: "https://example.com",
        url: "https://example.com/sign-in/link?id=1&token=2",
        expires_seconds: 600,
    })
    .is_ok()
}

#[test]
fn the_brand_rule_of_passwordless_email_is_the_display_rule() {
    let mut differ = Vec::new();
    for c in (0..=0x10_FFFF).filter_map(char::from_u32) {
        let text = format!("A{c}B");
        if mail_delivery::is_display_text(&text) != brand_ok(&text) {
            differ.push(format!("U+{:04X}", u32::from(c)));
        }
    }
    assert!(differ.is_empty(), "{differ:?}");
}
