import { expect, test, type Page } from "@playwright/test";
import {
  ADMIN_FILE,
  MEMBER_FILE,
  PARTICIPANT_FILE,
  PARTICIPANT_USERNAME,
  deleteE2eFinanceEntries,
  gotoHydrated,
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

function euroPattern(cents: number): RegExp {
  const euros = Math.trunc(cents / 100);
  const rest = String(Math.abs(cents % 100)).padStart(2, "0");
  return new RegExp(`${euros}[.,]${rest} €`);
}

function splitEvenly(total: number, count: number): number[] {
  const base = Math.floor(total / count);
  const remainder = total % count;
  return Array.from({ length: count }, (_, index) =>
    index < remainder ? base + 1 : base,
  );
}

async function claimCentsByName(page: Page): Promise<Map<string, number>> {
  const rows = page.getByTestId("finance-claim-row");
  const names: string[] = [];
  for (let index = 0; index < (await rows.count()); index += 1) {
    names.push(await rows.nth(index).locator("strong").first().innerText());
  }
  const ordered = [...names].sort(
    (left, right) =>
      left.toLowerCase().localeCompare(right.toLowerCase()) ||
      left.localeCompare(right),
  );
  const shares = splitEvenly(27_000, ordered.length);
  return new Map(ordered.map((name, index) => [name, shares[index]]));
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
      await page.getByTestId("finance-add").click();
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
      await page.getByTestId("finance-add").click();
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
      await expect(page.getByRole("heading", { name: gigName })).toBeVisible();
      await expect(
        page
          .getByTestId("finance-repayment-row")
          .filter({ hasText: expenseName }),
      ).toBeVisible();

      const shares = await claimCentsByName(page);
      const participantShare = shares.get(PARTICIPANT_USERNAME);
      const adminShare = shares.get("Admin");
      if (participantShare === undefined || adminShare === undefined) {
        throw new Error("Expected claims for the participant and Admin");
      }
      const participantClaim = page
        .getByTestId("finance-claim-row")
        .filter({ hasText: PARTICIPANT_USERNAME });
      await expect(participantClaim).toContainText(
        euroPattern(participantShare + 3_000),
      );
      const adminClaim = page
        .getByTestId("finance-claim-row")
        .filter({ hasText: "Admin" });
      await expect(adminClaim).toContainText(euroPattern(adminShare));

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
