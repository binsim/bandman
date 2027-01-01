import { expect, test } from "@playwright/test";
import { MEMBER_FILE, gotoHydrated, reloadHydrated } from "./helpers";
import { createSong, deleteSong, testRunId } from "./wishlist-fixtures";

const USER_ICON = "user-icon";
const THEME_TOGGLE = "theme-toggle";

test.describe("theme and language", () => {
  test.use({ storageState: MEMBER_FILE });
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/");
  });

  test("toggles dark and light theme", async ({ page }) => {
    const html = page.locator("html");

    const first = await html.getAttribute("data-theme");
    expect(first === "light" || first === "dark").toBeTruthy();

    await page.getByTestId(USER_ICON).click();
    await page.getByTestId(THEME_TOGGLE).click();
    const second = await html.getAttribute("data-theme");
    expect(second).not.toEqual(first);
    expect(second === "light" || second === "dark").toBeTruthy();

    await page.getByTestId(THEME_TOGGLE).click();
    await expect(html).toHaveAttribute("data-theme", first!);
  });

  test("switches UI language to German and back", async ({ page }) => {
    await gotoHydrated(page, "/login");
    await expect(page).toHaveURL(/\/$/);
    await page.getByTestId(USER_ICON).click();
    await page.getByTestId("lang-de").click();
    await expect(page.locator("h1")).toHaveText("Programm");
    await expect(page.locator("html")).toHaveAttribute("lang", "de");

    await page.getByTestId("lang-en").click();
    await expect(page.locator("h1")).toHaveText("Program");
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });

  test("updates the detail back link after switching language", async ({
    page,
  }) => {
    const song = await createSong(page.request, {
      title: `Back link ${testRunId}`,
      musical_key: "Em",
    });
    await gotoHydrated(page, `/song/${song.id}`);
    await expect(page.getByTestId("wishlist-detail-back")).toHaveText(
      "Back to wishlist",
    );
    await page.getByTestId("wishlist-issue-status").click();
    await page.getByTestId("wishlist-issue-status-in-progress").click();
    const history = page.getByTestId("wishlist-discussion-event").first();
    await expect(history).toContainText("changed the status");

    await page.getByTestId(USER_ICON).click();
    await page.getByTestId("lang-de").click();
    await expect(page.getByTestId("wishlist-detail-back")).toHaveText(
      "Zurück zur Wunschliste",
    );
    await expect(history).toContainText("hat den Status");
    await expect(page.getByTestId("wishlist-song-key")).toHaveText("Em");

    await page.getByTestId("lang-en").click();
    await expect(page.getByTestId("wishlist-detail-back")).toHaveText(
      "Back to wishlist",
    );
    await expect(history).toContainText("changed the status");
    await expect(page.getByTestId("wishlist-song-key")).toHaveText("Em");

    await deleteSong(page.request, song.id);
  });

  test("keeps the selected language across route loads and reloads", async ({
    page,
  }) => {
    await page.getByTestId(USER_ICON).click();
    await page.getByTestId("lang-de").click();
    await expect(page.locator("h1")).toHaveText("Programm");
    await expect(page.locator("html")).toHaveAttribute("lang", "de");
    await expect
      .poll(() => page.evaluate(() => localStorage.getItem("lang")))
      .toBe("de");
    await expect
      .poll(
        async () =>
          (await page.context().cookies()).find(
            (cookie) => cookie.name === "lf-lang",
          )?.value,
      )
      .toBe("de");

    await reloadHydrated(page);
    await expect(page.locator("h1")).toHaveText("Programm");
    await expect(page.locator("html")).toHaveAttribute("lang", "de");

    await page.getByTestId(USER_ICON).click();
    await page.getByTestId("lang-en").click();
    await expect(page.locator("h1")).toHaveText("Program");
  });
});
