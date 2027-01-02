import { expect, test } from "@playwright/test";
import { gotoHydrated, reloadHydrated } from "../helpers";
import {
  createMedley,
  moveSongToCategory,
  testRunId,
  type CreatedSong,
} from "../wishlist-fixtures";
import { testWishlistRoles } from "../wishlist-support";
import {
  expectInCategory,
  getSongRow,
  visibleColumnDropPoint,
} from "../wishlist/ui";
import {
  openSongDetails,
  showEarlierDiscussion,
  toggleDetailLabel,
} from "./ui";

testWishlistRoles("medleys", { heavyCross: true }, (tools) => {
  const { role } = tools;

  test("song details can create a categorized medley", async ({ page }) => {
    const { categoryId, categoryName } = tools.fixtures();
    const sourceTitle = `Medley source ${role} ${testRunId}`;
    const addedTitle = `Medley addition ${role} ${testRunId}`;
    const sourceSong = await tools.createSong(page.request, {
      title: sourceTitle,
    });
    const added = await tools.createSong(page.request, { title: addedTitle });
    await moveSongToCategory(page.request, sourceSong.id, categoryId);
    await gotoHydrated(page, "/wishlist");
    const source = getSongRow(page, sourceTitle);
    await expect(source).toBeVisible();

    await openSongDetails(page, source);
    await page.getByTestId("wishlist-finish-more").click();
    await page.getByTestId("wishlist-create-medley-from-song").click();
    await expect(page.getByTestId("wishlist-medley-create")).toBeVisible();
    const medleyName = `Details medley ${role} ${testRunId}`;
    await page.getByTestId("medley-name-input").fill(medleyName);
    await page.getByTestId("wishlist-song-search").fill(addedTitle);
    await page.getByTestId(`wishlist-song-picker-${added.id}`).click();
    await page
      .getByTestId("wishlist-medley-create-description")
      .fill("Opener, then the second song.");
    await page
      .getByTestId("wishlist-medley-create-transition")
      .first()
      .fill("Direkt ins Riff.");
    await page.getByTestId("save-medley").click();

    const medley = page.getByTestId("wishlist-medley-detail");
    await expect(medley).toBeVisible();
    await expect(medley.locator(".medley-songs [data-song-name]")).toHaveCount(
      2,
    );
    await expect(page.getByTestId("wishlist-description")).toContainText(
      "Opener, then the second song.",
    );
    await expect(
      page.getByTestId("wishlist-medley-transition").first(),
    ).toContainText("Direkt ins Riff.");
    await expect(medley.locator('a[href^="/song/"]')).toHaveCount(0);
    await expect(
      page.getByTestId("wishlist-song-information-panel"),
    ).toHaveCount(0);
    await expect(page.getByTestId("wishlist-medley-song-info")).toHaveCount(2);
    await gotoHydrated(page, `/song/${sourceSong.id}`);
    await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
      /In a medley|Im Medley/,
    );
    await expect(page.getByTestId("wishlist-issue-medley")).toHaveText(
      medleyName,
    );
    await page.getByTestId("wishlist-issue-medley").click();
    await expect(page.getByTestId("wishlist-medley-detail")).toBeVisible();
    await page.getByRole("link", { name: "Back to wishlist" }).click();
    const boardMedley = page.locator(`[data-medley-name="${medleyName}"]`);
    await expectInCategory(page, boardMedley, categoryId, categoryName);
    await expect(boardMedley.getByTestId("wishlist-drag-handle")).toHaveCount(
      0,
    );
    await expect(boardMedley).toHaveCSS("user-select", "none");
    await expect(boardMedley).toHaveCSS("cursor", "pointer");
    await expect(
      boardMedley.locator(".medley-songs [data-testid='wishlist-item']"),
    ).toHaveCount(0);
    await expect(
      boardMedley.locator(".medley-songs [data-song-name]"),
    ).toHaveCount(2);
    await expect(boardMedley.locator(".medley-songs a")).toHaveCount(0);
    await expect(boardMedley.getByTestId("wishlist-move-category")).toHaveCount(
      0,
    );
    const uncategorized = page.locator('[data-category-id=""]');
    if (test.info().project.name === "mobile") {
      await boardMedley.getByTestId("wishlist-open-medley-details").click();
      await page.getByTestId("wishlist-detail-category").click();
      await page.getByTestId("wishlist-move-category-uncategorized").click();
      await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
        "Uncategorized",
      );
      await page.getByRole("link", { name: "Back to wishlist" }).click();
    } else {
      await boardMedley.evaluate((element) =>
        element.scrollIntoView({ block: "center", inline: "nearest" }),
      );
      const medleyStart = await boardMedley.boundingBox();
      const medleyLinkStart = await boardMedley
        .getByTestId("wishlist-open-medley-details")
        .boundingBox();
      const firstSong = boardMedley
        .locator(".medley-songs [data-song-name]")
        .first();
      const categoryGroups = page.locator(".wishlist-category-groups");
      const targetSongLink = uncategorized
        .getByTestId("wishlist-open-details")
        .first();
      const firstSongStart = await firstSong.boundingBox();
      const topbarBox = await page.getByTestId("topbar").boundingBox();
      if (!medleyStart || !medleyLinkStart || !firstSongStart || !topbarBox) {
        throw new Error("Could not measure medley drag source and target");
      }

      const startX = medleyLinkStart.x + medleyLinkStart.width / 2;
      const startY = medleyLinkStart.y + medleyLinkStart.height / 2;
      await page.mouse.move(startX, startY);
      await page.mouse.down();
      await page.mouse.move(startX + 24, startY, { steps: 2 });
      await expect(boardMedley).toHaveClass(/is-pointer-dragging/);
      await expect(categoryGroups).toHaveClass(/is-pointer-dragging/);
      await expect(categoryGroups).toHaveCSS("overflow-y", "visible");
      await expect(firstSong).not.toHaveClass(/is-pointer-dragging/);

      const medleyMoving = await boardMedley.boundingBox();
      const firstSongMoving = await firstSong.boundingBox();
      if (!medleyMoving || !firstSongMoving) {
        throw new Error("Could not measure the moving medley");
      }
      const medleyOffset = medleyMoving.x - medleyStart.x;
      const songOffset = firstSongMoving.x - firstSongStart.x;
      expect(medleyOffset).toBeGreaterThan(10);
      expect(Math.abs(songOffset - medleyOffset)).toBeLessThan(3);

      await page.mouse.move(
        topbarBox.x + topbarBox.width / 2,
        topbarBox.y + topbarBox.height / 2,
        { steps: 4 },
      );
      await expect(categoryGroups).toHaveClass(/is-pointer-dragging/);
      await expect(categoryGroups).toHaveCSS("overflow-x", "visible");
      await expect(categoryGroups).toHaveCSS("overflow-y", "visible");
      await expect(boardMedley).toHaveCSS("visibility", "visible");
      await expect(targetSongLink).toHaveCSS("pointer-events", "none");

      const dropPoint = await visibleColumnDropPoint(page, uncategorized);
      await page.mouse.move(dropPoint.x, dropPoint.y, { steps: 8 });
      await expect(uncategorized).toHaveClass(/is-pointer-drop-target/);
      await page.mouse.up();
      await expect(categoryGroups).not.toHaveClass(/is-pointer-dragging/);
      await expect(page).toHaveURL(/\/wishlist$/);
    }
    await expect(
      page.getByTestId("wishlist-category-group").filter({ has: boardMedley }),
    ).toHaveAttribute("data-category-id", "");
    await boardMedley.getByTestId("wishlist-open-medley-details").click();
    await expect(page).toHaveURL(/\/medley\//);
  });

  test("medley labels can be changed on the detail page", async ({ page }) => {
    const { categoryId, categoryName, labelIds, labelNames } = tools.fixtures();
    const medleySong = await tools.createSong(page.request, {
      title: `Medley label song ${role} ${testRunId}`,
    });
    const otherSong = await tools.createSong(page.request, {
      title: `Medley label partner ${role} ${testRunId}`,
    });
    await Promise.all([
      moveSongToCategory(page.request, medleySong.id, categoryId),
      moveSongToCategory(page.request, otherSong.id, categoryId),
    ]);
    const medleyName = `Detail medley labels ${role} ${testRunId}`;
    await createMedley(
      page.request,
      [medleySong.id, otherSong.id],
      medleyName,
      categoryId,
    );
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId("filter-all-songs").click();
    const medleyLine = page.locator(`[data-medley-name="${medleyName}"]`);
    await expect(medleyLine).toBeVisible();
    await expectInCategory(page, medleyLine, categoryId, categoryName);
    await medleyLine.getByTestId("wishlist-open-medley-details").click();
    await expect(page.getByTestId("wishlist-medley-detail")).toBeVisible();
    await page.getByTestId("wishlist-detail-category").click();
    await expect(
      page.getByTestId("wishlist-move-category-popup"),
    ).toBeVisible();
    await page.mouse.click(24, 240);
    await expect(page.getByTestId("wishlist-move-category-popup")).toBeHidden();
    await expect(page.getByTestId("wishlist-labels-none")).toBeVisible();
    await page.getByTestId("wishlist-labels-none").click();
    await expect(page.getByTestId("wishlist-label-picker-panel")).toBeVisible();
    await page.mouse.click(24, 240);
    await expect(page.getByTestId("wishlist-label-picker-panel")).toBeHidden();
    await page.getByTestId("wishlist-labels-none").click();
    await expect(page.getByTestId("wishlist-label-picker-panel")).toBeVisible();
    await page.keyboard.press("Escape");
    await toggleDetailLabel(page, labelIds[1]);
    await expect(
      page.getByTestId("wishlist-song-labels-panel"),
    ).toHaveAttribute("aria-busy", "false");
    await expect(
      page.getByTestId("wishlist-song-labels-panel").locator(".label-badge"),
    ).toHaveText(labelNames[1]);
    await reloadHydrated(page);
    await expect(
      page.getByTestId("wishlist-song-labels-panel").locator(".label-badge"),
    ).toHaveText(labelNames[1]);
  });

  test("modifying medley is possible", async ({ page }) => {
    const editMedleyName = `Edit medley ${role} ${testRunId}`;
    const medleySongs: CreatedSong[] = [];
    for (const index of [1, 2, 3]) {
      medleySongs.push(
        await tools.createSong(page.request, {
          title: `Medley edit candidate ${role} ${testRunId} ${Date.now()} ${index}`,
          artist: "Band",
          link: "",
          tempo: "",
          musical_key: "",
        }),
      );
    }
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId("filter-all-songs").click();
    await page.getByTestId("wishlist-create-medley").click();
    await expect(page.getByTestId("wishlist-medley-create")).toBeVisible();
    const createMedleyForm = page.getByTestId("wishlist-medley-create-form");
    await page.getByTestId("medley-name-input").fill(editMedleyName);
    for (const song of medleySongs) {
      await page.getByTestId("wishlist-song-search").fill(song.title);
      await createMedleyForm
        .getByTestId(`wishlist-song-picker-${song.id}`)
        .click();
    }
    await createMedleyForm.getByTestId("save-medley").click();

    const medleyLine = page.getByTestId("wishlist-medley-detail");
    await expect(medleyLine).toBeVisible();
    const medleyEditButton = page.getByTestId("medley-edit-button");
    const medleyDeleteButton = page.getByTestId("medley-delete-button");
    const medleySaveButton = page.getByTestId("medley-save-button");
    const medleyCancelButton = page.getByTestId("medley-cancel-button");

    await expect(medleyEditButton).toBeVisible();
    await expect(medleyDeleteButton).toBeVisible();
    await medleyEditButton.click();
    await page
      .getByTestId("wishlist-medley-create-transition")
      .first()
      .fill("Keep this pair");
    await medleySaveButton.click();
    await expect(
      page.getByTestId("wishlist-medley-transition").first(),
    ).toContainText("Keep this pair");
    await expect(page.getByTestId("wishlist-description-edited")).toBeVisible();
    await showEarlierDiscussion(page);
    await expect(
      page.getByTestId("wishlist-discussion-panel"),
    ).not.toContainText(/changed the songs|Songs im Medley/);
    await page.getByTestId("wishlist-description-edited").click();
    await expect(
      page.getByTestId("wishlist-description-history"),
    ).toContainText(medleySongs[0].title);
    await page.getByTestId("wishlist-description-edited").click();
    await expect(
      page.getByTestId("wishlist-song-information-panel"),
    ).toHaveCount(0);
    await expect(medleyLine.locator('a[href^="/song/"]')).toHaveCount(0);

    const renamedMedley = `${editMedleyName} renamed`;
    await page.getByTestId("wishlist-detail-edit").click();
    await page
      .getByTestId("medley-name-edit")
      .fill(`${editMedleyName} cancelled`);
    await page.getByTestId("medley-name-edit").press("Escape");
    await expect(page.getByTestId("wishlist-open-medley-details")).toHaveText(
      editMedleyName,
    );
    await page.getByTestId("wishlist-detail-edit").click();
    await page.getByTestId("medley-name-edit").fill(renamedMedley);
    await page
      .locator(".medley-songs-panel > .detail-comment-header strong")
      .click();
    await expect(page.getByTestId("wishlist-open-medley-details")).toHaveText(
      renamedMedley,
    );

    const songInfo = medleyLine.locator(
      `[data-song-name="${medleySongs[0].title}"]`,
    );
    await songInfo.locator("h3").click();
    await expect(
      page.getByTestId("wishlist-medley-song-edit-form"),
    ).toHaveCount(0);

    await medleyEditButton.click();
    const songEditItem = page.locator(
      `.medley-edit-item[data-song-name="${medleySongs[0].title}"]`,
    );
    const songEditForm = songEditItem.getByTestId(
      "wishlist-medley-song-edit-form",
    );
    await expect(songEditForm).toBeVisible();
    await expect(
      songEditForm.getByTestId("wishlist-song-lookup-features"),
    ).toBeEnabled();
    await songEditForm.getByTestId("wishlist-song-lookup-features").click();
    await expect(songEditForm).toBeVisible();
    await reloadHydrated(page);
    await medleyEditButton.click();
    await expect(songEditForm).toBeVisible();
    await songEditForm.getByTestId("wishlist-tempo").fill("110");
    await songEditForm.getByTestId("wishlist-key").selectOption("C");
    await songEditForm.getByTestId("wishlist-key-major").click();
    await songEditForm.getByTestId("wishlist-tempo").press("Enter");
    await medleySaveButton.click();
    await expect(songInfo.getByTestId("wishlist-song-tempo")).toHaveText(
      /110.*BPM/,
    );
    await expect(songInfo.getByTestId("wishlist-song-key")).toHaveText("C");
    await expect(songInfo.getByTestId("wishlist-feedback-popup")).toBeVisible();

    await medleyEditButton.click();
    await expect(songEditForm).toBeVisible();
    await songEditForm.getByTestId("wishlist-song-lookup-features").click();
    await expect(songEditForm).toBeVisible();
    await songEditForm.getByTestId("wishlist-tempo").press("Escape");
    await expect(songEditForm.getByTestId("wishlist-tempo")).toHaveValue("110");
    await medleyCancelButton.click();
    await expect(songInfo.getByTestId("wishlist-song-tempo")).toHaveText(
      /110.*BPM/,
    );
    await expect(songInfo.getByTestId("wishlist-song-key")).toHaveText("C");
    await expect(songInfo.getByTestId("wishlist-feedback-popup")).toBeVisible();

    const originalSongTitle = medleySongs[0].title;
    const renamedSongTitle = `${originalSongTitle} renamed`;
    await medleyEditButton.click();
    await songEditForm.getByTestId("add-song-name").fill(renamedSongTitle);
    await songEditForm.getByTestId("add-song-name").press("Escape");
    await expect(songEditForm.getByTestId("add-song-name")).toHaveValue(
      originalSongTitle,
    );
    await songEditForm.getByTestId("add-song-name").fill(renamedSongTitle);
    await songEditForm.getByTestId("add-song-name").press("Enter");
    await medleySaveButton.click();
    await expect(
      medleyLine.locator(`[data-song-name="${renamedSongTitle}"] h3`),
    ).toHaveText(renamedSongTitle);
    await medleyEditButton.click();
    const renamedSongForm = page
      .locator(`.medley-edit-item[data-song-name="${renamedSongTitle}"]`)
      .getByTestId("wishlist-medley-song-edit-form");
    await renamedSongForm.getByTestId("add-song-name").fill(originalSongTitle);
    await renamedSongForm.getByTestId("add-song-name").press("Enter");
    await medleySaveButton.click();
    await expect(
      medleyLine.locator(`[data-song-name="${originalSongTitle}"] h3`),
    ).toHaveText(originalSongTitle);

    await medleyEditButton.click();
    await expect(medleySaveButton).toBeVisible();
    await expect(medleyCancelButton).toBeVisible();
    await medleyCancelButton.click();

    await medleyEditButton.click();

    const editRows = page.locator(".medley-edit-item");
    await expect
      .poll(async () =>
        editRows.evaluateAll((rows) =>
          rows.map((row) => row.getAttribute("data-song-name")),
        ),
      )
      .toEqual(medleySongs.map((song) => song.title));

    const getMedleyEditSong = (title: string) =>
      page.locator(`.medley-edit-item[data-song-name="${title}"]`);
    const firstSong = getMedleyEditSong(medleySongs[0].title);
    const secondSong = getMedleyEditSong(medleySongs[1].title);
    const thirdSong = getMedleyEditSong(medleySongs[2].title);

    const dragSong = async (
      from: ReturnType<typeof getMedleyEditSong>,
      to: ReturnType<typeof getMedleyEditSong>,
    ) => {
      const handle = from.getByTestId("medley-drag-song-handle");
      const fromBox = await handle.boundingBox();
      const toBox = await to.boundingBox();
      if (!fromBox || !toBox) {
        throw new Error("Could not measure medley drag handles");
      }
      await page.mouse.move(
        fromBox.x + fromBox.width / 2,
        fromBox.y + fromBox.height / 2,
      );
      await page.mouse.down();
      const movingDown = toBox.y > fromBox.y;
      await page.mouse.move(
        toBox.x + toBox.width / 2,
        movingDown
          ? toBox.y + toBox.height * 0.75
          : toBox.y + toBox.height * 0.25,
        { steps: 8 },
      );
      await page.mouse.up();
    };

    if (await firstSong.getByTestId("medley-drag-song-handle").isVisible()) {
      await secondSong
        .getByTestId("medley-drag-song-handle")
        .scrollIntoViewIfNeeded();
      await dragSong(secondSong, firstSong);
      await expect
        .poll(async () =>
          editRows.evaluateAll((rows) =>
            rows.map((row) => row.getAttribute("data-song-name")),
          ),
        )
        .toEqual([
          medleySongs[1].title,
          medleySongs[0].title,
          medleySongs[2].title,
        ]);
      await getMedleyEditSong(medleySongs[0].title)
        .getByTestId("medley-drag-song-handle")
        .scrollIntoViewIfNeeded();
      await dragSong(
        getMedleyEditSong(medleySongs[0].title),
        getMedleyEditSong(medleySongs[2].title),
      );
    } else {
      await secondSong.getByTestId("medley-move-song-up").click();
      await expect
        .poll(async () =>
          editRows.evaluateAll((rows) =>
            rows.map((row) => row.getAttribute("data-song-name")),
          ),
        )
        .toEqual([
          medleySongs[1].title,
          medleySongs[0].title,
          medleySongs[2].title,
        ]);
      await getMedleyEditSong(medleySongs[0].title)
        .getByTestId("medley-move-song-down")
        .click();
    }
    await expect
      .poll(async () =>
        editRows.evaluateAll((rows) =>
          rows.map((row) => row.getAttribute("data-song-name")),
        ),
      )
      .toEqual([
        medleySongs[1].title,
        medleySongs[2].title,
        medleySongs[0].title,
      ]);

    await getMedleyEditSong(medleySongs[2].title)
      .getByTestId("medley-remove-song-button")
      .click();
    await expect
      .poll(async () =>
        editRows.evaluateAll((rows) =>
          rows.map((row) => row.getAttribute("data-song-name")),
        ),
      )
      .toEqual([medleySongs[1].title, medleySongs[0].title]);
    await medleySaveButton.click();
    await expect(
      medleyLine.locator(".medley-songs [data-song-name]"),
    ).toHaveCount(2);
    await expect(medleyLine.locator(".medley-songs h3")).toHaveText([
      medleySongs[1].title,
      medleySongs[0].title,
    ]);
    await expect(medleyLine.locator(".medley-songs")).toContainText(
      "Keep this pair",
    );
    await expect(
      medleyLine.locator(`[data-song-name="${medleySongs[2].title}"]`),
    ).toHaveCount(0);
    await showEarlierDiscussion(page);
    await expect(page.getByTestId("wishlist-discussion-panel")).toContainText(
      /changed the songs|Songs im Medley/,
    );

    const additionalSong = tools.heavyCross();
    await medleyEditButton.click();
    await page.getByTestId("wishlist-song-search").fill(additionalSong.title);
    await page.getByTestId(`wishlist-song-picker-${additionalSong.id}`).click();
    await medleySaveButton.click();
    await expect(
      medleyLine.locator(".medley-songs [data-song-name]"),
    ).toHaveCount(3);

    const createdInMedley = `Medley created song ${role} ${testRunId} ${Date.now()}`;
    await medleyEditButton.click();
    await page.getByTestId("wishlist-song-search").fill(createdInMedley);
    await page.getByTestId("medley-create-song-button").click();
    await page.getByTestId("medley-new-song-title").fill(createdInMedley);
    await page.getByTestId("medley-new-song-artist").fill("New Artist");
    await page.getByTestId("medley-new-song-save").click();
    const createdInMedleyRow = page.locator(
      `.medley-edit-item[data-song-name="${createdInMedley}"]`,
    );
    await expect(createdInMedleyRow).toBeVisible();
    const createdInMedleyId = await createdInMedleyRow.getAttribute(
      "data-medley-edit-song-id",
    );
    if (!createdInMedleyId) {
      throw new Error("Created medley song has no data-medley-edit-song-id");
    }
    tools.songs.push({ id: createdInMedleyId, title: createdInMedley });
    await medleySaveButton.click();
    await expect(
      medleyLine.locator(".medley-songs [data-song-name]"),
    ).toHaveCount(4);

    await medleyDeleteButton.click();
    const deleteDialog = page.getByRole("dialog");
    await expect(deleteDialog).toBeVisible();
    await deleteDialog.getByTestId("medley-cancel-delete-button").click();
    await expect(deleteDialog).toBeHidden();
    await expect(medleyLine).toBeVisible();
    await expect(
      medleyLine.locator(".medley-songs [data-song-name]"),
    ).toHaveCount(4);

    await medleyDeleteButton.click();
    await expect(deleteDialog).toBeVisible();
    await deleteDialog.getByTestId("medley-confirm-delete-button").click();
    await expect(page).toHaveURL(/\/wishlist$/);
    await expect(
      page.locator(`[data-medley-name="${renamedMedley}"]`),
    ).toHaveCount(0);
    await expect(getSongRow(page, medleySongs[0].title)).toBeVisible();
    await expect(getSongRow(page, medleySongs[1].title)).toBeVisible();
    await expect(getSongRow(page, medleySongs[2].title)).toBeVisible();
    await expect(getSongRow(page, createdInMedley)).toBeVisible();
  });
});
