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

    const createMedleyForm = page.getByTestId("wishlist-medley-create-form");
    await expect(createMedleyForm).toBeVisible();
    const medleyNameInput = createMedleyForm.getByTestId("medley-name-input");
    const searchSongs = createMedleyForm.getByTestId("wishlist-song-search");
    const saveMedleyButton = createMedleyForm.getByTestId("save-medley");
    const cancelMedleyButton = createMedleyForm.getByTestId("cancel-medley");
    await expect(medleyNameInput).toBeVisible();
    await expect(saveMedleyButton).toBeDisabled();
    await expect(cancelMedleyButton).toBeEnabled();

    const [first, second, third] = medleySongs;
    await searchSongs.fill(medleySongs[0].title);
    await createMedleyForm
      .getByTestId(`wishlist-song-picker-${first.id}`)
      .check();
    await expect(
      createMedleyForm.getByTestId(`wishlist-song-picker-${second.id}`),
    ).toHaveCount(0);
    await searchSongs.clear();
    await createMedleyForm
      .getByTestId(`wishlist-song-picker-${second.id}`)
      .check();
    await expect(saveMedleyButton).toBeDisabled();
    await medleyNameInput.fill(roleMedleyName);
    await expect(saveMedleyButton).toBeEnabled();
    await createMedleyForm
      .getByTestId(`wishlist-song-picker-${third.id}`)
      .check();

    await saveMedleyButton.click();
    await expect(
      page.locator(`[data-medley-name="${roleMedleyName}"]`),
    ).toBeVisible();
  });
});
