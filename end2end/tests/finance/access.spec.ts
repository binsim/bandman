import { expect, test } from "@playwright/test";
import {
  ADMIN_FILE,
  MEMBER_FILE,
  PARTICIPANT_FILE,
  gotoHydrated,
} from "../helpers";
import {
  cleanupFinanceBag,
  createPrivateExpense,
  emptyFinanceBag,
  financeEntryName,
  financeToday,
} from "./fixtures";

test.describe("Finance access", () => {
  test("signed-out visitors cannot open finances", async ({ page }) => {
    await gotoHydrated(page, "/finance");
    await expect(page).toHaveURL(/\/login\?next=\/finance/);
    await expect(page.getByTestId("login-form")).toBeVisible();
    await expect(page.getByTestId("finance-access-denied")).toHaveCount(0);
    await expect(page.getByTestId("finance-page")).toHaveCount(0);
  });

  test("signed-out visitors cannot load finance data", async ({ request }) => {
    const response = await request.post("/api/finance_overview", {
      form: { year: String(new Date().getFullYear()) },
    });
    expect(response.status()).toBe(419);
  });

  test.describe("as a member", () => {
    test.use({ storageState: MEMBER_FILE });

    test("members cannot open finances", async ({ page }) => {
      await gotoHydrated(page, "/finance");
      await expect(page.getByTestId("finance-access-denied")).toBeVisible();
      await expect(
        page.getByTestId("topbar-navigation-container"),
      ).not.toContainText("Finance");
    });

    test("members cannot load finance data", async ({ request }) => {
      const response = await request.post("/api/finance_overview", {
        form: { year: String(new Date().getFullYear()) },
      });
      expect(response.ok()).toBeFalsy();
      const receipt = await request.get(
        "/api/finance/expense/00000000-0000-4000-8000-000000000001/receipt",
      );
      expect(receipt.ok()).toBeFalsy();
    });

    test("members cannot open the new gig page", async ({ page }) => {
      await gotoHydrated(page, "/finance/gig/new");
      await expect(page.getByTestId("finance-access-denied")).toBeVisible();
    });

    test("members cannot open the new expense page", async ({ page }) => {
      await gotoHydrated(page, "/finance/expense/new");
      await expect(page.getByTestId("finance-access-denied")).toBeVisible();
    });

    test("members cannot open the new private expense page", async ({
      page,
    }) => {
      await gotoHydrated(page, "/finance/private/new");
      await expect(page.getByTestId("finance-access-denied")).toBeVisible();
    });
  });
});

test.describe("Admin finances", () => {
  test.use({ storageState: ADMIN_FILE });

  test("admin can open the GbR overview", async ({ page }) => {
    await gotoHydrated(page, "/finance");
    await expect(page.getByTestId("finance-page")).toBeVisible();
    await expect(page.getByTestId("finance-summary")).toBeVisible();
  });

  test("admin cannot see another person's private expense", async ({
    page,
    browser,
  }, testInfo) => {
    const bag = emptyFinanceBag();
    const expenseName = financeEntryName(
      "private hidden",
      testInfo.workerIndex,
    );
    const participant = await browser.newContext({
      storageState: PARTICIPANT_FILE,
    });
    const participantPage = await participant.newPage();
    const expenseId = await createPrivateExpense(
      participantPage.request,
      {
        description: expenseName,
        amount_cents: 2_500,
        spent_on: financeToday(),
      },
      bag,
    );

    try {
      await gotoHydrated(page, "/finance?tab=private");
      await expect(page.getByTestId("finance-private-list")).toBeVisible();
      await expect(page.getByTestId("finance-private-list")).not.toContainText(
        expenseName,
      );
      await gotoHydrated(page, `/finance/private/${expenseId}`);
      await expect(page.getByTestId("finance-not-found")).toBeVisible();
      const receipt = await page.request.get(
        `/api/finance/private/${expenseId}/receipt`,
      );
      expect(receipt.status()).toBe(404);
    } finally {
      await cleanupFinanceBag(participantPage.request, bag);
      await participant.close();
    }
  });
});
