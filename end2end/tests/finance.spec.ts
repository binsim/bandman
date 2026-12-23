import { expect, test, type Page } from "@playwright/test";
import {
  ADMIN_FILE,
  MEMBER_FILE,
  PARTICIPANT_FILE,
  PARTICIPANT_USERNAME,
  deleteE2eFinanceEntries,
  gotoHydrated,
  waitForHydration,
} from "./helpers";

const EXPENSE_AMOUNT = "80.00";
const GIG_FEE = "300.00";
const REPAYMENT = "30.00";

function entryName(kind: string): string {
  return `E2E Finance ${kind} ${Date.now()}`;
}

function today(): string {
  return new Date().toISOString().slice(0, 10);
}

async function dueInputValue(
  row: ReturnType<Page["getByTestId"]>,
): Promise<string> {
  const text = await row.getByTestId("finance-payout-due").innerText();
  return text.replace(/[^\d.,-]/g, "").replace(",", ".");
}

async function leaveMembersWithoutShare(page: Page): Promise<void> {
  const share = page.getByTestId("finance-members-share");
  if ((await share.count()) === 0) {
    return;
  }
  await share.uncheck();
}

async function deleteGig(page: Page): Promise<void> {
  await page.getByTestId("finance-delete-gig").click();
  await page.getByTestId("finance-confirm-delete").click();
  await expect(page.getByTestId("finance-page")).toBeVisible();
}

async function deleteExpense(page: Page): Promise<void> {
  await page.getByTestId("finance-delete-expense").click();
  await page.getByTestId("finance-confirm-delete").click();
  await expect(page.getByTestId("finance-page")).toBeVisible();
}

test.describe("Finance access", () => {
  test("signed-out visitors cannot open finances", async ({ page }) => {
    await gotoHydrated(page, "/finance");
    await expect(page.getByTestId("finance-access-denied")).toBeVisible();
    await expect(page.getByTestId("finance-page")).toHaveCount(0);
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
  });
});

test.describe("GbR finances", () => {
  test.use({ storageState: PARTICIPANT_FILE });

  test.describe("gig flow", () => {
    test.afterEach(() => {
      deleteE2eFinanceEntries();
    });

    test("participant records an expense and a gig with a partial repayment", async ({
      page,
    }) => {
      deleteE2eFinanceEntries();
      const expenseName = entryName("expense");
      const gigName = entryName("gig");

      await gotoHydrated(page, "/finance");
      await expect(page.getByTestId("finance-page")).toBeVisible();
      await page.getByTestId("finance-add-expense").click();

      await page.getByTestId("finance-expense-description").fill(expenseName);
      await page.getByTestId("finance-expense-amount").fill(EXPENSE_AMOUNT);
      await page.getByTestId("finance-expense-date").fill(today());
      await page
        .getByTestId("finance-expense-paid-by")
        .selectOption({ label: PARTICIPANT_USERNAME });
      await page.getByTestId("finance-save-expense").click();

      await expect(page.getByTestId("finance-expense-detail")).toBeVisible();
      await expect(
        page.getByRole("heading", { name: expenseName }),
      ).toBeVisible();
      await expect(page.getByTestId("finance-open-hint")).toContainText(
        /80[.,]00 €/,
      );

      await page.locator("a.finance-back").click();
      await expect(page.getByTestId("finance-page")).toBeVisible();
      await page.getByTestId("finance-add-gig").click();

      await page.getByTestId("finance-gig-name").fill(gigName);
      await page.getByTestId("finance-gig-date").fill(today());
      await page.getByTestId("finance-gig-fee").fill(GIG_FEE);
      await leaveMembersWithoutShare(page);
      await page
        .getByTestId("finance-repayments")
        .locator("label")
        .filter({ hasText: expenseName })
        .getByTestId("finance-repayment-amount")
        .fill(REPAYMENT);
      await page.getByTestId("finance-save-gig").click();

      await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
      await page.locator("a.finance-back").click();
      await expect(
        page
          .getByTestId("finance-gig-row")
          .filter({ hasText: gigName })
          .getByTestId("finance-unpaid-hint"),
      ).toBeVisible();
      await expect(page.getByTestId("finance-open-payouts")).toBeVisible();
      await page
        .getByTestId("finance-gig-row")
        .filter({ hasText: gigName })
        .click();
      await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
      await expect(page.getByRole("heading", { name: gigName })).toBeVisible();
      await expect(
        page
          .getByTestId("finance-repayment-row")
          .filter({ hasText: expenseName }),
      ).toBeVisible();

      const participantClaim = page
        .getByTestId("finance-claim-row")
        .filter({ hasText: PARTICIPANT_USERNAME });
      const adminClaim = page
        .getByTestId("finance-claim-row")
        .filter({ hasText: "Admin" });
      await expect(
        participantClaim.getByTestId("finance-payout-due"),
      ).toBeVisible();
      await expect(adminClaim.getByTestId("finance-payout-due")).toBeVisible();

      await participantClaim
        .getByTestId("finance-payout-amount")
        .fill(await dueInputValue(participantClaim));
      await adminClaim
        .getByTestId("finance-payout-amount")
        .fill(await dueInputValue(adminClaim));
      await page.getByTestId("finance-save-payouts").click();
      await expect(page.getByTestId("finance-save-payouts")).toBeEnabled();
      await page.reload();
      await waitForHydration(page);
      await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
      await expect(
        participantClaim.getByTestId("finance-payout-settled"),
      ).toBeVisible();
      await expect(
        adminClaim.getByTestId("finance-payout-settled"),
      ).toBeVisible();

      await page.locator("a.finance-back").click();
      await expect(
        page.getByTestId("finance-gig-row").filter({ hasText: gigName }),
      ).toBeVisible();
      const expenseRow = page
        .getByTestId("finance-expense-row")
        .filter({ hasText: expenseName });
      await expect(expenseRow.getByTestId("finance-open-hint")).toContainText(
        /50[.,]00 €/,
      );

      await expenseRow.click();
      await expect(page.getByTestId("finance-expense-detail")).toBeVisible();
      await expect(page.getByTestId("finance-progress-text")).toContainText(
        /30[.,]00 €/,
      );
      await expect(page.getByTestId("finance-progress-text")).toContainText(
        /80[.,]00 €/,
      );
      await expect(page.getByTestId("finance-delete-expense")).toBeDisabled();
      await expect(page.getByTestId("finance-delete-expense")).toHaveText(
        "Delete",
      );

      await page.locator("a.finance-back").click();
      await page
        .getByTestId("finance-gig-row")
        .filter({ hasText: gigName })
        .click();
      await deleteGig(page);
      await page
        .getByTestId("finance-expense-row")
        .filter({ hasText: expenseName })
        .click();
      await deleteExpense(page);
      await expect(
        page
          .getByTestId("finance-expense-row")
          .filter({ hasText: expenseName }),
      ).toHaveCount(0);
    });
  });

  test(
    "finance overview fits the viewport",
    { tag: "@mobile" },
    async ({ page }) => {
      await gotoHydrated(page, "/finance");
      await expect(page.getByTestId("finance-page")).toBeVisible();
      expect(
        await page.evaluate(
          () =>
            document.documentElement.scrollWidth <=
            document.documentElement.clientWidth,
        ),
      ).toBe(true);
      await page.getByTestId("finance-tab-private").click();
      await expect(page.getByTestId("finance-private-soon")).toBeVisible();
    },
  );
});

test.describe("Admin finances", () => {
  test.use({ storageState: ADMIN_FILE });

  test("admin can open the GbR overview", async ({ page }) => {
    await gotoHydrated(page, "/finance");
    await expect(page.getByTestId("finance-page")).toBeVisible();
    await expect(page.getByTestId("finance-summary")).toBeVisible();
  });
});
