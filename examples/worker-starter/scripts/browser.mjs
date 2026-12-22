// The code flow and the link flow of the Worker in Chromium (Playwright).
// Run by scripts/browser.sh, which starts the Worker and Mailpit and sets
// ORIGIN and MAILPIT. Each check prints one line; the first failure stops.
import { chromium } from "playwright";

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

// A new browser profile that records the `Origin` header of every POST.
async function profile(browser) {
  const context = await browser.newContext({ ignoreHTTPSErrors: true });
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

const browser = await chromium.launch();
try {
  await codeFlow(browser);
  await linkFlow(browser);
  await refusedCode(browser);
  console.log(`All ${passed} browser checks passed (Chromium ${browser.version()}).`);
} finally {
  await browser.close();
}
