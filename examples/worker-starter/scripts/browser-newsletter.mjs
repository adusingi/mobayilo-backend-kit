// The newsletter in Chromium: subscribe, confirm and unsubscribe, once with
// JavaScript and the mouse (with the layout of each page at 320, 390 and 1440 pixels),
// once with JavaScript off and the keyboard only. browser.mjs imports it and gives
// its helpers; browser.sh sets MASTER_KEY (for the unsubscribe link that an app puts
// in each newsletter email), D1_STATE (the local D1 of the Worker) and SCREENS.
import { createHmac, hkdfSync } from "node:crypto";
import { execFileSync } from "node:child_process";
import { layout } from "./browser-layout.mjs";

const ANSWER = "If this address is not on the list yet, we sent a link to confirm it.";

// The unsubscribe link of subscriber `id` of the list `news`, made with the
// derivation of the crate (`NewsletterKeys::unsubscribe_url`).
function unsubscribeUrl(origin, id) {
  const key = Buffer.from(hkdfSync("sha256", Buffer.from(process.env.MASTER_KEY, "hex"),
    "newsletter.v1", "newsletter-unsubscribe-link", 32));
  const length = Buffer.alloc(8);
  length.writeBigUInt64BE(4n);
  const number = Buffer.alloc(8);
  number.writeBigUInt64BE(BigInt(id));
  const data = Buffer.concat([Buffer.from("newsletter/unsubscribe/v1\0"), length, Buffer.from("news"), number]);
  return `${origin}/newsletter/unsubscribe?t=${id}.${createHmac("sha256", key).update(data).digest("hex")}`;
}

// The values of the first row of one query on the local D1 of the running Worker,
// joined by spaces. The table is keyed by the inbox (`mailbox`).
function row(sql) {
  const out = execFileSync("npx", ["wrangler", "d1", "execute", "DB", "--local", "--persist-to",
    process.env.D1_STATE, "--json", "--command", sql], { env: { ...process.env, CI: "true" } });
  const rows = JSON.parse(out.toString())[0].results;
  return rows.length ? Object.values(rows[0]).join(" ") : "";
}
const stateOf = (mailbox) => row(`SELECT state FROM newsletter_subscribers WHERE mailbox = '${mailbox}'`);
const idOf = (mailbox) => row(`SELECT id FROM newsletter_subscribers WHERE mailbox = '${mailbox}'`);

// The confirm link of the newest mail to `to`.
async function confirmLink(h, to) {
  return (await h.mailText(to)).match(/(https:\/\/\S+\/newsletter\/confirm\?t=[0-9a-f]{64})/)?.[1];
}

async function withScript(browser, h, origin) {
  const address = "browser.news@example.com";
  const { context, page, origins } = await h.profile(browser, "198.18.201.1");
  await page.goto(`${origin}/`); // the start page and the contact page: the same layout rules
  await layout(page, h, "sign-in");
  await page.goto(`${origin}/contact`);
  await layout(page, h, "contact-form");
  await page.goto(`${origin}/newsletter`);
  await layout(page, h, "newsletter-form");
  h.check("newsletter: the box is not checked", false, await page.isChecked("#newsletter-consent"));
  await page.click("#newsletter-consent");
  h.check("newsletter: the browser itself asks for the box", false,
    await page.locator("#newsletter-consent").evaluate((box) => { box.checked = false; return box.checkValidity(); }));
  // A name that an email cannot show passes the browser and comes back from the Worker.
  await page.fill("#newsletter-name", "Browser \u202eReader");
  await page.fill("#newsletter-email", address);
  await page.waitForTimeout(3_100);
  await page.click("label[for=newsletter-consent]");
  h.check("newsletter: a click on the label checks the box", true, await page.isChecked("#newsletter-consent"));
  h.check("newsletter: a bad name comes back", "422", await h.submit(page, "button[type=submit]"));
  h.check("newsletter: the page says why", true,
    (await page.content()).includes("Your name has a character that an email cannot show."));
  h.check("newsletter: the box stays checked", true, await page.isChecked("#newsletter-consent"));
  await layout(page, h, "newsletter-error");
  h.check("newsletter: the email stays", address, await page.inputValue("#newsletter-email"));
  await page.fill("#newsletter-name", "Browser Reader");
  await page.waitForTimeout(3_100);
  h.check("newsletter: subscribe POST", "200", await h.submit(page, "button[type=submit]"));
  h.check("newsletter: the one answer", true, (await page.content()).includes(ANSWER));
  h.check("newsletter: each POST carries the origin", `${origin} ${origin}`, origins.join(" "));
  await layout(page, h, "newsletter-answer");

  // The link opens in another profile, as from a phone's mail app.
  const link = await confirmLink(h, address);
  const other = await h.profile(browser, "198.18.201.2");
  const opened = await other.page.goto(link);
  h.check("confirm page Referrer-Policy", "strict-origin", opened.headers()["referrer-policy"]);
  h.check("confirm page X-Robots-Tag", "noindex", opened.headers()["x-robots-tag"]);
  h.check("confirm page: the name field has the typed name", "Browser Reader",
    await other.page.inputValue("#newsletter_confirm-name"));
  h.check("opening the confirm page changes nothing", "pending", stateOf(address));
  await layout(other.page, h, "confirm-page");
  await other.page.fill("#newsletter_confirm-name", "Browser Owner");
  h.check("confirm POST at once", "200", await h.submit(other.page, "button[type=submit]"));
  h.check("confirm: the text", true, (await other.page.content()).includes("You are on the list."));
  h.check("confirm POST carries the origin (strict-origin)", origin, other.origins.join(" "));
  h.check("the row: confirmed, with the changed name", "confirmed Browser Owner",
    row(`SELECT state, name FROM newsletter_subscribers WHERE mailbox = '${address}'`));
  await layout(other.page, h, "confirm-answer");

  const unsubscribe = await other.page.goto(unsubscribeUrl(origin, idOf(address)));
  h.check("unsubscribe page Referrer-Policy", "strict-origin", unsubscribe.headers()["referrer-policy"]);
  await layout(other.page, h, "unsubscribe-page");
  h.check("unsubscribe by the mouse: 200, no redirect", "200", await h.submit(other.page, "button[type=submit]"));
  h.check("the row is unsubscribed", "unsubscribed", stateOf(address));
  await layout(other.page, h, "unsubscribe-answer");
  await context.close();
  await other.context.close();
}

async function keyboardOnly(browser, h, origin) {
  const address = "keyboard.news@example.com";
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    javaScriptEnabled: false,
    extraHTTPHeaders: { "CF-Connecting-IP": "198.18.201.3" },
  });
  const page = await context.newPage();
  await page.goto(`${origin}/newsletter`);
  h.check("newsletter: Tab reaches each field once and never the trap",
    "newsletter-name newsletter-email newsletter-consent Subscribe",
    (await h.tabOrder(page, "Subscribe")).join(" "));
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.type("Keyboard Reader");
  await page.keyboard.press("Tab");
  await page.keyboard.type(address);
  await page.keyboard.press("Tab");
  await page.keyboard.press("Space");
  h.check("newsletter: Space checks the box", true, await page.isChecked("#newsletter-consent"));
  await page.keyboard.press("Tab");
  await page.waitForTimeout(3_100);
  h.check("newsletter: Enter subscribes", 200, (await h.pressEnter(page)).status());
  h.check("newsletter: the one answer, without a script", true, (await page.content()).includes(ANSWER));

  await page.goto(await confirmLink(h, address));
  h.check("confirm page: Tab reaches the name, then the button",
    "newsletter_confirm-name Confirm my subscription",
    (await h.tabOrder(page, "Confirm my subscription")).join(" "));
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.type("Keyboard Owner");
  await page.keyboard.press("Tab");
  h.check("confirm by the keyboard", 200, (await h.pressEnter(page)).status());
  h.check("confirm by the keyboard: the text", true, (await page.content()).includes("You are on the list."));
  h.check("confirm by the keyboard: the typed name", "confirmed Keyboard Owner",
    row(`SELECT state, name FROM newsletter_subscribers WHERE mailbox = '${address}'`));

  const opened = await page.goto(unsubscribeUrl(origin, idOf(address)));
  h.check("unsubscribe page X-Robots-Tag", "noindex", opened.headers()["x-robots-tag"]);
  h.check("opening the unsubscribe page changes nothing", "confirmed", stateOf(address));
  h.check("unsubscribe page: Tab reaches the button", "Unsubscribe", (await h.tabOrder(page, "Unsubscribe")).pop());
  const answer = await h.pressEnter(page);
  h.check("unsubscribe by the keyboard: 200, no redirect", "200 none",
    `${answer.status()} ${answer.headers()["location"] ?? "none"}`);
  h.check("unsubscribe: the text", true, (await page.content()).includes("You are unsubscribed."));
  h.check("the row is unsubscribed", "unsubscribed", stateOf(address));
  await context.close();
}

// Runs both paths. `h` holds the helpers of browser.mjs.
export async function newsletter(browser, h, origin) {
  await withScript(browser, h, origin);
  await keyboardOnly(browser, h, origin);
}
