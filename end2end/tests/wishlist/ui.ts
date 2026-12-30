import { expect, type Locator, type Page } from "@playwright/test";
import { openSongDetails } from "../detail/ui";

export type AddSongFields = {
  titleInput: Locator;
  artistInput: Locator;
  linkInput: Locator;
  tempoInput: Locator;
  musicalKeyInput: Locator;
  addSongButton: Locator;
};

export function readAddSongFields(page: Page): AddSongFields {
  return {
    titleInput: page.getByTestId("add-song-name"),
    artistInput: page.getByTestId("wishlist-artist"),
    linkInput: page.getByTestId("wishlist-link"),
    tempoInput: page.getByTestId("wishlist-tempo"),
    musicalKeyInput: page.getByTestId("wishlist-key"),
    addSongButton: page.getByTestId("create-song"),
  };
}

export function getSongRow(page: Page, songTitle: string): Locator {
  return page.locator(`[data-song-name="${songTitle}"]`).locator("xpath=..");
}

export async function openAddSongPage(page: Page): Promise<void> {
  await page.getByTestId("wishlist-add-song-category-uncategorized").click();
  await expect(page.getByTestId("wishlist-song-create")).toBeVisible();
}

export async function visibleColumnDropPoint(
  page: Page,
  column: Locator,
): Promise<{ x: number; y: number }> {
  await column.scrollIntoViewIfNeeded();
  const box = await column.boundingBox();
  const topbar = await page.getByTestId("topbar").boundingBox();
  const viewport = page.viewportSize();
  if (!box || !topbar || !viewport) {
    throw new Error("Could not measure a visible category drop point");
  }
  const minY = topbar.y + topbar.height + 16;
  const maxY = viewport.height - 16;
  return {
    x: box.x + box.width / 2,
    y: Math.min(
      Math.max(box.y + 48, minY),
      Math.min(box.y + box.height - 16, maxY),
    ),
  };
}

export async function moveItemToCategory(
  page: Page,
  item: Locator,
  categoryId: string,
  categoryName: string,
): Promise<void> {
  const isMedley = (await item.getAttribute("data-medley-name")) !== null;
  if (isMedley) {
    await item.getByTestId("wishlist-open-medley-details").click();
    await expect(page).toHaveURL(/\/medley\//);
  } else {
    await openSongDetails(page, item);
  }
  await page.getByTestId("wishlist-detail-category").click();
  await page.getByTestId(`wishlist-move-category-${categoryId}`).click();
  await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
    categoryName,
  );
  await page.getByRole("link", { name: "Back to wishlist" }).click();
  await expect(page).toHaveURL(/\/wishlist$/);
}

export async function expectInCategory(
  page: Page,
  item: Locator,
  id: string,
  name: string,
): Promise<void> {
  const group = page
    .getByTestId("wishlist-category-group")
    .filter({ has: item });
  await expect(group).toHaveAttribute("data-category-id", id);
  await expect(group.getByRole("heading", { name, exact: true })).toBeVisible();
}
