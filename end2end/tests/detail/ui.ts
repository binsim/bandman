import { expect, type Locator, type Page } from "@playwright/test";
import {
  MEMBER_USERNAME,
  PARTICIPANT_USERNAME,
  waitForHydration,
} from "../helpers";
import type { WishlistRole } from "../wishlist-fixtures";

export function feedbackMemberName(role: WishlistRole): string {
  if (role === "Admin") return "admin";
  if (role === "Member") return MEMBER_USERNAME;
  return PARTICIPANT_USERNAME;
}

export async function chooseFeedback(page: Page, value: string): Promise<void> {
  await page.getByTestId("wishlist-feedback-select").click();
  const saved = page.waitForResponse(
    (result) =>
      result.url().includes("/api/wishlist_set_feedback") &&
      result.request().method() === "POST",
  );
  await page.getByTestId(`wishlist-feedback-option-${value}`).click();
  expect((await saved).ok()).toBeTruthy();
}

export async function toggleDetailLabel(
  page: Page,
  labelId: string,
): Promise<void> {
  await page.getByTestId("wishlist-label-picker-open").click();
  await page.getByTestId(`wishlist-label-${labelId}`).click();
  await page.keyboard.press("Escape");
}

export async function openSongDetails(
  page: Page,
  item: Locator,
): Promise<void> {
  await item.getByTestId("wishlist-open-details").click();
  await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
  await waitForHydration(page);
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
