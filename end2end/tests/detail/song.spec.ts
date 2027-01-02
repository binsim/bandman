import { expect, test, type Page } from "@playwright/test";
import {
  ADMIN_FILE,
  MEMBER_FILE,
  gotoHydrated,
  reloadHydrated,
  waitForHydration,
} from "../helpers";
import {
  baseURL,
  createSong,
  deleteSong,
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
  showEarlierDiscussion,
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
    await expect(labelsPanel.locator(".category-badge")).toHaveCount(0);
    await expect(labelsPanel.locator(".label-badge")).toContainText(
      labelNames[0],
    );
    await expect(labelsPanel.locator(".label-badge")).toHaveCSS(
      "background-color",
      "rgb(37, 99, 235)",
    );

    await reloadHydrated(page);
    await expect(
      page.getByTestId("wishlist-song-labels-panel").locator(".label-badge"),
    ).toContainText(labelNames[0]);

    await toggleDetailLabel(page, labelIds[0]);
    await expect(labelsPanel).toHaveAttribute("aria-busy", "false");
    await expect(labelsPanel.getByRole("alert")).toBeHidden();
    await expect(labelsPanel.locator(".category-badge")).toHaveCount(0);
    await expect(labelsPanel.locator(".label-badge")).toHaveCount(0);
    await expect(labelsPanel.getByTestId("wishlist-labels-none")).toBeVisible();
    await reloadHydrated(page);
    await expect(
      page.getByTestId("wishlist-song-labels-panel").locator(".label-badge"),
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
    await expect(page.getByTestId("wishlist-issue-close")).toHaveText(
      /^(Reject|Ablehnen)$/,
    );
    await page.getByTestId("wishlist-issue-close").click();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Rejected|Abgelehnt/,
    );
    await expect(page.getByTestId("wishlist-issue-reopen")).toHaveText(
      /^(Reopen|Wieder öffnen)$/,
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
    await expect(page.getByTestId("wishlist-description-edited")).toHaveCount(
      0,
    );
    await page.getByTestId("wishlist-description-edit").click();
    await page
      .getByTestId("wishlist-description-input")
      .fill("Chorus, then outro");
    await page.getByTestId("wishlist-description-save").click();
    await expect(page.getByTestId("wishlist-description")).toContainText(
      "Chorus, then outro",
    );
    await expect(
      page.getByTestId("wishlist-discussion-panel"),
    ).not.toContainText(
      /changed the description|hat die Beschreibung geändert/,
    );
    await page.getByTestId("wishlist-description-edited").click();
    await expect(
      page.getByTestId("wishlist-description-history"),
    ).toContainText("Intro, then chorus");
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
            key: "Em",
          }
        : role === "Member"
          ? {
              title: "Schrei nach Liebe",
              artist: "Die Ärzte",
              key: "Dm",
            }
          : {
              title: "Atemlos durch die Nacht",
              artist: "Helene Fischer",
              key: "B",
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
    await songInformation.getByTestId("wishlist-key").selectOption("C");
    await songInformation.getByTestId("wishlist-key-major").click();
    await songInformation.getByTestId("wishlist-tempo").press("Enter");

    await expect(
      songInformation.getByTestId("wishlist-song-link"),
    ).toHaveAttribute("href", "https://example.com/song");
    await expect(songInformation.getByTestId("wishlist-song-tempo")).toHaveText(
      /128.*BPM/,
    );
    await expect(songInformation.getByTestId("wishlist-song-key")).toHaveText(
      "C",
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
    await showEarlierDiscussion(page);
    const categoryEvent = page
      .getByTestId("wishlist-discussion-panel")
      .getByTestId("wishlist-discussion-event");
    await expect(categoryEvent.locator(".detail-avatar")).toBeVisible();
    await expect(categoryEvent.locator("strong")).toBeVisible();
    await expect(
      categoryEvent.locator(".discussion-event-full .category-badge"),
    ).toHaveText([/Uncategorized|Ohne Kategorie/, categoryName]);
    await expect(categoryEvent).toContainText(/changed the category|geändert/);

    await page.getByTestId("wishlist-delete").click();
    await page.getByTestId("wishlist-confirm-delete").click();
  });

  test("several label changes stay in one history line", async ({ page }) => {
    const { labelIds, labelNames } = tools.fixtures();
    const dummyTitle = `Detail labels ${role} ${testRunId}`;
    await tools.openCreatedSongDetail(page, dummyTitle);

    await page.getByTestId("wishlist-label-picker-open").click();
    await page.getByTestId(`wishlist-label-${labelIds[0]}`).click();
    await expect(
      page.getByTestId("wishlist-song-labels-panel"),
    ).toHaveAttribute("aria-busy", "false");
    await page.getByTestId(`wishlist-label-${labelIds[1]}`).click();
    await expect(
      page.getByTestId("wishlist-song-labels-panel"),
    ).toHaveAttribute("aria-busy", "false");
    await page.keyboard.press("Escape");

    await showEarlierDiscussion(page);
    const labelEvent = page
      .getByTestId("wishlist-discussion-panel")
      .getByTestId("wishlist-discussion-event");
    await expect(labelEvent).toHaveCount(1);
    await expect(
      labelEvent.locator(".discussion-event-full .label-badge"),
    ).toHaveText(labelNames);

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
        const song = await createSong(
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

const pdfFile = {
  name: "score.pdf",
  mimeType: "application/pdf",
  buffer: Buffer.from("%PDF-1.4 discussion"),
};
const docxFile = {
  name: "notes.docx",
  mimeType:
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
  buffer: Buffer.from("PK\u0003\u0004discussion"),
};

test.describe("discussion", () => {
  test.use({ storageState: ADMIN_FILE });

  test("members can discuss a song and attach files", async ({
    page,
    browser,
  }) => {
    const title = `Discussion song ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, "/wishlist");
    await openSongDetails(page, getSongRow(page, title));
    const panel = page.getByTestId("wishlist-discussion-panel");
    await expect(panel).toBeVisible();
    await expect(panel).not.toContainText(
      /No discussion yet|Noch keine Diskussion/,
    );
    await expect(panel.getByTestId("wishlist-discussion-attach")).toHaveCount(
      0,
    );
    const filesPanel = page.getByTestId("wishlist-files-panel");
    await expect(filesPanel.getByTestId("wishlist-files-attach")).toBeVisible();
    await expect(filesPanel.getByTestId("wishlist-files-input")).toHaveClass(
      /sr-only/,
    );

    const composer = panel.locator("form.discussion-form").last();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Open|Offen/,
    );
    await composer.getByTestId("wishlist-discussion-input").fill("Hello band");
    await expect(page.getByTestId("wishlist-issue-close")).toHaveText(
      /Comment and reject|Kommentieren und ablehnen/,
    );
    await composer.getByTestId("wishlist-discussion-submit").click();
    const comment = panel.getByTestId("wishlist-discussion-comment").first();
    await expect(comment).toContainText("Hello band");
    await expect(comment.getByTestId("wishlist-comment-edited")).toHaveCount(0);
    await expect(comment.getByTestId("wishlist-comment-edit")).toBeVisible();
    await expect(comment.getByTestId("wishlist-comment-delete")).toBeVisible();
    const other = await browser.newContext({
      baseURL,
      storageState: MEMBER_FILE,
    });
    try {
      const otherPage = await other.newPage();
      await gotoHydrated(otherPage, `/song/${song.id}`);
      const otherComment = otherPage
        .getByTestId("wishlist-discussion-comment")
        .first();
      await expect(otherComment).toContainText("Hello band");
      await expect(
        otherComment.getByTestId("wishlist-comment-edit"),
      ).toHaveCount(0);
      await expect(
        otherComment.getByTestId("wishlist-comment-delete"),
      ).toHaveCount(0);
    } finally {
      await other.close();
    }
    await expect(comment.getByTestId("wishlist-thread-open")).toHaveCount(0);
    await expect(comment.locator(":scope > .detail-avatar")).toBeVisible();
    await expect(
      comment.locator(".detail-comment-header .detail-avatar"),
    ).toBeHidden();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /In progress|In Bearbeitung/,
    );
    await expect(
      comment.getByTestId("wishlist-discussion-replies-toggle"),
    ).toHaveCount(0);
    await expect(comment.getByTestId("wishlist-discussion-input")).toHaveCount(
      0,
    );
    await comment.getByTestId("wishlist-comment-reply-open").click();
    await comment.getByTestId("wishlist-comment-reply-close").click();
    await expect(comment.getByTestId("wishlist-discussion-input")).toHaveCount(
      0,
    );
    await comment.getByTestId("wishlist-comment-reply-open").click();

    await comment.getByTestId("wishlist-discussion-input").fill("A reply");
    await comment.getByTestId("wishlist-discussion-submit").click();
    const thread = panel.getByTestId("wishlist-discussion-thread").first();
    await expect(thread.getByTestId("wishlist-thread-open")).toHaveText(
      /Open|Offen/,
    );
    await expect(
      thread.getByTestId("wishlist-discussion-replies-toggle"),
    ).toContainText(/Collapse replies|Antworten einklappen/);
    await expect(thread.getByTestId("wishlist-discussion-comment")).toHaveCount(
      1,
    );
    await expect(thread.locator(":scope > .detail-avatar")).toBeVisible();
    await expect(panel).toContainText("A reply");
    await page.reload();
    await waitForHydration(page);
    await expect(thread.getByTestId("wishlist-discussion-comment")).toHaveCount(
      1,
    );
    await expect(
      thread.getByTestId("wishlist-discussion-replies-toggle"),
    ).toContainText(/Collapse replies|Antworten einklappen/);

    await thread.getByTestId("wishlist-discussion-replies-toggle").click();
    await expect(thread.getByTestId("wishlist-discussion-comment")).toHaveCount(
      0,
    );
    await expect(
      thread.getByTestId("wishlist-discussion-replies-toggle"),
    ).toContainText(/1 reply|1 Antwort/);
    await expect(thread.getByTestId("wishlist-discussion-input")).toHaveCount(
      0,
    );
    await thread.getByTestId("wishlist-discussion-replies-toggle").click();

    await thread.getByTestId("wishlist-comment-edit").first().click();
    await thread.getByTestId("wishlist-comment-edit-body").fill("Hello edited");
    await thread.getByTestId("wishlist-comment-edit-cancel").click();
    await expect(panel).toContainText("Hello band");
    await expect(panel).not.toContainText("Hello edited");
    await thread.getByTestId("wishlist-comment-edit").first().click();
    await thread.getByTestId("wishlist-comment-edit-body").fill("Hello edited");
    await thread.getByTestId("wishlist-comment-save").click();
    await expect(panel).toContainText("Hello edited");
    await expect(thread.getByTestId("wishlist-comment-edited")).toHaveText(
      /edited|bearbeitet/,
    );
    await thread.getByTestId("wishlist-comment-edited").click();
    await expect(thread.getByTestId("wishlist-comment-history")).toContainText(
      "Hello band",
    );
    await expect(
      thread.locator("header").getByTestId("wishlist-comment-reply-open"),
    ).toHaveCount(0);
    await thread.getByTestId("wishlist-comment-reply-open").click();
    await expect(thread.getByTestId("wishlist-discussion-input")).toBeVisible();
    await thread.getByTestId("wishlist-comment-reply-close").click();
    await expect(thread.getByTestId("wishlist-discussion-input")).toHaveCount(
      0,
    );
    await thread.getByTestId("wishlist-comment-reply-open").click();

    await composer.getByTestId("wishlist-discussion-input").fill("A thread");
    await composer.getByTestId("wishlist-discussion-more").click();
    await expect(
      composer.getByTestId("wishlist-discussion-comment-action"),
    ).toBeVisible();
    await expect(
      composer.getByTestId("wishlist-discussion-start-thread"),
    ).toBeVisible();
    await composer.getByTestId("wishlist-discussion-start-thread").click();
    const emptyThread = panel.getByTestId("wishlist-discussion-thread").nth(1);
    await expect(panel.getByTestId("wishlist-discussion-thread")).toHaveCount(
      2,
    );
    await expect(panel).toContainText("A thread");
    await expect(emptyThread.getByTestId("wishlist-thread-open")).toHaveText(
      /Open|Offen/,
    );
    await expect(
      emptyThread.getByTestId("wishlist-discussion-input"),
    ).toHaveCount(0);
    await emptyThread.getByTestId("wishlist-comment-reply-open").click();
    await expect(
      emptyThread.getByTestId("wishlist-discussion-input"),
    ).toBeVisible();
    await expect(page.getByTestId("wishlist-issue-open-threads")).toContainText(
      "2",
    );
    await expect(
      page.getByTestId("wishlist-issue-open-threads"),
    ).toHaveAttribute("aria-label", /2.*open threads|2.*offene Threads/);
    await expect(page.getByTestId("wishlist-issue-close")).toBeEnabled();
    await expect(page.getByTestId("wishlist-move-to-program")).toBeDisabled();
    await expect(page.getByTestId("wishlist-finish-more")).toBeDisabled();
    await expect(page.getByTestId("wishlist-finish-blocked")).toContainText(
      /All threads must be resolved|Alle Threads müssen geschlossen sein/,
    );
    await emptyThread
      .getByTestId("wishlist-discussion-input")
      .fill("Closing note");
    await emptyThread
      .locator("button.btn")
      .filter({ hasText: /Resolve thread|Thread schließen/ })
      .click();
    await expect(
      emptyThread.getByTestId("wishlist-thread-resolved"),
    ).toHaveText(/Resolved|Geschlossen/);
    await expect(emptyThread.getByTestId("wishlist-thread-open")).toHaveCount(
      0,
    );
    await emptyThread.getByTestId("wishlist-discussion-replies-toggle").click();
    await expect(panel).toContainText("Closing note");
    await expect(
      emptyThread.getByTestId("wishlist-thread-reopen"),
    ).toBeVisible();
    await emptyThread.getByTestId("wishlist-comment-reply-open").click();
    await expect(
      emptyThread.getByTestId("wishlist-discussion-submit"),
    ).toHaveText(/Reply|Antworten/);
    await expect(emptyThread.getByTestId("wishlist-thread-reopen")).toHaveCount(
      2,
    );
    await thread.getByTestId("wishlist-thread-resolve").first().click();
    await expect(thread.getByTestId("wishlist-thread-resolved")).toHaveText(
      /Resolved|Geschlossen/,
    );
    await expect(
      thread.getByTestId("wishlist-discussion-replies-toggle"),
    ).toContainText(/1 reply|1 Antwort/);
    await expect(page.getByTestId("wishlist-issue-open-threads")).toHaveCount(
      0,
    );
    await thread.getByTestId("wishlist-discussion-replies-toggle").click();
    await thread.getByTestId("wishlist-comment-reply-open").click();
    await expect(thread.getByTestId("wishlist-discussion-submit")).toHaveText(
      /Reply|Antworten/,
    );
    await expect(thread.getByTestId("wishlist-thread-reopen")).toHaveCount(2);
    await thread.getByTestId("wishlist-discussion-input").fill("Reopened");
    await thread.getByTestId("wishlist-discussion-submit").click();
    await expect(panel).toContainText("Reopened");
    await expect(page.getByTestId("wishlist-issue-open-threads")).toContainText(
      "1",
    );
    await expect(
      page.getByTestId("wishlist-issue-open-threads"),
    ).toHaveAttribute("aria-label", /1.*open thread|1.*offener Thread/);
    await thread.getByTestId("wishlist-thread-resolve").first().click();
    await expect(page.getByTestId("wishlist-issue-open-threads")).toHaveCount(
      0,
    );
    await expect(page.getByTestId("wishlist-move-to-program")).toBeEnabled();
    await expect(page.getByTestId("wishlist-finish-more")).toBeEnabled();
    await page.getByTestId("wishlist-finish-more").click();
    await expect(
      page.getByTestId("wishlist-create-medley-from-song"),
    ).toBeEnabled();
    await page.getByTestId("wishlist-finish-more").click();
    await expect(page.getByTestId("wishlist-finish-blocked")).toHaveCount(0);

    await filesPanel
      .getByTestId("wishlist-files-input")
      .setInputFiles([pdfFile, docxFile]);
    await expect(filesPanel.getByTestId("wishlist-files-item")).toHaveCount(2);

    const pdfLink = filesPanel.getByTestId("wishlist-files-item").filter({
      hasText: "score.pdf",
    });
    const href = await pdfLink.getAttribute("href");
    expect(href).toBeTruthy();
    const downloaded = await page.request.get(href!);
    expect(downloaded.ok()).toBeTruthy();
    expect(downloaded.headers()["content-disposition"]).toContain("score.pdf");
    expect(await downloaded.body()).toEqual(pdfFile.buffer);

    const anonymous = await browser.newContext({
      baseURL,
      storageState: { cookies: [], origins: [] },
    });
    try {
      const denied = await anonymous.request.get(href!);
      expect(denied.status()).toBe(401);
    } finally {
      await anonymous.close();
    }

    await thread.getByTestId("wishlist-comment-delete").first().click();
    await page.getByTestId("wishlist-comment-confirm-delete").click();
    await expect(panel).toContainText(/Comment deleted|Kommentar gelöscht/);

    await deleteSong(page.request, song.id);
  });

  test("commenting can reject and reopen a song", async ({ page }) => {
    const title = `Reject comment song ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, `/song/${song.id}`);
    const panel = page.getByTestId("wishlist-discussion-panel");
    const composer = panel.locator("form.discussion-form").last();

    await composer
      .getByTestId("wishlist-discussion-input")
      .fill("Passt nicht ins Programm");
    await expect(page.getByTestId("wishlist-issue-close")).toHaveText(
      /Comment and reject|Kommentieren und ablehnen/,
    );
    await page.getByTestId("wishlist-issue-close").click();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Rejected|Abgelehnt/,
    );
    await expect(panel).toContainText("Passt nicht ins Programm");
    await expect(composer.getByTestId("wishlist-discussion-input")).toHaveValue(
      "",
    );
    await expect(page.getByTestId("wishlist-issue-reopen")).toHaveText(
      /^(Reopen|Wieder öffnen)$/,
    );

    await composer
      .getByTestId("wishlist-discussion-input")
      .fill("Doch nochmal prüfen");
    await expect(page.getByTestId("wishlist-issue-reopen")).toHaveText(
      /Comment and reopen|Kommentieren und wieder öffnen/,
    );
    await page.getByTestId("wishlist-issue-reopen").click();
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Open|Offen|In progress|In Bearbeitung/,
    );
    await expect(panel).toContainText("Doch nochmal prüfen");
    await expect(composer.getByTestId("wishlist-discussion-input")).toHaveValue(
      "",
    );

    await deleteSong(page.request, song.id);
  });

  test("scrolling keeps the compact title and sidebar readable", async ({
    page,
  }) => {
    const title = `Sticky heading song ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, `/song/${song.id}`);
    const heading = page.getByTestId("wishlist-issue-heading");
    const panel = page.getByTestId("wishlist-discussion-panel");
    const composer = panel.locator("form.discussion-form").last();
    await expect(heading).not.toHaveClass(/is-stuck/);
    await expect(heading.locator(".detail-byline")).toBeVisible();

    for (let index = 1; index <= 8; index += 1) {
      await composer
        .getByTestId("wishlist-discussion-input")
        .fill(`Kommentar ${index}`);
      await composer.getByTestId("wishlist-discussion-submit").click();
      await expect(panel).toContainText(`Kommentar ${index}`);
    }
    await composer.getByTestId("wishlist-discussion-input").fill("Open thread");
    await composer.getByTestId("wishlist-discussion-more").click();
    await composer.getByTestId("wishlist-discussion-start-thread").click();
    await expect(page.getByTestId("wishlist-issue-open-threads")).toContainText(
      "1",
    );

    await page.evaluate(() => window.scrollTo(0, 0));
    const discussionTop = await panel.evaluate(
      (element) => element.getBoundingClientRect().top,
    );
    let stuckAt = 0;
    for (let y = 10; y <= 240; y += 10) {
      await page.evaluate((scrollY) => window.scrollTo(0, scrollY), y);
      if (
        await heading.evaluate((element) =>
          element.classList.contains("is-stuck"),
        )
      ) {
        stuckAt = y;
        break;
      }
    }
    expect(stuckAt).toBeGreaterThan(0);
    const discussionTopAfterStick = await panel.evaluate(
      (element) => element.getBoundingClientRect().top,
    );
    expect(
      Math.abs(discussionTopAfterStick - (discussionTop - stuckAt)),
    ).toBeLessThan(8);

    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    await expect(heading).toHaveClass(/is-stuck/);
    await expect(page.getByTestId("wishlist-issue-status")).toBeVisible();
    await expect(heading.locator("h1")).toHaveText(title);
    await expect(heading.locator(".detail-byline")).toBeHidden();
    await expect(
      heading.getByTestId("wishlist-issue-open-threads"),
    ).toHaveAttribute("aria-label", /1.*open thread|1.*offener Thread/);
    await expect(page.getByTestId("wishlist-files-panel")).toBeVisible();
    await expect(page.getByTestId("wishlist-move-to-program")).toBeVisible();

    await heading.getByTestId("wishlist-issue-open-threads").click();
    await expect(panel.locator("[data-open-thread='true']")).toBeInViewport();

    await deleteSong(page.request, song.id);
  });

  test("metadata changes appear in the discussion history", async ({
    page,
  }) => {
    const title = `History song ${testRunId}`;
    const renamed = `History renamed ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, `/song/${song.id}`);
    const panel = page.getByTestId("wishlist-discussion-panel");

    await page.getByTestId("wishlist-detail-edit").click();
    await page.getByTestId("add-song-name").fill(renamed);
    await page.getByTestId("add-song-name").press("Enter");
    await expect(panel.getByTestId("wishlist-discussion-event")).toContainText(
      title,
    );
    await expect(panel.getByTestId("wishlist-discussion-event")).toContainText(
      renamed,
    );
    await expect(panel.getByTestId("wishlist-discussion-event")).toContainText(
      /changed the title from|hat den Titel von/,
    );
    await page.getByTestId("wishlist-detail-edit").click();
    await page.getByTestId("add-song-name").fill(`${renamed} 2`);
    await page.getByTestId("add-song-name").press("Enter");
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /changed the title from|hat den Titel von/ }),
    ).toHaveCount(1);
    await expect(panel.getByTestId("wishlist-discussion-event")).toContainText(
      `${renamed} 2`,
    );
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .locator("time.discussion-time-full"),
    ).toHaveAttribute("title", /\d{2}\.\d{2}\.\d{4}, \d{2}:\d{2}/);

    await page.getByTestId("wishlist-issue-status").click();
    await page.getByTestId("wishlist-issue-status-in-progress").click();
    await expect(panel).toContainText(
      /changed the status from|hat den Status von/,
    );
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .locator(".discussion-event-full .detail-state"),
    ).toHaveText([/Open|Offen/, /In progress|In Bearbeitung/]);

    const songInformation = page.getByTestId("wishlist-song-information-panel");
    await songInformation.getByTestId("wishlist-song-information-add").click();
    await songInformation.getByTestId("wishlist-tempo").fill("120");
    await songInformation.getByTestId("wishlist-tempo").press("Enter");
    await expect(panel).toContainText(/120.*BPM/);
    await expect(panel).toContainText(/set the tempo to|hat das Tempo auf/);
    await expect(
      panel.locator(".discussion-event-full .badge.music-detail"),
    ).toContainText(/120.*BPM/);

    await songInformation
      .getByTestId("wishlist-song-tempo")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await songInformation.getByTestId("wishlist-tempo").fill("128");
    await songInformation.getByTestId("wishlist-tempo").press("Enter");
    await expect(songInformation.getByTestId("wishlist-song-tempo")).toHaveText(
      /128.*BPM/,
    );
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /set the tempo to|hat das Tempo auf/ }),
    ).toHaveCount(1);
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /set the tempo to|hat das Tempo auf/ })
        .locator(".discussion-event-full .badge.music-detail"),
    ).toHaveText([/128.*BPM/]);
    await expect(panel).not.toContainText(
      /changed the tempo from|hat das Tempo von/,
    );

    await songInformation.getByTestId("wishlist-song-information-add").click();
    await songInformation.getByTestId("wishlist-key").selectOption("C");
    await songInformation.getByTestId("wishlist-key-major").click();
    await songInformation.getByTestId("wishlist-key").press("Enter");
    await expect(panel).toContainText(/set the key to|hat die Tonart auf/);
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /set the key to|hat die Tonart auf/ })
        .locator(".discussion-event-full .badge.music-detail"),
    ).toHaveText(["C"]);

    await songInformation
      .getByTestId("wishlist-song-key")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await songInformation.getByTestId("wishlist-key").selectOption("G");
    await songInformation.getByTestId("wishlist-key-minor").click();
    await songInformation.getByTestId("wishlist-key").press("Enter");
    await expect(songInformation.getByTestId("wishlist-song-key")).toHaveText(
      "Gm",
    );
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /set the key to|hat die Tonart auf/ }),
    ).toHaveCount(1);
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /set the key to|hat die Tonart auf/ })
        .locator(".discussion-event-full .badge.music-detail"),
    ).toHaveText(["Gm"]);
    await expect(panel).not.toContainText(
      /changed the key from|hat die Tonart von/,
    );

    await songInformation
      .getByTestId("wishlist-song-tempo")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await songInformation.getByTestId("wishlist-tempo").fill("130");
    await songInformation.getByTestId("wishlist-tempo").press("Enter");
    await expect(songInformation.getByTestId("wishlist-song-tempo")).toHaveText(
      /130.*BPM/,
    );
    await expect(panel).toContainText(
      /changed the tempo from|hat das Tempo von/,
    );
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /changed the tempo from|hat das Tempo von/ })
        .locator(".discussion-event-full .badge.music-detail"),
    ).toHaveText([/128.*BPM/, /130.*BPM/]);

    await songInformation
      .getByTestId("wishlist-song-key")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await songInformation.getByTestId("wishlist-key").selectOption("D");
    await songInformation.getByTestId("wishlist-key-major").click();
    await songInformation.getByTestId("wishlist-key").press("Enter");
    await expect(panel).toContainText(
      /changed the key from|hat die Tonart von/,
    );
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /changed the key from|hat die Tonart von/ })
        .locator(".discussion-event-full .badge.music-detail"),
    ).toHaveText(["Gm", "D"]);

    await songInformation
      .getByTestId("wishlist-song-key")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await songInformation.getByTestId("wishlist-key-minor").click();
    await songInformation.getByTestId("wishlist-key").press("Enter");
    await expect(songInformation.getByTestId("wishlist-song-key")).toHaveText(
      "Dm",
    );
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /changed the key from|hat die Tonart von/ }),
    ).toHaveCount(1);
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .filter({ hasText: /changed the key from|hat die Tonart von/ })
        .locator(".discussion-event-full .badge.music-detail"),
    ).toHaveText(["Gm", "Dm"]);

    await songInformation
      .getByTestId("wishlist-song-key")
      .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
      .click();
    await songInformation.getByTestId("wishlist-key").selectOption("G");
    await songInformation.getByTestId("wishlist-key-minor").click();
    await songInformation.getByTestId("wishlist-key").press("Enter");
    await expect(songInformation.getByTestId("wishlist-song-key")).toHaveText(
      "Gm",
    );
    await expect(panel).not.toContainText(
      /changed the key from|hat die Tonart von/,
    );

    await deleteSong(page.request, song.id);
  });

  test("older discussion entries stay hidden until requested", async ({
    page,
  }) => {
    const title = `History earlier ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, `/song/${song.id}`);
    const panel = page.getByTestId("wishlist-discussion-panel");
    const composer = panel.locator("form.discussion-form").last();

    for (let index = 1; index <= 8; index += 1) {
      await composer
        .getByTestId("wishlist-discussion-input")
        .fill(`Kommentar ${index}`);
      await composer.getByTestId("wishlist-discussion-submit").click();
      await expect(panel).toContainText(`Kommentar ${index}`);
    }

    await expect(
      panel.getByTestId("wishlist-discussion-earlier"),
    ).toBeVisible();
    await expect(panel).toContainText("Kommentar 1");
    await expect(panel).not.toContainText("Kommentar 3");
    await expect(panel).toContainText("Kommentar 8");
    await showEarlierDiscussion(page);
    await expect(panel).toContainText("Kommentar 3");
    const hideToggles = panel.getByTestId("wishlist-discussion-earlier");
    await expect(hideToggles).toHaveCount(2);
    await hideToggles.last().click();
    await expect(panel).not.toContainText("Kommentar 3");
    await expect(panel).toContainText("Kommentar 8");
    await showEarlierDiscussion(page);
    await hideToggles.first().click();
    await expect(panel).not.toContainText("Kommentar 3");

    await deleteSong(page.request, song.id);
  });

  test("label changes keep the scroll position stable", async ({ page }) => {
    const title = `History label scroll ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, `/song/${song.id}`);
    const panel = page.getByTestId("wishlist-discussion-panel");
    const composer = panel.locator("form.discussion-form").last();
    for (let index = 1; index <= 8; index += 1) {
      await composer
        .getByTestId("wishlist-discussion-input")
        .fill(`Kommentar ${index}`);
      await composer.getByTestId("wishlist-discussion-submit").click();
      await expect(panel).toContainText(`Kommentar ${index}`);
    }

    await showEarlierDiscussion(page);
    await toggleFirstLabel(page);
    await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(2);

    await page.evaluate(() => window.scrollTo(0, 0));
    await toggleFirstLabel(page);
    await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(1);
    expect(await page.evaluate(() => window.scrollY)).toBe(0);

    await page.evaluate(() => window.scrollTo(0, 400));
    const middleBefore = await page.evaluate(() => window.scrollY);
    expect(middleBefore).toBeGreaterThan(0);
    await toggleFirstLabel(page);
    await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(2);
    expect(await page.evaluate(() => window.scrollY)).toBe(middleBefore);

    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    const before = await page.evaluate(() => ({
      scrollY: window.scrollY,
      maxScroll: document.documentElement.scrollHeight - window.innerHeight,
    }));
    expect(Math.abs(before.scrollY - before.maxScroll)).toBeLessThan(8);

    await toggleFirstLabel(page);
    await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(1);
    const afterRemove = await page.evaluate(() => ({
      scrollY: window.scrollY,
      maxScroll: document.documentElement.scrollHeight - window.innerHeight,
    }));
    expect(Math.abs(afterRemove.scrollY - afterRemove.maxScroll)).toBeLessThan(
      8,
    );

    await toggleFirstLabel(page);
    await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(2);
    const afterAdd = await page.evaluate(() => ({
      scrollY: window.scrollY,
      maxScroll: document.documentElement.scrollHeight - window.innerHeight,
    }));
    expect(Math.abs(afterAdd.scrollY - afterAdd.maxScroll)).toBeLessThan(8);

    await composer.getByTestId("wishlist-discussion-input").fill("Kommentar 9");
    await composer.getByTestId("wishlist-discussion-submit").click();
    await expect(panel).toContainText("Kommentar 9");
    const afterComment = await page.evaluate(() => ({
      scrollY: window.scrollY,
      maxScroll: document.documentElement.scrollHeight - window.innerHeight,
    }));
    expect(
      Math.abs(afterComment.scrollY - afterComment.maxScroll),
    ).toBeLessThan(8);

    await deleteSong(page.request, song.id);
  });

  test("label changes show the affected label in the history", async ({
    page,
  }) => {
    const title = `History label ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, `/song/${song.id}`);
    const panel = page.getByTestId("wishlist-discussion-panel");

    await page.getByTestId("wishlist-label-picker-open").click();
    await page
      .getByTestId("wishlist-label-picker-panel")
      .locator(".label-picker-option")
      .first()
      .click();
    await page.keyboard.press("Escape");
    await showEarlierDiscussion(page);
    await expect(panel.getByTestId("wishlist-discussion-event")).toContainText(
      /added|hinzugefügt/,
    );
    await expect(
      panel.getByTestId("wishlist-discussion-event"),
    ).not.toContainText(/the label|das Label|die Labels/);
    await expect(
      panel
        .getByTestId("wishlist-discussion-event")
        .locator(".discussion-event-full .label-badge"),
    ).toBeVisible();

    await page.getByTestId("wishlist-label-picker-open").click();
    await page
      .getByTestId("wishlist-label-picker-panel")
      .locator(".label-picker-option")
      .first()
      .click();
    await expect(
      page.getByTestId("wishlist-song-labels-panel"),
    ).toHaveAttribute("aria-busy", "false");
    await page.keyboard.press("Escape");
    await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(0);

    await deleteSong(page.request, song.id);
  });

  test("uploading a file moves an open song to in progress", async ({
    page,
  }) => {
    const title = `Upload status song ${testRunId}`;
    const song = await createSong(page.request, { title });
    await gotoHydrated(page, `/song/${song.id}`);
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /Open|Offen/,
    );
    await page.getByTestId("wishlist-files-input").setInputFiles(pdfFile);
    await expect(page.getByTestId("wishlist-files-item")).toHaveCount(1);
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /In progress|In Bearbeitung/,
    );
    await deleteSong(page.request, song.id);
  });
});

async function toggleFirstLabel(page: Page) {
  await page.getByTestId("wishlist-label-picker-open").click();
  await page
    .getByTestId("wishlist-label-picker-panel")
    .locator(".label-picker-option")
    .first()
    .evaluate((element: HTMLElement) => element.click());
  await expect(page.getByTestId("wishlist-song-labels-panel")).toHaveAttribute(
    "aria-busy",
    "false",
  );
  await page.keyboard.press("Escape");
}
