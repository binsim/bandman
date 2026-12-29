import { expect, test } from "@playwright/test";
import { gotoHydrated, reloadHydrated } from "../helpers";
import { testRunId } from "../wishlist-fixtures";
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
  openAddSongDialog,
} from "./ui";

const duplicateWarning = "wishlist-duplicate-warning";

testWishlistRoles("board", { heavyCross: true }, (tools) => {
  const { role } = tools;

  test("Add song is well formatted", async ({ page }) => {
    await openAddSongDialog(page);
    await expect(
      page.getByTestId("wishlist-add-song-dialog-panel"),
    ).toBeVisible();
    await expect(tools.fields.titleInput).toBeVisible();
    await expect(tools.fields.titleInput).toHaveAttribute("required");
    await expect(tools.fields.artistInput).toBeVisible();
    // await expect(tools.fields.artistInput).toHaveAttribute("required");
    await expect(tools.fields.linkInput).toBeVisible();
    await expect(tools.fields.tempoInput).toBeVisible();
    await expect(tools.fields.musicalKeyInput).toBeVisible();
    await expect(page.getByTestId("wishlist-lookup-features")).toBeVisible();
    await expect(page.getByTestId("wishlist-lookup-features")).toBeDisabled();
    await expect(tools.fields.addSongButton).toBeVisible();
    await expect(tools.fields.addSongButton).toBeEnabled();
    await expect(page.getByTestId(duplicateWarning)).toBeHidden();
  });

  test("Add song can look up tempo and key", async ({ page }) => {
    await openAddSongDialog(page);
    await tools.fields.titleInput.fill("Master of Puppets");
    await tools.fields.artistInput.fill("Metallica");
    await expect(page.getByTestId("wishlist-lookup-features")).toBeEnabled();
    await page.getByTestId("wishlist-lookup-features").click();
    await expect(tools.fields.tempoInput).not.toHaveValue("", {
      timeout: 25000,
    });
    await expect(tools.fields.musicalKeyInput).not.toHaveValue("", {
      timeout: 25000,
    });
    await expect(tools.fields.musicalKeyInput).toHaveValue("E minor");
  });

  test("Add song suggests titles and artists", async ({ page }) => {
    await openAddSongDialog(page);
    await tools.fields.artistInput.fill("Metallica");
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
    await openAddSongDialog(page);
    await tools.fields.titleInput.fill(tools.heavyCross().title);
    await expect(page.getByTestId(duplicateWarning)).toBeVisible();
    await expect(tools.fields.addSongButton).toBeEnabled();
  });

  test("Add song disabeled when song already in wishlist", async ({ page }) => {
    await openAddSongDialog(page);
    await tools.fields.titleInput.fill(tools.heavyCross().title);
    await tools.fields.artistInput.fill("Gossip");
    await expect(page.getByTestId(duplicateWarning)).toBeVisible();
    await expect(tools.fields.addSongButton).toBeDisabled();
  });

  test("New songs start uncategorized", async ({ page }) => {
    const title = `TestSong ${role} ${testRunId}`;
    await openAddSongDialog(page);
    await tools.fields.titleInput.fill(title);
    await tools.fields.artistInput.fill("TestInterpret");
    await tools.fields.addSongButton.click();

    const songline = getSongRow(page, title);
    await expect(songline).toBeVisible();
    await expectInCategory(page, songline, "", "Uncategorized");
    await expect(songline.locator(".wishlist-category-badge")).toHaveCount(0);
    await expect(songline.locator(".wishlist-label-badge")).toHaveCount(0);

    await openSongDetails(page, songline);
    await page.getByTestId("wishlist-delete").click();
    await expect(page.getByTestId("wishlist-confirm-delete")).toBeVisible();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("Song suggestion saves its category and labels", async ({ page }) => {
    const { categoryId, categoryName, labelIds, labelNames } = tools.fixtures();
    const title = `Metadata song ${role} ${testRunId}`;
    await openAddSongDialog(page);
    await tools.fields.titleInput.fill(title);
    await page.getByTestId("wishlist-create-metadata-open").click();
    const popup = page.getByTestId("wishlist-create-metadata-popup");
    await popup.getByTestId("wishlist-label-picker-open").click();
    const labelSearch = popup.getByTestId("wishlist-label-search");
    await labelSearch.fill(labelNames[0]);
    await expect(
      popup.getByTestId(`wishlist-label-${labelIds[0]}`),
    ).toBeVisible();
    await expect(
      popup.getByTestId(`wishlist-label-${labelIds[1]}`),
    ).toHaveCount(0);
    await popup.getByTestId(`wishlist-label-${labelIds[0]}`).check();
    await labelSearch.clear();
    await popup.getByTestId(`wishlist-label-${labelIds[1]}`).check();
    await popup.locator("h2").click();
    await expect(popup.getByTestId("wishlist-label-picker-panel")).toBeHidden();
    await popup.getByTestId("wishlist-create-metadata-done").click();
    await tools.fields.addSongButton.click();

    const songline = getSongRow(page, title);
    await expect(songline.locator(".wishlist-category-badge")).toHaveCount(0);
    await expect(songline.locator(".wishlist-label-badge")).toHaveText(
      labelNames,
    );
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
    const createForm = page.getByTestId("wishlist-add-song-dialog-panel");
    await createForm.getByTestId("add-song-name").fill(title);
    await createForm.getByTestId("create-song").click();

    const songline = getSongRow(page, title);
    await expectInCategory(page, songline, categoryId, categoryName);
  });

  test("searching existing songs moves them into the selected category", async ({
    page,
  }) => {
    const { categoryId, categoryName } = tools.fixtures();
    const title = `Existing category song ${role} ${testRunId}`;
    const song = await tools.createSong(page.request, {
      title,
      artist: "Test artist",
      link: "",
      tempo: "",
      musical_key: "",
    });
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId(`wishlist-add-song-category-${categoryId}`).click();

    const dialog = page.getByTestId("wishlist-add-song-dialog-panel");
    const search = dialog.getByTestId("wishlist-add-existing-song-search");
    await search.fill(title);
    const moveButton = dialog.getByTestId(
      `wishlist-add-existing-song-${song.id}`,
    );
    await expect(moveButton).toBeVisible();
    await moveButton.click();
    await expect(dialog).toBeHidden();

    await expectInCategory(
      page,
      page.locator(`[data-song-id="${song.id}"]`),
      categoryId,
      categoryName,
    );
    await expect(page.locator(`[data-song-id="${song.id}"]`)).toHaveCount(1);
    await page.getByTestId(`wishlist-add-song-category-${categoryId}`).click();
    await page
      .getByTestId("wishlist-add-song-dialog-panel")
      .getByTestId("wishlist-add-existing-song-search")
      .fill(title);
    await expect(
      page.getByTestId(`wishlist-add-existing-song-${song.id}`),
    ).toHaveCount(0);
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
      musical_key: "C major",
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
    await expect(
      line.locator("span").filter({ hasText: "C major" }),
    ).toHaveCount(0);
    await expect(line.getByRole("link", { name: "Heavy Cross" })).toHaveCount(
      0,
    );
    await expect(line.getByTestId("wishlist-open-details")).toBeVisible();
    await expect(line.getByTestId("wishlist-open-details")).toHaveAttribute(
      "href",
      /\/song\//,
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
});
