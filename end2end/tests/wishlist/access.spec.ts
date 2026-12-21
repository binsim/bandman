import { expect, test } from "@playwright/test";
import { gotoHydrated } from "../helpers";

test.describe("Wishlist access", () => {
  test("page should not be accessible", async ({ page }) => {
    await gotoHydrated(page, "/wishlist");
    await expect(
      page
        .getByRole("main")
        .getByRole("link", { name: /^(Anmelden|Log in)$/i }),
    ).toBeVisible();
  });
});
