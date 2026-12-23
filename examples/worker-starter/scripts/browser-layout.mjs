// Checks the layout of the page that is open, at 320, 390 and 1440 pixels wide,
// each at 100 % and at 200 % text size (the root font size, as a person sets it
// for large text): nothing is wider than the window, each visible field has a
// label, and each element that Tab reaches shows a focus ring. It saves one
// screenshot per width and size in SCREENS (set by browser.sh), so a person can
// look at the pages. It needs JavaScript on the page (for the text size).
import { mkdirSync } from "node:fs";

const WIDTHS = [320, 390, 1440];
const TEXT_SIZES = [100, 200];

// The visible elements whose right edge is outside the window, and the page width.
function overflow() {
  const width = document.documentElement.clientWidth;
  const wide = [...document.querySelectorAll("body *")]
    .filter((element) => element.getClientRects().length > 0)
    .filter((element) => element.getBoundingClientRect().right > width + 0.5)
    .map((element) => element.tagName.toLowerCase() + (element.id ? `#${element.id}` : ""));
  return { scroll: document.documentElement.scrollWidth > width, wide };
}

// The visible fields without a label.
function unlabelled() {
  return [...document.querySelectorAll("input, textarea, select")]
    .filter((field) => field.type !== "hidden" && field.getClientRects().length > 0)
    .filter((field) => field.labels.length === 0 && !field.getAttribute("aria-label"))
    .map((field) => field.name);
}

// Whether the focused element shows a ring: an outline or a box shadow.
function ring() {
  const element = document.activeElement;
  if (!element || element === document.body) return null;
  const style = getComputedStyle(element);
  const outline = style.outlineStyle !== "none" && parseFloat(style.outlineWidth) > 0;
  return { name: element.id || element.name || element.textContent.trim(), shown: outline || style.boxShadow !== "none" };
}

// The names of the elements that Tab reaches without a visible focus ring.
async function withoutRing(page) {
  await page.locator("body").click({ position: { x: 1, y: 1 } });
  const missing = [];
  const seen = new Set();
  for (let presses = 0; presses < 20; presses += 1) {
    await page.keyboard.press("Tab");
    const focused = await page.evaluate(ring);
    if (!focused || seen.has(focused.name)) break;
    seen.add(focused.name);
    if (!focused.shown) missing.push(focused.name);
  }
  return missing;
}

// Checks the open page at each width and text size and saves its screenshots as
// `<name>-<width>-<size>.png`.
export async function layout(page, h, name) {
  mkdirSync(process.env.SCREENS, { recursive: true });
  for (const size of TEXT_SIZES) {
    await page.evaluate((percent) => { document.documentElement.style.fontSize = `${percent}%`; }, size);
    for (const width of WIDTHS) {
      const at = `${name} at ${width} px, ${size} %`;
      await page.setViewportSize({ width, height: 900 });
      const { scroll, wide } = await page.evaluate(overflow);
      h.check(`${at}: nothing overflows`, "none", scroll ? `scroll ${wide.join(" ")}` : wide.join(" ") || "none");
      h.check(`${at}: each field has a label`, "", (await page.evaluate(unlabelled)).join(" "));
      h.check(`${at}: focus is visible`, "", (await withoutRing(page)).join(" "));
      await page.screenshot({ path: `${process.env.SCREENS}/${name}-${width}-${size}.png`, fullPage: true });
    }
  }
  await page.evaluate(() => { document.documentElement.style.fontSize = ""; });
  await page.setViewportSize({ width: 1280, height: 720 });
}
