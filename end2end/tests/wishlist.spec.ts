import { test, expect, Locator, Page } from "@playwright/test";
import { gotoHydrated } from "./helpers";
import {
  CreatedSong,
  RoleFixtures,
  createSong,
  deleteSong,
  ensureAllRoleFixtures,
  ensureRoleFixtures,
  testRunId,
  wishlistRoles,
} from "./wishlist-fixtures";

const WISHLIST_DUPLICATE_WARNING_ERROR = "wishlist-duplicate-warning";

function getSongRow(page: Page, songTitle: string): Locator {
  return page.locator(`[data-song-name="${songTitle}"]`).locator("xpath=..");
}

test.describe("No user logged in", () => {
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/wishlist");
  });

  test("page should not be accessible", async ({ page }) => {
    await expect(
      page
        .getByRole("main")
        .getByRole("link", { name: /^(Anmelden|Log in)$/i }),
    ).toBeVisible();
  });
});

test.describe("Wishlist", () => {
  for (const [role, storageState] of wishlistRoles) {
    test.describe(`${role} user logged in`, () => {
      let fixtures: RoleFixtures;
      let titleInput: Locator;
      let artistInput: Locator;
      let linkInput: Locator;
      let tempoInput: Locator;
      let musicalKeyInput: Locator;
      let addSongButton: Locator;

      test.use({ storageState });
      test.beforeEach(async ({ browser, page }) => {
        fixtures = await ensureRoleFixtures(browser, role);
        await gotoHydrated(page, "/wishlist");

        titleInput = page.getByTestId("add-song-name");
        artistInput = page.getByTestId("wishlist-artist");
        linkInput = page.getByTestId("wishlist-link");
        tempoInput = page.getByTestId("wishlist-tempo");
        musicalKeyInput = page.getByTestId("wishlist-key");
        addSongButton = page.getByTestId("create-song");
      });

      test("Add song is well formatted", async ({ page }) => {
        await expect(titleInput).toBeVisible();
        await expect(titleInput).toHaveAttribute("required");
        await expect(artistInput).toBeVisible();
        await expect(linkInput).toBeVisible();
        await expect(tempoInput).toBeVisible();
        await expect(musicalKeyInput).toBeVisible();
        await expect(addSongButton).toBeVisible();
        await expect(addSongButton).toBeEnabled();

        await expect(
          page.getByTestId(WISHLIST_DUPLICATE_WARNING_ERROR),
        ).toBeHidden();
      });

      test("Add song shows warning for same title", async ({ page }) => {
        await titleInput.fill(fixtures.heavyCross.title);
        await expect(
          page.getByTestId(WISHLIST_DUPLICATE_WARNING_ERROR),
        ).toBeVisible();
        await expect(addSongButton).toBeEnabled();
      });

      test("Add song disabeled when song already in wishlist", async ({
        page,
      }) => {
        await titleInput.fill(fixtures.heavyCross.title);
        await artistInput.fill("Gossip");
        await expect(
          page.getByTestId(WISHLIST_DUPLICATE_WARNING_ERROR),
        ).toBeVisible();
        await expect(addSongButton).toBeDisabled();
      });

      test("Adding song is possible", async ({ page }) => {
        const title = `TestSong ${role} ${testRunId}`;
        await titleInput.fill(title);
        await artistInput.fill("TestInterpret");
        await addSongButton.click();

        const songline = getSongRow(page, title);
        await songline.getByTestId("wishlist-edit").click();
        await songline.getByTestId("wishlist-delete").click();
        await songline.getByTestId("wishlist-confirm-delete").click();
      });

      test("Wishlist item is well formatted", async ({ page }) => {
        const line = getSongRow(page, fixtures.heavyCross.title);

        await expect(
          line.getByRole("heading", { name: fixtures.heavyCross.title }),
        ).toBeVisible();
        await expect(line.getByText("Gossip")).toBeVisible();
        await expect(line.getByText("⁨120⁩ BPM")).toBeVisible();
        await expect(
          line.locator("span").filter({ hasText: "C major" }),
        ).toBeVisible();
        await expect(
          line.getByRole("link", { name: "Heavy Cross" }),
        ).toBeVisible();

        await expect(line.getByTestId("wishlist-edit")).toBeVisible();
        await expect(line.getByTestId("wishliste-feedback-edit")).toBeVisible();
      });

      test("Adding feedback is possible", async ({ page }) => {
        const line = getSongRow(page, fixtures.heavyCross.title);
        await line.getByTestId("wishliste-feedback-edit").click();

        const feedbackForm = line.getByTestId("wishlist-feedback-popup");
        const feedbackSelect = feedbackForm.getByTestId(
          "wishlist-feedback-select",
        );
        const feedbackSubmit = feedbackForm.getByTestId(
          "wishlist-feedback-save",
        );

        await expect(feedbackForm).toBeVisible();
        await expect(feedbackSelect).toBeVisible();
        await expect(feedbackSubmit).toBeVisible();
        await expect(feedbackSubmit).toBeDisabled();

        await feedbackSelect.selectOption("song");
        await expect(feedbackSubmit).toBeEnabled();
        await feedbackSubmit.click();

        await page.getByTestId("filter-feedback-needed").click();
        await expect(line).toBeHidden();

        await page.getByTestId("filter-all-songs").click();
        await expect(line).toBeVisible();

        await line.getByTestId("wishliste-feedback-edit").click();
        await expect(feedbackSubmit).toBeEnabled();
      });

      test("Editing song is possible", async ({ page }) => {
        const title = `Dummy Title ${role} ${testRunId}`;
        await titleInput.fill(title);
        await addSongButton.click();

        const songLine = getSongRow(page, title);
        const editButton = songLine.getByTestId("wishlist-edit");
        await editButton.click();

        const editForm = songLine.getByTestId("edit-song-form");
        await expect(editForm).toBeVisible();

        const songArtistInputField = editForm.getByTestId("wishlist-artist");
        const saveButton = editForm.getByTestId("wishlist-save-edit");
        const cancelButton = editForm.getByTestId("wishlist-cancel-edit");
        const deleteButton = editForm.getByTestId("wishlist-delete");

        await expect(editForm.getByTestId("add-song-name")).toBeVisible();
        await expect(songArtistInputField).toBeVisible();
        await expect(editForm.getByTestId("wishlist-link")).toBeVisible();
        await expect(editForm.getByTestId("wishlist-tempo")).toBeVisible();
        await expect(editForm.getByTestId("wishlist-key")).toBeVisible();
        await expect(saveButton).toBeVisible();
        await expect(cancelButton).toBeVisible();
        await expect(deleteButton).toBeVisible();

        await songArtistInputField.fill("Dummy Artist");
        await saveButton.click();

        await expect(songLine.getByText("Dummy Artist")).toBeVisible();

        await editButton.click();
        await songArtistInputField.fill("Dummy Interpret");

        await cancelButton.click();
        await expect(songLine.getByText("Dummy Artist")).toBeVisible();
        await expect(songLine.getByText("Dummy Interpret")).toBeHidden();

        await editButton.click();
        await deleteButton.click();
        const deletePopup = songLine.getByTestId("delete-confirmation-popup");

        await expect(deletePopup).toBeVisible();
        await expect(deletePopup).toContainText(title);
        const popupCancelButton = deletePopup.getByTestId(
          "wishlist-cancel-delete",
        );
        const popupDeleteButton = deletePopup.getByTestId(
          "wishlist-confirm-delete",
        );

        await expect(popupCancelButton).toBeVisible();
        await expect(popupDeleteButton).toBeVisible();
        await popupCancelButton.click();

        await expect(editForm).toBeVisible();
        await deleteButton.click();
        await popupDeleteButton.click();

        await expect(songLine).toBeHidden();
      });

      test("only creators and admins can delete songs", async ({
        browser,
        page,
      }) => {
        const allFixtures = await ensureAllRoleFixtures(browser);
        await gotoHydrated(page, "/wishlist");
        const createdSongs = allFixtures.flatMap((entry) => entry.medleySongs);

        for (const song of createdSongs) {
          if (!song.role) continue;

          const songRow = getSongRow(page, song.title);
          await expect(songRow).toBeVisible();
          await songRow.getByTestId("wishlist-edit").click();

          const deleteButton = songRow.getByTestId("wishlist-delete");
          if (role === "Admin" || role === song.role) {
            await expect(deleteButton).toBeVisible();
          } else {
            await expect(deleteButton).toBeHidden();
            const deniedDelete = await page
              .context()
              .request.post("/api/wishlist_delete", {
                form: { item_id: song.id },
              });
            expect(deniedDelete.ok()).toBe(false);
          }
          await songRow.getByTestId("wishlist-cancel-edit").click();
        }
      });

      test("adding songs to medley is possible", async ({ page }) => {
        const medleySongs: CreatedSong[] = [];
        for (const index of [1, 2, 3]) {
          medleySongs.push(
            await createSong(
              page.request,
              { title: `Medley candidate ${role} ${index} ${testRunId}` },
              role,
            ),
          );
        }
        await gotoHydrated(page, "/wishlist");

        const createMedleyButton = page.getByTestId("wishlist-create-medley");
        await expect(createMedleyButton).toBeVisible();
        await createMedleyButton.click();

        const createMedleyForm = page.getByTestId(
          "wishlist-medley-create-form",
        );
        await expect(createMedleyForm).toBeVisible();
        const medleyNameInput =
          createMedleyForm.getByTestId("medley-name-input");
        const saveMedleyButton = createMedleyForm.getByTestId("save-medley");
        const cancelMedleyButton =
          createMedleyForm.getByTestId("cancel-medley");
        await expect(medleyNameInput).toBeVisible();
        await expect(saveMedleyButton).toBeDisabled();
        await expect(cancelMedleyButton).toBeEnabled();

        await getSongRow(page, medleySongs[0].title)
          .getByTestId("song-added-to-medley-cb")
          .setChecked(true);
        await getSongRow(page, medleySongs[1].title)
          .getByTestId("song-added-to-medley-cb")
          .setChecked(true);
        await expect(saveMedleyButton).toBeDisabled();
        const medleyName = `Test Medley ${role} ${testRunId}`;
        await medleyNameInput.fill(medleyName);
        await expect(saveMedleyButton).toBeEnabled();

        await getSongRow(page, medleySongs[2].title)
          .getByTestId("song-added-to-medley-cb")
          .setChecked(true);

        await saveMedleyButton.click();
        const medleyLine = page.locator(`[data-medley-name="${medleyName}"]`);
        await expect(medleyLine).toBeVisible();

        await medleyLine.getByTestId("medley-manage-button").click();
        await medleyLine.getByTestId("medley-delete-button").click();
        await medleyLine.getByTestId("medley-confirm-delete-button").click();
        await expect(medleyLine).toHaveCount(0);
        for (const song of medleySongs) {
          await deleteSong(page.request, song.id);
        }
      });

      test("modifying medley is possible", async ({ page }) => {
        const medleySongs: CreatedSong[] = [];
        for (const index of [1, 2, 3]) {
          medleySongs.push(
            await createSong(
              page.request,
              {
                title: `Medley candidate ${role} edit ${index} ${testRunId}`,
              },
              role,
            ),
          );
        }
        const medleyName = `Edit Medley ${role} ${testRunId}`;
        await gotoHydrated(page, "/wishlist");
        await page.getByTestId("wishlist-create-medley").click();
        const createMedleyForm = page.getByTestId(
          "wishlist-medley-create-form",
        );
        await createMedleyForm
          .getByTestId("medley-name-input")
          .fill(medleyName);
        for (const song of medleySongs) {
          await getSongRow(page, song.title)
            .getByTestId("song-added-to-medley-cb")
            .setChecked(true);
        }
        await createMedleyForm.getByTestId("save-medley").click();

        const medleyLine = page.locator(`[data-medley-name="${medleyName}"]`);
        const medleyManageButton = medleyLine.getByTestId(
          "medley-manage-button",
        );
        const medleyEditButton = medleyLine.getByTestId("medley-edit-button");
        const medleyDeleteButton = medleyLine.getByTestId(
          "medley-delete-button",
        );
        const medleySaveButton = medleyLine.getByTestId("medley-save-button");
        const medleyCancelButton = medleyLine.getByTestId(
          "medley-cancel-button",
        );

        await expect(medleyManageButton).toBeVisible();
        await medleyManageButton.click();

        await expect(medleyEditButton).toBeVisible();
        await expect(medleyDeleteButton).toBeVisible();

        const outsideTarget = page.locator("#wishlist-list-title");
        if (test.info().project.name === "mobile") {
          await outsideTarget.tap();
        } else {
          await outsideTarget.click();
        }
        await expect(medleyEditButton).toBeHidden();
        await expect(medleyDeleteButton).toBeHidden();

        await medleyManageButton.click();
        await medleyEditButton.click();
        const medleyNameInput = medleyLine.getByTestId("medley-name-edit");
        await expect(medleyNameInput).toBeVisible();
        await expect(medleySaveButton).toBeVisible();
        await expect(medleyCancelButton).toBeVisible();

        await medleyNameInput.fill("Another Name");
        await medleyCancelButton.click();

        await medleyManageButton.click();
        await medleyEditButton.click();

        const editRows = medleyLine.locator(".wishlist-medley-edit-row h3");
        await expect(editRows).toHaveText(
          medleySongs.map((song) => song.title),
        );

        const firstSong = getSongRow(page, medleySongs[0].title);
        const secondSong = getSongRow(page, medleySongs[1].title);
        const thirdSong = getSongRow(page, medleySongs[2].title);
        await expect(
          firstSong.getByTestId("medley-move-song-up-button"),
        ).toBeDisabled();
        await expect(
          thirdSong.getByTestId("medley-move-song-down-button"),
        ).toBeDisabled();

        await secondSong.getByTestId("medley-move-song-up-button").click();
        await expect(editRows).toHaveText([
          medleySongs[1].title,
          medleySongs[0].title,
          medleySongs[2].title,
        ]);
        await firstSong.getByTestId("medley-move-song-down-button").click();
        await expect(editRows).toHaveText([
          medleySongs[1].title,
          medleySongs[2].title,
          medleySongs[0].title,
        ]);

        await thirdSong.getByTestId("song-added-to-medley-cb").click();
        await expect(editRows).toHaveText([
          medleySongs[1].title,
          medleySongs[0].title,
        ]);
        await medleySaveButton.click();
        await expect(
          medleyLine.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(2);
        await expect(
          medleyLine.locator(".wishlist-medley-songs h3"),
        ).toHaveText([medleySongs[1].title, medleySongs[0].title]);
        await expect(
          medleyLine.locator(`[data-song-name="${medleySongs[2].title}"]`),
        ).toHaveCount(0);
        await expect(getSongRow(page, medleySongs[2].title)).toBeVisible();

        await medleyManageButton.click();
        await medleyDeleteButton.click();
        const deleteDialog = medleyLine.getByRole("dialog");
        await expect(deleteDialog).toBeVisible();
        await deleteDialog.getByTestId("medley-cancel-delete-button").click();
        await expect(deleteDialog).toBeHidden();
        await expect(medleyLine).toBeVisible();
        await expect(
          medleyLine.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(2);

        await medleyManageButton.click();
        await medleyDeleteButton.click();
        await expect(deleteDialog).toBeVisible();
        await deleteDialog.getByTestId("medley-confirm-delete-button").click();
        await expect(medleyLine).toHaveCount(0);
        await expect(getSongRow(page, medleySongs[0].title)).toBeVisible();
        await expect(getSongRow(page, medleySongs[1].title)).toBeVisible();
        await expect(getSongRow(page, medleySongs[2].title)).toBeVisible();
      });
    });
  }
});
