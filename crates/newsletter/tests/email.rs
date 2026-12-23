//! The confirmation email.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use newsletter::sql::{self, ConfirmPolicy, SubscribeDecision};
use newsletter::{
    Branding, ConfirmToken, Confirmation, ENGLISH, Error, NewsletterKeys, Subscription, Texts,
    confirmation_email,
};

const PAGE: &str = "https://example.com/newsletter/confirm";

fn token() -> ConfirmToken {
    let keys = NewsletterKeys::new(&[7; 32]).unwrap();
    let sub = Subscription::new("news", "ana@example.com", None, "footer").unwrap();
    match sql::subscribe(&keys, &sub, 1_766_000_000)
        .unwrap()
        .decide(Ok(1))
    {
        SubscribeDecision::SendConfirmation(token) => token,
        _ => panic!("one stored row gives the token"),
    }
}

fn input<'a>(token: &'a ConfirmToken, texts: &'a Texts<'a>) -> Confirmation<'a> {
    Confirmation {
        brand: Branding {
            name: "Umuzika <News>",
            accent: "0a7cff",
        },
        origin: "https://example.com",
        page_url: PAGE,
        token,
        policy: ConfirmPolicy::DEFAULT,
        texts,
    }
}

#[test]
fn the_english_email_has_the_brand_the_link_and_the_ignore_sentence() {
    let token = token();
    let email = confirmation_email(&input(&token, &ENGLISH)).unwrap();
    let link = format!("{PAGE}?t={}", token.as_hex());
    assert_eq!(email.subject, "Confirm your subscription to Umuzika <News>");
    for needed in [
        link.as_str(),
        "Umuzika <News>",
        "If you did not ask for this, ignore this email.",
        "This link works for 7 days.",
    ] {
        assert!(email.text.contains(needed), "{needed}");
    }
    assert!(email.html.contains(&format!("href=\"{link}\"")));
    assert!(email.html.contains("Umuzika &lt;News&gt;"));
    assert!(!email.html.contains("<News>"));
    assert!(email.html.contains("<html lang=\"en\">"));
    assert!(
        email
            .html
            .contains("If you did not ask for this, ignore this email.")
    );
    // No unsubscribe link: the only link is the confirm link, twice.
    let hrefs: Vec<&str> = email.html.split("href=\"").skip(1).collect();
    assert_eq!(hrefs.len(), 2);
    assert!(
        hrefs
            .iter()
            .all(|rest| rest.starts_with(&format!("{link}\"")))
    );
    assert_eq!(email.text.matches("https://").count(), 1);
    for part in [&email.text, &email.html] {
        assert!(!part.contains("<script") && !part.contains("<img"));
    }
}

#[test]
fn the_email_says_what_the_person_agrees_to() {
    let token = token();
    let email = confirmation_email(&input(&token, &ENGLISH)).unwrap();
    let sentence = "If you confirm, you agree to get the newsletter of Umuzika <News> by email, \
                    and you can unsubscribe at any time with the link in each newsletter.";
    assert!(email.text.contains(sentence), "{}", email.text);
    assert!(
        email
            .html
            .contains("you agree to get the newsletter of Umuzika &lt;News&gt; by email")
    );
}

#[test]
fn the_validity_follows_the_policy() {
    let token = token();
    let mut confirmation = input(&token, &ENGLISH);
    confirmation.policy = ConfirmPolicy::new(14).unwrap();
    let email = confirmation_email(&confirmation).unwrap();
    assert!(email.text.contains("This link works for 14 days."));
    assert!(matches!(ConfirmPolicy::new(1), Err(Error::InvalidPolicy)));
    assert!(matches!(ConfirmPolicy::new(31), Err(Error::InvalidPolicy)));
}

#[test]
fn the_app_can_give_texts_in_another_language() {
    const FRENCH: Texts<'static> = Texts {
        lang: "fr",
        subject: "Confirmez votre abonnement à {brand}",
        intro: "Quelqu’un a demandé l’abonnement de cette adresse à {brand}.",
        agreement: "En confirmant, vous acceptez de recevoir la lettre de {brand}.",
        button: "Confirmer",
        fallback: "Si le bouton ne marche pas, copiez ce lien :",
        validity: "Ce lien marche {days} jours.",
        ignore: "Si vous n’avez rien demandé, ignorez cet e-mail.",
    };
    let token = token();
    let email = confirmation_email(&input(&token, &FRENCH)).unwrap();
    assert_eq!(email.subject, "Confirmez votre abonnement à Umuzika <News>");
    assert!(email.html.contains("<html lang=\"fr\">"));
    assert!(email.text.contains("Ce lien marche 7 jours."));
    assert!(
        email
            .text
            .contains("vous acceptez de recevoir la lettre de Umuzika <News>.")
    );
    assert!(email.html.contains(">Confirmer</a>"));
}

#[test]
fn a_bad_text_brand_or_url_is_refused() {
    let token = token();
    let bad_texts = [
        Texts {
            lang: "",
            ..ENGLISH
        },
        Texts {
            lang: "en\"x",
            ..ENGLISH
        },
        Texts {
            subject: " ",
            ..ENGLISH
        },
        Texts {
            intro: "Line\nbreak",
            ..ENGLISH
        },
        Texts {
            ignore: "\u{202E}x",
            ..ENGLISH
        },
        Texts {
            agreement: "",
            ..ENGLISH
        },
        Texts {
            agreement: "One\ntwo",
            ..ENGLISH
        },
    ];
    for texts in &bad_texts {
        assert!(matches!(
            confirmation_email(&input(&token, texts)),
            Err(Error::InvalidEmailInput)
        ));
    }
    let long = "a".repeat(601);
    let texts = Texts {
        button: &long,
        ..ENGLISH
    };
    assert!(confirmation_email(&input(&token, &texts)).is_err());
    let check = |change: &dyn Fn(&mut Confirmation<'_>)| {
        let mut confirmation = input(&token, &ENGLISH);
        change(&mut confirmation);
        matches!(
            confirmation_email(&confirmation),
            Err(Error::InvalidEmailInput)
        )
    };
    assert!(check(
        &|c| c.page_url = "https://other.example/newsletter/confirm"
    ));
    assert!(check(
        &|c| c.page_url = "http://example.com/newsletter/confirm"
    ));
    assert!(check(&|c| c.page_url = "https://example.com/confirm?x=1"));
    assert!(check(&|c| c.origin = "https://example.com/path"));
    assert!(check(&|c| c.origin = "http://example.com"));
    assert!(check(&|c| c.brand.name = " "));
    assert!(check(&|c| c.brand.name = "Brand\u{200B}"));
    assert!(check(&|c| c.brand.accent = "#0a7cf"));
    assert!(check(&|c| c.brand.accent = "0a7cfg"));
    assert!(!check(&|c| c.origin = "https://example.com/"));
}

#[test]
fn the_email_fits_the_message_limit_of_mail_delivery() {
    let token = token();
    let email = confirmation_email(&input(&token, &ENGLISH)).unwrap();
    let message = mail_delivery::Message::new(
        "newsletter-confirm",
        "ana@example.com",
        email.subject,
        email.text,
        Some(email.html),
    );
    assert!(message.is_ok());
}
