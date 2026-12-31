import { expect, test } from "@playwright/test";
import { gotoHydrated, reloadHydrated } from "../helpers";
import {
  baseURL,
  createSong as createSongThroughApi,
  moveSongToCategory,
  testRunId,
  wishlistRoles,
  type CreatedSong,
} from "../wishlist-fixtures";
import { testWishlistRoles } from "../wishlist-support";
import { getSongRow } from "../wishlist/ui";
import {
  chooseFeedback,
  feedbackMemberName,
  openSongDetails,
  toggleDetailLabel,
} from "./ui";

testWishlistRoles("detail", { heavyCross: false }, (tools) => {
  const { role } = tools;

  test("Song metadata can be changed and cleared", async ({ page }) => {
    const { categoryId, labelIds, labelNames } = tools.fixtures();
    const title = `Editable metadata ${role} ${testRunId}`;
    const song = await tools.createSong(page.request, { title });
    await moveSongToCategory(page.request, song.id, categoryId);
    await gotoHydrated(page, "/wishlist");
    const songline = getSongRow(page, title);

    await openSongDetails(page, songline);
    const labelsPanel = page.getByTestId("wishlist-song-labels-panel");
    await expect(labelsPanel).toBeVisible();
    await toggleDetailLabel(page, labelIds[0]);
    await expect(labelsPanel).toHaveAttribute("aria-busy", "false");
    await expect(labelsPanel.getByRole("alert")).toBeHidden();
    await expect(labelsPanel.locator(".category-badge")).toHaveCount(
      0,
    );
    await expect(labelsPanel.locator(".label-badge")).toContainText(
      labelNames[0],
    );
    await expect(labelsPanel.locator(".label-badge")).toHaveCSS(
      "background-color",
      "rgb(37, 99, 235)",
    );

    await reloadHydrated(page);
    await expect(
      page
        .getByTestId("wishlist-song-labels-panel")
        .locator(".label-badge"),
    ).toContainText(labelNames[0]);

    await toggleDetailLabel(page, labelIds[0]);
    await expect(labelsPanel).toHaveAttribute("aria-busy", "false");
    await expect(labelsPanel.getByRole("alert")).toBeHidden();
    await expect(labelsPanel.locator(".category-badge")).toHaveCount(
      0,
    );
    await expect(labelsPanel.locator(".label-badge")).toHaveCount(0);
    await expect(labelsPanel.getByTestId("wishlist-labels-none")).toBeVisible();
    await reloadHydrated(page);
    await expect(
      page
        .getByTestId("wishlist-song-labels-panel")
        .locator(".label-badge"),
    ).toHaveCount(0);
    await expect(
      page
        .getByTestId("wishlist-song-labels-panel")
        .getByTestId("wishlist-labels-none"),
    ).toBeVisible();

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("creator can change the song status", async ({ page }) => {
    const title = `Status song ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, title);
    await page.getByTestId("wishlist-issue-status").click();
    await expect(
      page.getByTestId("wishlist-issue-status-rejected"),
    ).toHaveCount(0);
    await expect(page.getByTestId("wishlist-issue-status-on-plan")).toHaveCount(
      0,
    );
    await expect(
      page.getByTestId("wishlist-issue-status-in-program"),
    ).toHaveCount(0);
    await page.getByTestId("wishlist-issue-status-in-progress").click();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /In progress|In Bearbeitung/,
    );
    await page.getByTestId("wishlist-issue-status").click();
    await page.getByTestId("wishlist-issue-status-ready").click();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Ready|Probenbereit/,
    );
    await page.getByTestId("wishlist-issue-close").click();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Rejected|Abgelehnt/,
    );
    await page.getByTestId("wishlist-issue-reopen").click();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Open|Offen/,
    );
    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("description can be saved and starts work", async ({ page }) => {
    const title = `Description song ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, title);
    await expect(page.getByTestId("wishlist-description-panel")).toBeVisible();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Open|Offen/,
    );
    await page.getByTestId("wishlist-description-edit").click();
    await page
      .getByTestId("wishlist-description-input")
      .fill("Intro, then **chorus**");
    await page.getByTestId("wishlist-description-save").click();
    await expect(page.getByTestId("wishlist-description")).toContainText(
      "Intro, then chorus",
    );
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /In progress|In Bearbeitung/,
    );
    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("song detail hides empty fields and fake forms", async ({ page }) => {
    const dummyTitle = `Dummy Title ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);
    await expect(page.getByTestId("wishlist-detail-edit")).toBeVisible();
    await expect(page.getByTestId("wishlist-song-edit-form")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-song-link")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-song-tempo")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-song-key")).toHaveCount(0);
    await expect(
      page.getByTestId("wishlist-song-information-add"),
    ).toBeVisible();
    await expect(page.getByTestId("wishlist-song-labels-panel")).toBeVisible();
    await expect(page.getByTestId("wishlist-reviews-panel")).toBeVisible();
    await expect(page.getByTestId("wishlist-feedback-select")).toBeVisible();
    await expect(page.getByTestId("wishliste-feedback-edit")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-discussion-panel")).toBeVisible();
    await expect(page.getByTestId("wishlist-discussion-submit")).toBeVisible();
    await expect(page.getByTestId("wishlist-files-panel")).toBeVisible();

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("title and artist can be edited inline", async ({ page }) => {
    const dummyTitle = `Detail title ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);

    await page.getByTestId("wishlist-detail-edit").click();
    const editForm = page.getByTestId("wishlist-song-edit-form");
    await expect(editForm).toBeVisible();
    await expect(editForm.getByTestId("wishlist-link")).toHaveCount(0);
    const titleInputBox = await editForm
      .getByTestId("add-song-name")
      .boundingBox();
    const artistInputBox = await editForm
      .getByTestId("wishlist-artist")
      .boundingBox();
    expect(titleInputBox).not.toBeNull();
    expect(artistInputBox).not.toBeNull();
    expect(artistInputBox!.y).toBeLessThan(
      titleInputBox!.y + titleInputBox!.height,
    );
    await editForm.getByTestId("wishlist-artist").fill("Dummy Artist");
    await editForm.getByTestId("wishlist-artist").press("Enter");

    await expect(editForm).toBeHidden();
    await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
      "Dummy Artist",
    );
    if ((page.viewportSize()?.width ?? 0) >= 700) {
      const titleBox = await page.locator("h1").boundingBox();
      const artistBox = await page
        .getByTestId("wishlist-detail-artist")
        .boundingBox();
      expect(titleBox).not.toBeNull();
      expect(artistBox).not.toBeNull();
      expect(artistBox!.y).toBeLessThan(titleBox!.y + titleBox!.height);
    }

    await page.getByTestId("wishlist-detail-edit").click();
    await editForm.getByTestId("wishlist-artist").fill("Dummy Interpret");
    await editForm.getByTestId("wishlist-artist").press("Escape");
    await expect(editForm).toBeHidden();
    await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
      "Dummy Artist",
    );

    await page.getByTestId("wishlist-detail-edit").click();
    await editForm.getByTestId("wishlist-artist").fill("Blur Artist");
    await page.getByTestId("wishlist-discussion-panel").click();
    await expect(editForm).toBeHidden();
    await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
      "Blur Artist",
    );

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("missing tempo and key can be looked up", async ({ page }) => {
    const lookupSong =
      role === "Admin"
        ? {
            title: "Master of Puppets",
            artist: "Metallica",
            key: "E minor",
          }
        : role === "Member"
          ? {
              title: "Schrei nach Liebe",
              artist: "Die Ärzte",
              key: "D minor",
            }
          : {
              title: "Atemlos durch die Nacht",
              artist: "Helene Fischer",
              key: "B major",
            };
    const song = await tools.createSong(page.request, {
      title: lookupSong.title,
      artist: lookupSong.artist,
    });
    await gotoHydrated(page, `/song/${song.id}`);
    await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();

    const songInformation = page.getByTestId("wishlist-song-information-panel");
    await songInformation.getByTestId("wishlist-song-lookup-features").click();
    await expect(songInformation.getByTestId("wishlist-song-key")).toHaveText(
      lookupSong.key,
      { timeout: 25000 },
    );
    await expect(songInformation.getByTestId("wishlist-song-tempo")).toHaveText(
      /BPM/,
    );

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("missing song information can be added", async ({ page }) => {
    const dummyTitle = `Detail info ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);

    const songInformation = page.getByTestId("wishlist-song-information-panel");
    await songInformation.getByTestId("wishlist-song-information-add").click();
    await songInformation
      .getByTestId("wishlist-link")
      .fill("https://example.com/song");
    await songInformation.getByTestId("wishlist-tempo").fill("128");
    await songInformation.getByTestId("wishlist-key").selectOption("C major");
    await songInformation.getByTestId("wishlist-tempo").press("Enter");

    await expect(
      songInformation.getByTestId("wishlist-song-link"),
    ).toHaveAttribute("href", "https://example.com/song");
    await expect(songInformation.getByTestId("wishlist-song-tempo")).toHaveText(
      /128.*BPM/,
    );
    await expect(songInformation.getByTestId("wishlist-song-key")).toHaveText(
      "C major",
    );
    const tempoBox = await songInformation
      .getByTestId("wishlist-song-tempo")
      .boundingBox();
    const keyBox = await songInformation
      .getByTestId("wishlist-song-key")
      .boundingBox();
    expect(tempoBox).not.toBeNull();
    expect(keyBox).not.toBeNull();
    expect(keyBox!.y).toBeLessThan(tempoBox!.y + tempoBox!.height);
    await expect(
      songInformation.getByTestId("wishlist-song-information-add"),
    ).toHaveCount(0);

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("song information fields can be edited one at a time", async ({
    page,
  }) => {
    const dummyTitle = `Detail field ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);

    const songInformation = page.getByTestId("wishlist-song-information-panel");
    await songInformation.getByTestId("wishlist-song-information-add").click();
    await expect(
      page.getByTestId("wishlist-song-information-editor"),
    ).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(
      page.getByTestId("wishlist-song-information-editor"),
    ).toHaveCount(0);
    await songInformation.getByTestId("wishlist-song-information-add").click();
    await songInformation.getByTestId("wishlist-tempo").fill("120");
    await songInformation.getByTestId("wishlist-tempo").press("Enter");
    await expect(songInformation.getByTestId("wishlist-song-tempo")).toHaveText(
      /120.*BPM/,
    );

    await songInformation
      .getByTestId("wishlist-song-tempo")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await page.keyboard.press("Escape");
    await expect(songInformation.getByTestId("wishlist-tempo")).toHaveCount(0);
    await songInformation
      .getByTestId("wishlist-song-tempo")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await songInformation.getByTestId("wishlist-tempo").fill("132");
    await songInformation.getByTestId("wishlist-tempo").press("Enter");
    await expect(songInformation.getByTestId("wishlist-song-tempo")).toHaveText(
      /132.*BPM/,
    );

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("feedback can be saved on the detail page", async ({ page }) => {
    const dummyTitle = `Detail feedback ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);

    await chooseFeedback(page, "try");
    await expect(
      page
        .getByTestId("wishlist-review-item")
        .filter({ hasText: feedbackMemberName(role) }),
    ).toContainText(/try/i);

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("delete stays at the bottom and asks for confirmation", async ({
    page,
  }) => {
    const dummyTitle = `Detail delete ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);
    const songLine = getSongRow(page, dummyTitle);

    const deleteButton = page.getByTestId("wishlist-delete");
    const programButton = page.getByTestId("wishlist-move-to-program");
    const discussion = page.getByTestId("wishlist-discussion-panel");
    const deleteBox = await deleteButton.boundingBox();
    const programBox = await programButton.boundingBox();
    const discussionBox = await discussion.boundingBox();
    expect(deleteBox).not.toBeNull();
    expect(programBox).not.toBeNull();
    expect(discussionBox).not.toBeNull();
    expect(deleteBox!.y).toBeGreaterThan(programBox!.y);

    await deleteButton.click();
    const deletePopup = page.getByTestId("delete-confirmation-popup");
    await expect(deletePopup).toBeVisible();
    await expect(deletePopup).toContainText(dummyTitle);
    await deletePopup.getByTestId("wishlist-cancel-delete").click();
    await expect(deletePopup).toBeHidden();

    await deleteButton.click();
    await page.getByTestId("wishlist-confirm-delete").click();
    await page.waitForURL("**/wishlist");
    await expect(songLine).toBeHidden();
  });

  test("category can be changed on the song detail page", async ({ page }) => {
    const { categoryId, categoryName } = tools.fixtures();
    const dummyTitle = `Detail category ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);

    await page.getByTestId("wishlist-detail-category").click();
    await expect(
      page.getByTestId("wishlist-move-category-popup"),
    ).toBeVisible();
    await page.mouse.click(24, 240);
    await expect(page.getByTestId("wishlist-move-category-popup")).toBeHidden();

    await page.getByTestId("wishlist-detail-category").click();
    await page.getByTestId(`wishlist-move-category-${categoryId}`).click();
    await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
      categoryName,
    );
    const categoryEvent = page
      .getByTestId("wishlist-discussion-panel")
      .getByTestId("wishlist-discussion-event");
    await expect(categoryEvent.locator(".detail-avatar")).toBeVisible();
    await expect(categoryEvent.locator("strong")).toBeVisible();
    await expect(categoryEvent.locator(".category-badge")).toHaveText([
      /Uncategorized|Ohne Kategorie/,
      categoryName,
    ]);

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("several label changes stay in one history line", async ({ page }) => {
    const { labelIds, labelNames } = tools.fixtures();
    const dummyTitle = `Detail labels ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);

    await page.getByTestId("wishlist-label-picker-open").click();
    await page.getByTestId(`wishlist-label-${labelIds[0]}`).click();
    await expect(page.getByTestId("wishlist-song-labels-panel")).toHaveAttribute(
      "aria-busy",
      "false",
    );
    await page.getByTestId(`wishlist-label-${labelIds[1]}`).click();
    await expect(page.getByTestId("wishlist-song-labels-panel")).toHaveAttribute(
      "aria-busy",
      "false",
    );
    await page.keyboard.press("Escape");

    const labelEvent = page
      .getByTestId("wishlist-discussion-panel")
      .getByTestId("wishlist-discussion-event");
    await expect(labelEvent).toHaveCount(1);
    await expect(labelEvent.locator(".label-badge")).toHaveText(
      labelNames,
    );

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("only creators and admins can delete songs", async ({
    page,
    browser,
  }) => {
    const songs: CreatedSong[] = [];
    for (const [owner, ownerState] of wishlistRoles) {
      const context = await browser.newContext({
        baseURL,
        storageState: ownerState,
      });
      try {
        const song = await createSongThroughApi(
          context.request,
          { title: `Medley Song ${owner} seen by ${role} ${testRunId}` },
          owner,
        );
        tools.songs.push(song);
        songs.push(song);
      } finally {
        await context.close();
      }
    }

    for (const song of songs) {
      await gotoHydrated(page, "/wishlist");
      const songRow = getSongRow(page, song.title);
      await expect(songRow).toBeVisible();
      await openSongDetails(page, songRow);
      const editForm = page.getByTestId("wishlist-song-edit-form");
      const editButton = page.getByTestId("wishlist-detail-edit");
      const deleteButton = page.getByTestId("wishlist-delete");
      if (role === "Admin" || role === song.role) {
        await expect(editForm).toHaveCount(0);
        await expect(editButton).toBeVisible();
        await expect(deleteButton).toBeVisible();
        await expect(page.getByTestId("wishlist-issue-close")).toBeVisible();
      } else {
        await expect(editForm).toHaveCount(0);
        await expect(editButton).toHaveCount(0);
        await expect(deleteButton).toHaveCount(0);
        await expect(page.getByTestId("wishlist-issue-close")).toHaveCount(0);
        await expect(page.getByTestId("wishlist-issue-status")).toBeVisible();
        const deniedDelete = await page
          .context()
          .request.post("/api/wishlist_delete", {
            form: { item_id: song.id },
          });
        expect(deniedDelete.ok()).toBe(false);
      }
    }
  });
});
