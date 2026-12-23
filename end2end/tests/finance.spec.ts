import { expect, test } from "@playwright/test";
import {
  ADMIN_FILE,
  MEMBER_FILE,
  PARTICIPANT_FILE,
  PARTICIPANT_USERNAME,
  gotoHydrated,
  reloadHydrated,
} from "./helpers";
import {
  cleanupFinanceTestData,
  createExpense,
  createGig,
  currentMemberId,
  deleteGig,
  FINANCE_TEST_PREFIX,
  gigDueCents,
  payoutInput,
} from "./finance-fixtures";

const EXPENSE_CENTS = 8_000;
const GIG_FEE_CENTS = 30_000;
const REPAYMENT_CENTS = 3_000;

function entryName(kind: string, createdNames: string[]): string {
  const name = `${FINANCE_TEST_PREFIX}${kind} ${Date.now()}`;
  createdNames.push(name);
  return name;
}

function today(): string {
  const now = new Date();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");
  return `${now.getFullYear()}-${month}-${day}`;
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
  test.describe.configure({ mode: "serial" });
  test.use({ storageState: PARTICIPANT_FILE });
  const createdNames: string[] = [];

  test.afterEach(async ({ page }) => {
    await cleanupFinanceTestData(page.request, createdNames);
    createdNames.length = 0;
  });

  test("participant records an expense from the overview", async ({ page }) => {
    const expenseName = entryName("expense", createdNames);

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-add-expense").click();
    await page.getByTestId("finance-expense-description").fill(expenseName);
    await page.getByTestId("finance-expense-amount").fill("80.00");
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
  });

  test("participant records a gig with a partial repayment", async ({
    page,
  }) => {
    const expenseName = entryName("expense", createdNames);
    const gigName = entryName("gig", createdNames);
    const paidBy = await currentMemberId(page.request);
    await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: paidBy,
    });

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-add-gig").click();
    await page.getByTestId("finance-gig-name").fill(gigName);
    await page.getByTestId("finance-gig-date").fill(today());
    await page.getByTestId("finance-gig-fee").fill("300.00");
    await page
      .getByTestId("finance-repayments")
      .locator("label")
      .filter({ hasText: expenseName })
      .getByTestId("finance-repayment-amount")
      .fill("30.00");
    await page.getByTestId("finance-save-gig").click();

    await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
    await expect(page.getByRole("heading", { name: gigName })).toBeVisible();
    await expect(
      page
        .getByTestId("finance-repayment-row")
        .filter({ hasText: expenseName }),
    ).toBeVisible();
    await expect(page.getByTestId("finance-claims-gbr")).toBeVisible();
    await expect(
      page
        .getByTestId("finance-gig-open-expense-row")
        .filter({ hasText: expenseName }),
    ).toContainText(/50[.,]00 €/);
    await page.getByTestId("finance-back").click();
    await expect(
      page
        .getByTestId("finance-expense-row")
        .filter({ hasText: expenseName })
        .getByTestId("finance-open-hint"),
    ).toContainText(/50[.,]00 €/);
    await expect(
      page
        .getByTestId("finance-gig-row")
        .filter({ hasText: gigName })
        .getByTestId("finance-unpaid-hint"),
    ).toBeVisible();
  });

  test("participant pays out a gig and sees the remaining expense", async ({
    page,
  }) => {
    const expenseName = entryName("expense", createdNames);
    const gigName = entryName("gig", createdNames);
    const paidBy = await currentMemberId(page.request);
    const expenseId = await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: paidBy,
    });
    const gigId = await createGig(page.request, {
      name: gigName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
      repayments: [{ expense_id: expenseId, amount_cents: REPAYMENT_CENTS }],
    });

    await gotoHydrated(page, `/finance/gig/${gigId}`);
    const participantClaim = page
      .getByTestId("finance-claim-row")
      .filter({ hasText: PARTICIPANT_USERNAME });
    const adminClaim = page
      .getByTestId("finance-claim-row")
      .filter({ hasText: "Admin" });
    await participantClaim
      .getByTestId("finance-payout-amount")
      .fill(
        payoutInput(
          await gigDueCents(page.request, gigId, PARTICIPANT_USERNAME),
        ),
      );
    await adminClaim
      .getByTestId("finance-payout-amount")
      .fill(payoutInput(await gigDueCents(page.request, gigId, "Admin")));
    await page.getByTestId("finance-save-payouts").click();
    await expect(page.getByTestId("finance-save-payouts")).toBeEnabled();
    await reloadHydrated(page);
    await expect(
      participantClaim.getByTestId("finance-payout-settled"),
    ).toBeVisible();
    await expect(
      adminClaim.getByTestId("finance-payout-settled"),
    ).toBeVisible();

    await gotoHydrated(page, "/finance");
    await expect(
      page
        .getByTestId("finance-expense-row")
        .filter({ hasText: expenseName })
        .getByTestId("finance-open-hint"),
    ).toContainText(/50[.,]00 €/);

    await gotoHydrated(page, `/finance/expense/${expenseId}`);
    await expect(page.getByTestId("finance-progress-text")).toContainText(
      /30[.,]00 €/,
    );
    await expect(page.getByTestId("finance-progress-text")).toContainText(
      /80[.,]00 €/,
    );
    await expect(page.getByTestId("finance-delete-expense")).toBeDisabled();

    await deleteGig(page.request, gigId);
    await reloadHydrated(page);
    await page.getByTestId("finance-delete-expense").click();
    await page.getByTestId("finance-confirm-delete").click();
    await expect(page.getByTestId("finance-page")).toBeVisible();
    await expect(
      page.getByTestId("finance-expense-row").filter({ hasText: expenseName }),
    ).toHaveCount(0);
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
