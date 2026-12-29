import { expect, test } from "@playwright/test";
import { gotoHydrated } from "../helpers";

test.describe("Wishlist access", () => {
  test("page should not be accessible", async ({ page }) => {
    await gotoHydrated(page, "/wishlist");
    await expect(page).toHaveURL(/\/login\?next=\/wishlist/);
    await expect(page.getByTestId("login-form")).toBeVisible();
    await expect(
      page.getByText(/Sign in to use|Sign in required/i),
    ).toHaveCount(0);
  });
});
