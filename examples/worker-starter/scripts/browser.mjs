// The code flow, the link flow, the contact form and the newsletter of the Worker
// in Chromium (Playwright); the contact form and the newsletter also with
// JavaScript off and the keyboard only (scripts/browser-newsletter.mjs).
// Run by scripts/browser.sh, which starts the Worker and Mailpit and sets
// ORIGIN, MAILPIT, MASTER_KEY and D1_STATE. Each check prints one line; the first
// failure stops.
import { chromium } from "playwright";
import { newsletter } from "./browser-newsletter.mjs";

const origin = process.env.ORIGIN;
const mailpit = process.env.MAILPIT;
let passed = 0;

function check(name, expected, actual) {
  if (expected !== actual) {
    throw new Error(`FAIL ${name}: expected '${expected}', got '${actual}'`);
  }
  passed += 1;
  console.log(`ok   ${name}`);
}

// The text of the newest mail to `to`, after it arrived.
async function mailText(to) {
  for (let tries = 0; tries < 50; tries += 1) {
    const search = await fetch(`${mailpit}/api/v1/search?query=to:${to}`);
    const found = await search.json();
    if (found.messages?.length) {
      const message = await fetch(`${mailpit}/api/v1/message/${found.messages[0].ID}`);
      return (await message.json()).Text;
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error(`no mail to ${to}`);
}

// A new browser profile that records the `Origin` header of every POST. Each
// contact test has its own client address: the form allows 5 posts a minute.
async function profile(browser, address = "198.18.200.1") {
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    extraHTTPHeaders: { "CF-Connecting-IP": address },
  });
  const page = await context.newPage();
  const origins = [];
  page.on("request", (request) => {
    if (request.method() === "POST") origins.push(request.headers()["origin"]);
  });
  return { context, page, origins };
}

// Clicks `button` and gives the status and `Location` of the form POST.
async function submit(page, button) {
  const [response] = await Promise.all([
    page.waitForResponse((response) => response.request().method() === "POST"),
    page.click(button),
  ]);
  await page.waitForLoadState();
  return `${response.status()} ${response.headers()["location"] ?? ""}`.trim();
}

// Asks for a sign-in email on the start page.
async function ask(page, address) {
  const start = await page.goto(`${origin}/`);
  check("start page Referrer-Policy", "strict-origin", start.headers()["referrer-policy"]);
  await page.fill("#email", address);
  check("email form POST", "303 /sign-in/code", await submit(page, "button[type=submit]"));
}

async function codeFlow(browser) {
  const { context, page, origins } = await profile(browser);
  const address = "browser.code@example.com";
  await ask(page, address);
  const code = (await mailText(address)).match(/^(\d{6})$/m)?.[1] ?? "";
  check("mail carries a 6-digit code", 6, code.length);
  await page.fill("#code", code);
  check("code form POST", "303 /account", await submit(page, "button[type=submit]"));
  check("code signs in", true, (await page.content()).includes(address));
  check("every POST carries the origin", `${origin} ${origin}`, origins.join(" "));
  await context.close();
}

async function linkFlow(browser) {
  const asker = await profile(browser);
  const address = "browser.link@example.com";
  await ask(asker.page, address);
  const link = (await mailText(address)).match(/(https:\/\/\S+\/sign-in\/link\?id=\S+&token=[0-9a-f]{64})/)?.[1];
  check("mail carries the link", true, Boolean(link));
  // The link opens in another browser profile, as from a phone's mail app.
  const other = await profile(browser);
  const confirm = await other.page.goto(link);
  check("confirm page Referrer-Policy", "strict-origin", confirm.headers()["referrer-policy"]);
  await other.page.mouse.move(20, 20);
  const button = other.page.locator("#confirm");
  check("confirm button names the address", `Sign in as ${address}`, await button.textContent());
  check("confirm POST", "303 /account", await submit(other.page, "#confirm"));
  check("link signs in", true, (await other.page.content()).includes(address));
  check("confirm POST carries the origin", origin, other.origins.join(" "));
  // A used link shows the neutral page, with the same policy.
  const again = await other.page.goto(link);
  check("used link page Referrer-Policy", "strict-origin", again.headers()["referrer-policy"]);
  check("used link shows the neutral page", true, (await other.page.content()).includes("This link no longer works"));
  await asker.context.close();
  await other.context.close();
}

async function refusedCode(browser) {
  const { context, page } = await profile(browser);
  await page.goto(`${origin}/sign-in/code`);
  await page.fill("#code", "000000");
  const [refusal] = await Promise.all([
    page.waitForResponse((response) => response.request().method() === "POST"),
    page.click("button[type=submit]"),
  ]);
  check("refused code status", 400, refusal.status());
  check("refusal page Referrer-Policy", "strict-origin", refusal.headers()["referrer-policy"]);
  check("refusal is the neutral message", true, (await page.content()).includes("This code or link does not work"));
  await context.close();
}

// The ids of the elements that Tab reaches, from the top of the page, until `last`.
async function tabOrder(page, last) {
  const order = [];
  for (let presses = 0; presses < 20; presses += 1) {
    await page.keyboard.press("Tab");
    const focused = await page.locator(":focus").first();
    const id = (await focused.getAttribute("id")) ?? (await focused.getAttribute("name")) ?? (await focused.textContent());
    order.push(id);
    if (id === last) return order;
  }
  return order;
}

// Presses Enter on the focused button and waits until the answer page has loaded.
async function pressEnter(page) {
  const [response] = await Promise.all([
    page.waitForResponse((response) => response.request().method() === "POST"),
    page.waitForNavigation({ waitUntil: "load" }),
    page.keyboard.press("Enter"),
  ]);
  return response;
}

// The number of contact mails in Mailpit.
async function inboxCount() {
  await new Promise((resolve) => setTimeout(resolve, 300));
  const found = await (await fetch(`${mailpit}/api/v1/search?query=to:inbox@example.com`)).json();
  return found.messages?.length ?? 0;
}

async function contactWithScript(browser) {
  const { context, page, origins } = await profile(browser, "198.18.200.2");
  const before = await inboxCount();
  const opened = await page.goto(`${origin}/contact`);
  check("contact page Referrer-Policy", "strict-origin", opened.headers()["referrer-policy"]);
  check("trap field is not visible", false, await page.locator("[name=extra_details]").isVisible());
  await page.fill("#contact-name", "Browser Visitor");
  await page.fill("#contact-email", "browser.visitor@example.com");
  await page.fill("#contact-message", "Hello from the browser test, with JavaScript.");
  await page.waitForTimeout(3_100);
  check("contact POST", "200", await submit(page, "button[type=submit]"));
  check("contact page says sent", true, (await page.content()).includes("Your message was sent"));
  check("contact POST carries the origin", origin, origins.join(" "));
  check("one contact mail more", before + 1, await inboxCount());
  await context.close();
}

// A password manager that fills the trap: the form comes back with the values,
// an empty trap and a new stamp, and the second send arrives once.
async function contactTrapFilledByScript(browser) {
  const { context, page } = await profile(browser, "198.18.200.4");
  const before = await inboxCount();
  await page.goto(`${origin}/contact`);
  const firstStamp = await page.locator("[name=form_stamp]").inputValue();
  await page.fill("#contact-name", "Trap Visitor");
  await page.fill("#contact-email", "trap.visitor@example.com");
  await page.fill("#contact-message", "Hello from a browser whose trap field was filled.");
  await page.evaluate(() => {
    document.querySelector("[name=extra_details]").value = "Trap Visitor";
  });
  await page.waitForTimeout(3_100);
  check("filled trap: the form comes back", "400", await submit(page, "button[type=submit]"));
  check("filled trap: the page says not sent", true,
    (await page.content()).includes("Your message was not sent. Check it, then send it again."));
  check("filled trap: the name stays", "Trap Visitor", await page.inputValue("#contact-name"));
  check("filled trap: the message stays",
    "Hello from a browser whose trap field was filled.", await page.inputValue("#contact-message"));
  check("filled trap: the trap is empty", "", await page.inputValue("[name=extra_details]"));
  check("filled trap: a new stamp", false,
    firstStamp === (await page.locator("[name=form_stamp]").inputValue()));
  check("filled trap: nothing was sent", before, await inboxCount());
  await page.waitForTimeout(3_100);
  check("filled trap: the second send", "200", await submit(page, "button[type=submit]"));
  check("filled trap: the page says sent", true,
    (await page.content()).includes("Your message was sent"));
  check("filled trap: one contact mail more", before + 1, await inboxCount());
  await context.close();
}

async function contactKeyboardOnly(browser) {
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    javaScriptEnabled: false,
    extraHTTPHeaders: { "CF-Connecting-IP": "198.18.200.3" },
  });
  const page = await context.newPage();
  const before = await inboxCount();
  await page.goto(`${origin}/contact`);
  const order = await tabOrder(page, "Send the message");
  check("Tab reaches each field once and never the trap",
    "contact-name contact-email contact-message Send the message", order.join(" "));
  // Back to the first field, then type every value with the keyboard.
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.type("Keyboard Visitor");
  await page.keyboard.press("Tab");
  await page.keyboard.type("keyboard.visitor@example.com");
  await page.keyboard.press("Tab");
  await page.keyboard.type("Links: https://a.example, www.b.example and http://c.example.");
  await page.keyboard.press("Tab");
  await page.waitForTimeout(3_100);
  const refusal = await pressEnter(page);
  check("three links: the form comes back", 422, refusal.status());
  check("the focus is on the message without a script", "contact-message",
    await page.locator(":focus").first().getAttribute("id"));
  check("the error is tied to the field", "contact-message-hint contact-message-error",
    await page.locator("#contact-message").getAttribute("aria-describedby"));
  check("the error is shown", true, (await page.content()).includes("Use at most 2 links"));
  check("nothing was sent", before, await inboxCount());
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.type("Hello again, now without links.");
  await page.keyboard.press("Tab");
  await page.waitForTimeout(3_100);
  const sent = await pressEnter(page);
  check("corrected message is sent", 200, sent.status());
  check("the page says sent", true, (await page.content()).includes("Your message was sent"));
  check("one contact mail more", before + 1, await inboxCount());
  await context.close();
}

const browser = await chromium.launch();
try {
  await codeFlow(browser);
  await linkFlow(browser);
  await refusedCode(browser);
  await contactWithScript(browser);
  await contactTrapFilledByScript(browser);
  await contactKeyboardOnly(browser);
  await newsletter(browser, { check, mailText, profile, submit, tabOrder, pressEnter }, origin);
  console.log(`All ${passed} browser checks passed (Chromium ${browser.version()}).`);
} finally {
  await browser.close();
}
