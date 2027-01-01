import { expect, test } from "@playwright/test";
import { gotoHydrated } from "../helpers";
import { testRunId, type CreatedSong } from "../wishlist-fixtures";
import { testWishlistRoles } from "../wishlist-support";

const testMedleyName = `A medley title that should wrap safely within its column ${testRunId}`;

testWishlistRoles("medley", { heavyCross: false }, (tools) => {
  const { role } = tools;
  const roleMedleyName = `${testMedleyName} ${role}`;

  test("adding songs to medley is possible", async ({ page }) => {
    const medleySongs: CreatedSong[] = [];
    for (const index of [1, 2, 3]) {
      medleySongs.push(
        await tools.createSong(page.request, {
          title: `Medley candidate ${role} ${index} ${testRunId}`,
        }),
      );
    }
    await gotoHydrated(page, "/wishlist");
    const createMedleyButton = page.getByTestId("wishlist-create-medley");

    await expect(createMedleyButton).toBeVisible();
    await createMedleyButton.click();
    await expect(page).toHaveURL(/\/medley\/new$/);
    await expect(page.getByTestId("wishlist-medley-create")).toBeVisible();

    const createMedleyForm = page.getByTestId("wishlist-medley-create-form");
    await expect(createMedleyForm).toBeVisible();
    const medleyNameInput = page.getByTestId("medley-name-input");
    const searchSongs = createMedleyForm.getByTestId("wishlist-song-search");
    const saveMedleyButton = createMedleyForm.getByTestId("save-medley");
    await expect(medleyNameInput).toBeVisible();
    await expect(medleyNameInput).toBeFocused();
    await expect(saveMedleyButton).toBeDisabled();
    await expect(page.getByTestId("wishlist-song-picker-songs")).toBeVisible();
    await expect(page.getByTestId("wishlist-song-search")).toBeVisible();
    await expect(
      page.getByTestId("wishlist-song-category-panel"),
    ).toBeVisible();
    await expect(page.getByTestId("wishlist-song-labels-panel")).toBeVisible();
    await expect(
      page.getByTestId("wishlist-medley-create-error"),
    ).toBeVisible();
    await expect(
      createMedleyForm.getByTestId("wishlist-medley-songs-required"),
    ).toBeVisible();
    await expect(
      createMedleyForm.getByTestId("medley-create-song-button"),
    ).toBeVisible();

    const createdTitle = `Medley create song ${role} ${testRunId}`;
    await createMedleyForm.getByTestId("medley-create-song-button").click();
    await expect(
      createMedleyForm.getByTestId("medley-create-song-button"),
    ).toHaveCount(0);
    await page.getByTestId("medley-new-song-title").fill(createdTitle);
    await page.getByTestId("medley-new-song-artist").fill("New Artist");
    await page.getByTestId("medley-new-song-save").click();
    const createdRow = createMedleyForm
      .locator(".medley-edit-item")
      .filter({ hasText: createdTitle });
    await expect(createdRow).toBeVisible();
    const createdId = await createdRow.getAttribute("data-medley-edit-song-id");
    if (!createdId) {
      throw new Error("Created medley song has no data-medley-edit-song-id");
    }
    tools.songs.push({ id: createdId, title: createdTitle });
    await expect(
      createMedleyForm.getByTestId("medley-create-song-button"),
    ).toBeVisible();

    const [first, second, third] = medleySongs;
    await searchSongs.fill(medleySongs[0].title);
    await createMedleyForm
      .getByTestId(`wishlist-song-picker-${first.id}`)
      .click();
    await expect(
      createMedleyForm.getByTestId("wishlist-song-picker-selected"),
    ).toContainText(first.title);
    await expect(
      createMedleyForm.getByTestId(`wishlist-song-picker-${first.id}`),
    ).toHaveCount(0);
    await searchSongs.fill(medleySongs[1].title);
    await expect(
      createMedleyForm.getByTestId(`wishlist-song-picker-${second.id}`),
    ).toBeVisible();
    await createMedleyForm
      .getByTestId(`wishlist-song-picker-${second.id}`)
      .click();
    await expect(
      createMedleyForm.getByTestId("wishlist-medley-songs-required"),
    ).toBeHidden();
    await expect(saveMedleyButton).toBeDisabled();
    await medleyNameInput.fill(roleMedleyName);
    await expect(page.getByTestId("wishlist-medley-create-error")).toBeHidden();
    await expect(saveMedleyButton).toBeEnabled();
    await searchSongs.fill(medleySongs[2].title);
    await createMedleyForm
      .getByTestId(`wishlist-song-picker-${third.id}`)
      .click();

    await saveMedleyButton.click();
    await expect(page).toHaveURL(/\/medley\/[0-9a-f-]+$/);
    await expect(page.getByTestId("wishlist-medley-detail")).toBeVisible();
    await page.getByTestId("wishlist-detail-back").click();
    await expect(
      page.locator(`[data-medley-name="${roleMedleyName}"]`),
    ).toBeVisible();
    await expect(
      page
        .locator(`[data-medley-name="${roleMedleyName}"]`)
        .getByTestId("wishlist-card-status"),
    ).toHaveText(/Open|Offen/);
  });
});
