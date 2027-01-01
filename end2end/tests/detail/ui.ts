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

export async function showEarlierDiscussion(page: Page): Promise<void> {
  const toggle = page
    .getByTestId("wishlist-discussion-panel")
    .locator(
      "[data-testid='wishlist-discussion-earlier'][aria-expanded='false']",
    );
  while ((await toggle.count()) > 0) {
    const remaining = await toggle.count();
    await toggle.first().click();
    await expect(toggle).toHaveCount(remaining - 1);
  }
}

export async function openSongDetails(
  page: Page,
  item: Locator,
): Promise<void> {
  await item.getByTestId("wishlist-open-details").click();
  await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
  await waitForHydration(page);
}
