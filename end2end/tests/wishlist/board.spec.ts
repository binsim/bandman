import { expect, test } from "@playwright/test";
import { gotoHydrated, reloadHydrated } from "../helpers";
import { deleteSong, testRunId } from "../wishlist-fixtures";
import {
  chooseFeedback,
  feedbackMemberName,
  openSongDetails,
} from "../detail/ui";
import { testWishlistRoles } from "../wishlist-support";
import {
  expectInCategory,
  getSongRow,
  moveItemToCategory,
  openAddSongPage,
} from "./ui";

const duplicateWarning = "wishlist-duplicate-warning";

testWishlistRoles("board", { heavyCross: true }, (tools) => {
  const { role } = tools;

  test("Add song is well formatted", async ({ page }) => {
    await openAddSongPage(page);
    await expect(page).toHaveURL(/\/song\/new/);
    await expect(tools.fields.titleInput).toBeVisible();
    await expect(tools.fields.titleInput).toHaveAttribute("required");
    await expect(tools.fields.artistInput).toBeVisible();
    if ((page.viewportSize()?.width ?? 0) >= 700) {
      const titleInputBox = await tools.fields.titleInput.boundingBox();
      const artistInputBox = await tools.fields.artistInput.boundingBox();
      expect(titleInputBox).not.toBeNull();
      expect(artistInputBox).not.toBeNull();
      expect(artistInputBox!.y).toBeLessThan(
        titleInputBox!.y + titleInputBox!.height,
      );
    }
    await expect(tools.fields.linkInput).toBeVisible();
    await expect(tools.fields.tempoInput).toBeVisible();
    await expect(tools.fields.musicalKeyInput).toBeVisible();
    await expect(page.getByTestId("wishlist-lookup-features")).toBeVisible();
    await expect(page.getByTestId("wishlist-lookup-features")).toBeDisabled();
    await expect(
      page.getByTestId("wishlist-song-category-panel"),
    ).toBeVisible();
    await expect(page.getByTestId("wishlist-song-labels-panel")).toBeVisible();
    await expect(page.getByTestId("wishlist-existing-song-search")).toHaveCount(
      0,
    );
    await expect(tools.fields.addSongButton).toBeVisible();
    await expect(tools.fields.addSongButton).toBeEnabled();
    await expect(page.getByTestId(duplicateWarning)).toBeHidden();
    await tools.fields.addSongButton.click();
    await expect(page.getByTestId("wishlist-create-error")).toBeVisible();
    await expect(page).toHaveURL(/\/song\/new/);
  });

  test("Add song can look up tempo and key", async ({ page }) => {
    await openAddSongPage(page);
    await tools.fields.titleInput.fill("Master of Puppets");
    await tools.fields.artistInput.fill("Metallica");
    await expect(page.getByTestId("wishlist-suggest-pending")).toBeVisible();
    await tools.fields.artistInput.blur();
    await expect(tools.fields.tempoInput).not.toHaveValue("", {
      timeout: 25000,
    });
    await expect(tools.fields.musicalKeyInput).toHaveValue("E", {
      timeout: 25000,
    });
    await expect(page.getByTestId("wishlist-key-minor")).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  test("Add song suggests titles and artists", async ({ page }) => {
    await openAddSongPage(page);
    await tools.fields.artistInput.fill("Metallica");
    await expect(page.getByTestId("wishlist-suggest-pending")).toBeVisible();
    await expect(
      page.getByTestId("wishlist-artist-suggestion").first(),
    ).toBeVisible({
      timeout: 15000,
    });
    await page.getByTestId("wishlist-artist-suggestion").first().click();
    await expect(tools.fields.artistInput).toHaveValue(/Metallica/i);

    await tools.fields.titleInput.fill("Master of Puppets");
    await expect(
      page.getByTestId("wishlist-title-suggestion").first(),
    ).toBeVisible({
      timeout: 15000,
    });
    await page.getByTestId("wishlist-title-suggestion").first().click();
    await expect(tools.fields.titleInput).not.toHaveValue("");
    await expect(tools.fields.artistInput).not.toHaveValue("");
    await expect(tools.fields.tempoInput).not.toHaveValue("", {
      timeout: 15000,
    });
    await expect(tools.fields.musicalKeyInput).not.toHaveValue("");
  });

  test("Add song shows warning for same title", async ({ page }) => {
    await openAddSongPage(page);
    await tools.fields.titleInput.fill(tools.heavyCross().title);
    await expect(page.getByTestId(duplicateWarning)).toBeVisible();
    await expect(tools.fields.addSongButton).toBeEnabled();
  });

  test("Add song disabeled when song already in wishlist", async ({ page }) => {
    await openAddSongPage(page);
    await tools.fields.titleInput.fill(tools.heavyCross().title);
    await tools.fields.artistInput.fill("Gossip");
    await expect(page.getByTestId(duplicateWarning)).toBeVisible();
    await expect(tools.fields.addSongButton).toBeDisabled();
  });

  test("New songs start uncategorized", async ({ page }) => {
    const title = `TestSong ${role} ${testRunId}`;
    await openAddSongPage(page);
    await tools.fields.titleInput.fill(title);
    await tools.fields.artistInput.fill("TestInterpret");
    await tools.fields.addSongButton.click();
    await expect(page).toHaveURL(/\/song\/[0-9a-f-]+$/);
    await page.getByTestId("wishlist-detail-back").click();

    const songline = getSongRow(page, title);
    await expect(songline).toBeVisible();
    await expectInCategory(page, songline, "", "Uncategorized");
    await expect(songline.locator(".category-badge")).toHaveCount(0);
    await expect(songline.locator(".label-badge")).toHaveCount(0);

    await openSongDetails(page, songline);
    await page.getByTestId("wishlist-delete").click();
    await expect(page.getByTestId("wishlist-confirm-delete")).toBeVisible();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("Song suggestion saves its category and labels", async ({ page }) => {
    const { categoryId, categoryName, labelIds, labelNames } = tools.fixtures();
    const title = `Metadata song ${role} ${testRunId}`;
    await openAddSongPage(page);
    await tools.fields.titleInput.fill(title);
    await page.getByTestId("wishlist-label-picker-open").click();
    await page.getByTestId(`wishlist-label-${labelIds[0]}`).click();
    await page.getByTestId(`wishlist-label-${labelIds[1]}`).click();
    await expect(
      page.getByTestId(`wishlist-label-${labelIds[0]}`),
    ).toHaveAttribute("aria-pressed", "true");
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("wishlist-label-picker-panel")).toBeHidden();
    await tools.fields.addSongButton.click();
    await expect(page).toHaveURL(/\/song\/[0-9a-f-]+$/);
    await expect(
      page.getByTestId("wishlist-song-labels-panel").locator(".label-badge"),
    ).toHaveText(labelNames);
    await page.getByTestId("wishlist-detail-back").click();

    const songline = getSongRow(page, title);
    await expect(songline.locator(".category-badge")).toHaveCount(0);
    await expect(songline.locator(".label-badge")).toHaveText(labelNames);
    await moveItemToCategory(page, songline, categoryId, categoryName);
    await expectInCategory(page, songline, categoryId, categoryName);

    const itemId = await songline
      .getByTestId("wishlist-item")
      .getAttribute("data-song-id");
    if (!itemId) throw new Error("Created song has no data-song-id");
    tools.songs.push({ id: itemId, title });

    await openSongDetails(page, songline);
    await page.getByTestId("wishlist-delete").click();
    await expect(page.getByTestId("wishlist-confirm-delete")).toBeVisible();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("creating from a category column assigns that category", async ({
    page,
  }) => {
    const { categoryId, categoryName } = tools.fixtures();
    const title = `Column song ${role} ${testRunId}`;
    await page.getByTestId(`wishlist-add-song-category-${categoryId}`).click();
    await expect(page.getByTestId("wishlist-song-create")).toBeVisible();
    await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
      categoryName,
    );
    await page.getByTestId("add-song-name").fill(title);
    await page.getByTestId("create-song").click();
    await expect(page).toHaveURL(/\/song\/[0-9a-f-]+$/);
    await page.getByTestId("wishlist-detail-back").click();

    const songline = getSongRow(page, title);
    await expectInCategory(page, songline, categoryId, categoryName);
  });

  test("wishlist shows all songs by default", async ({ page }) => {
    await page.evaluate(() => {
      for (const key of Object.keys(localStorage)) {
        if (key.startsWith("bandman-wishlist-needs-feedback-")) {
          localStorage.removeItem(key);
        }
      }
    });
    await reloadHydrated(page);
    await expect(page.getByTestId("filter-all-songs")).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await expect(getSongRow(page, tools.heavyCross().title)).toBeVisible();
    await expect(page.getByTestId("wishlist-add-song-open")).toHaveCount(0);
    await expect(
      page.locator(".wishlist-hero").getByRole("button"),
    ).toHaveCount(0);
  });

  test("Wishlist item is well formatted", async ({ page }) => {
    await page.getByTestId("filter-all-songs").click();
    const title = `A very long formatted song title that must stay inside its card ${role} ${testRunId}`;
    await tools.createSong(page.request, {
      title,
      artist: "Gossip",
      link: "https://www.youtube.com/watch?v=tjc36rR4Mq0",
      tempo: "120",
      musical_key: "C",
    });
    await gotoHydrated(page, "/wishlist");
    const line = getSongRow(page, title);
    await expect(line).toBeVisible();
    const card = line.getByTestId("wishlist-item");
    await card.scrollIntoViewIfNeeded();

    await expect(card.getByRole("heading", { name: title })).toBeVisible();
    expect(
      await card.evaluate(
        (element) => element.scrollWidth <= element.clientWidth,
      ),
    ).toBe(true);
    await expect(line.getByText("Gossip")).toBeVisible();
    await expect(line.getByText("⁨120⁩ BPM")).toHaveCount(0);
    await expect(line.getByText("C", { exact: true })).toHaveCount(0);
    await expect(line.getByRole("link", { name: "Heavy Cross" })).toHaveCount(
      0,
    );
    await expect(line.getByTestId("wishlist-open-details")).toBeVisible();
    await expect(line.getByTestId("wishlist-open-details")).toHaveAttribute(
      "href",
      /\/song\//,
    );
    await expect(line.getByTestId("wishlist-card-status")).toHaveText(
      /Open|Offen/,
    );
    await expect(line.getByTestId("wishliste-feedback-edit")).toHaveCount(0);
  });

  test("wishlist is grouped by category by default", async ({ page }) => {
    const title = `Uncategorized group ${role} ${testRunId}`;
    await tools.createSong(page.request, { title });
    await gotoHydrated(page, "/wishlist");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByTestId("filter-all-songs").click();
    const song = getSongRow(page, title);
    await expect(song).toBeVisible();
    const categoryGroups = page.getByTestId("wishlist-category-group");
    const uncategorizedGroup = categoryGroups.filter({
      has: page.getByRole("heading", { name: "Uncategorized" }),
    });
    await uncategorizedGroup.scrollIntoViewIfNeeded();

    await expect(page.getByTestId("wishlist-view-categories")).toHaveCount(0);
    await expect(categoryGroups.first()).toBeVisible();
    await expect(
      uncategorizedGroup.locator(`[data-song-name="${title}"]`),
    ).toBeVisible();
  });

  test("Adding feedback is possible", async ({ page }) => {
    const heavyCrossTitle = tools.heavyCross().title;
    const line = getSongRow(page, heavyCrossTitle);
    await expect(line.getByTestId("wishliste-feedback-edit")).toHaveCount(0);
    await openSongDetails(page, line);

    const feedbackForm = page.getByTestId("wishlist-feedback-popup");
    const feedbackSelect = feedbackForm.getByTestId("wishlist-feedback-select");
    await expect(feedbackForm).toBeVisible();
    await expect(feedbackSelect).toBeVisible();
    await expect(
      feedbackForm.getByTestId("wishlist-feedback-save"),
    ).toHaveCount(0);

    await chooseFeedback(page, "song");
    await expect(
      page
        .getByTestId("wishlist-review-item")
        .filter({ hasText: feedbackMemberName(role) }),
    ).toContainText(/song/i);

    await gotoHydrated(page, "/wishlist");
    await expect(
      getSongRow(page, heavyCrossTitle).getByTestId("wishlist-own-feedback"),
    ).toBeVisible();
    const needsFeedback = page.getByTestId("filter-feedback-needed");
    await expect(async () => {
      if ((await needsFeedback.getAttribute("aria-pressed")) !== "true") {
        await needsFeedback.click();
      }
      await expect(getSongRow(page, heavyCrossTitle)).toBeHidden();
    }).toPass();

    await page.getByTestId("filter-all-songs").click();
    await expect(getSongRow(page, heavyCrossTitle)).toBeVisible();
    await expect(
      getSongRow(page, heavyCrossTitle).getByTestId("wishlist-own-feedback"),
    ).toBeVisible();
  });

  test("rejected songs appear only in the rejected filter", async ({
    page,
  }) => {
    const title = `Rejected song ${role} ${testRunId}`;
    const song = await tools.createSong(page.request, { title });
    const rejected = await page.request.post("/api/wishlist_set_status", {
      form: { item_id: song.id, status: "rejected" },
    });
    expect(rejected.ok(), await rejected.text()).toBeTruthy();

    await gotoHydrated(page, "/wishlist");
    await expect(getSongRow(page, title)).toHaveCount(0);
    await page.getByTestId("filter-rejected").click();
    await expect(getSongRow(page, title)).toBeVisible();
    await expect(
      getSongRow(page, title).getByTestId("wishlist-card-status"),
    ).toHaveAttribute("title", /Rejected|Abgelehnt/);
    await page.getByTestId("filter-all-songs").click();
    await expect(getSongRow(page, title)).toHaveCount(0);

    await deleteSong(page.request, song.id);
  });
});
