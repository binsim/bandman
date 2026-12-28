import { expect, test } from "@playwright/test";
import {
  MEMBER_USERNAME,
  PARTICIPANT_FILE,
  PARTICIPANT_USERNAME,
  gotoHydrated,
} from "../helpers";
import {
  FINANCE_BOOKS_LOCK,
  cleanupFinanceBag,
  createBandExpense,
  createExpense,
  createGig,
  currentMemberId,
  emptyFinanceBag,
  fillPayouts,
  financeEntryName,
  financeToday,
  financeYesterday,
  gigClaims,
  memberIdFromGigForm,
  payoutInput,
  rememberFinanceId,
  repaymentAmount,
} from "./fixtures";

const GIG_FEE_CENTS = 30_000;
const REPAYMENT_CENTS = 3_000;

test.describe("GbR gigs", () => {
  test.use({ storageState: PARTICIPANT_FILE });
  const bag = emptyFinanceBag();

  test.afterEach(async ({ page }) => {
    await cleanupFinanceBag(page.request, bag);
  });

  test("participant records a gig with a partial repayment", async ({
    page,
  }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    const gigName = financeEntryName("gig", testInfo.workerIndex);
    await createBandExpense(page.request, expenseName, bag);

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-add-gig").click();
    await expect(page.getByTestId("finance-gig-new")).toBeVisible();
    await expect(page.getByTestId("finance-repayments")).toBeVisible();
    await page.getByTestId("finance-gig-name").fill(gigName);
    await page.getByTestId("finance-gig-date").fill(financeToday());
    await page.getByTestId("finance-gig-fee").fill("300.00");
    await repaymentAmount(page, expenseName).fill("30.00");
    await page.getByTestId("finance-save-gig").click();

    await page.waitForURL(/\/finance\/gig\/[0-9a-f-]{36}$/);
    rememberFinanceId(page, bag, "gigs");
    await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
    await expect(page.getByRole("heading", { name: gigName })).toBeVisible();
    await expect(
      page
        .getByTestId("finance-repayment-row")
        .filter({ hasText: expenseName }),
    ).toBeVisible();
    await expect(page.getByTestId("finance-claims-gbr")).toBeVisible();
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

  test("a fully repaid expense is marked repaid on the overview", async ({
    page,
  }, testInfo) => {
    const repaidName = financeEntryName("expense repaid", testInfo.workerIndex);
    const repaidId = await createExpense(
      page.request,
      {
        description: repaidName,
        amount_cents: REPAYMENT_CENTS,
        spent_on: financeToday(),
        paid_by: await currentMemberId(page.request),
      },
      bag,
    );
    await createGig(
      page.request,
      {
        name: financeEntryName("gig repaid", testInfo.workerIndex),
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
        repayments: [{ expense_id: repaidId, amount_cents: REPAYMENT_CENTS }],
      },
      bag,
    );
    await gotoHydrated(page, "/finance");
    await expect(
      page
        .getByTestId("finance-expense-row")
        .filter({ hasText: repaidName })
        .getByTestId("finance-repaid-hint"),
    ).toBeVisible();
    await expect(
      page
        .getByTestId("finance-expense-row")
        .filter({ hasText: repaidName })
        .getByTestId("finance-open-hint"),
    ).toHaveCount(0);
  });

  test("participant edits a gig and records costs", async ({
    page,
  }, testInfo) => {
    const gigName = financeEntryName("gig", testInfo.workerIndex);
    const editedName = financeEntryName("gig edited", testInfo.workerIndex);
    const gigId = await createGig(
      page.request,
      {
        name: gigName,
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
      },
      bag,
    );

    await gotoHydrated(page, `/finance/gig/${gigId}`);
    await page.getByTestId("finance-edit-gig").click();
    await expect(page.getByTestId("finance-gig-edit")).toBeVisible();
    await page.getByTestId("finance-gig-name").fill(editedName);
    await page.getByTestId("finance-add-cost").click();
    await page.getByTestId("finance-cost-description").fill("PA");
    await page.getByTestId("finance-cost-amount").fill("20.00");
    await page.getByTestId("finance-save-gig").click();

    await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
    await expect(page.getByRole("heading", { name: editedName })).toBeVisible();
    await expect(page.getByTestId("finance-gig-summary")).toContainText("PA");
    await expect(page.getByTestId("finance-gig-summary")).toContainText(
      /20[.,]00 €/,
    );
  });

  test("planned gigs wait for a fee", async ({ page }, testInfo) => {
    const gigName = financeEntryName("planned gig", testInfo.workerIndex);

    await gotoHydrated(page, "/finance/gig/new");
    await page.getByTestId("finance-gig-name").fill(gigName);
    await page.getByTestId("finance-gig-date").fill(financeToday());
    await page.getByTestId("finance-save-gig").click();

    await page.waitForURL(/\/finance\/gig\/[0-9a-f-]{36}$/);
    rememberFinanceId(page, bag, "gigs");
    await expect(page.getByTestId("finance-gig-planned")).toBeVisible();
    await expect(page.getByTestId("finance-gig-status")).toContainText(
      /Fee missing|Gage fehlt/,
    );
    await page.getByTestId("finance-back").click();
    await expect(
      page
        .getByTestId("finance-gig-row")
        .filter({ hasText: gigName })
        .getByTestId("finance-fee-missing"),
    ).toBeVisible();
    await expect(page.getByTestId("finance-missing-fees")).toBeVisible();
  });

  test("members can share a gig", async ({ page }, testInfo) => {
    const gigName = financeEntryName("shared gig", testInfo.workerIndex);
    const memberId = await memberIdFromGigForm(page.request, MEMBER_USERNAME);
    const gigId = await createGig(
      page.request,
      {
        name: gigName,
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
        member_ids: [memberId],
      },
      bag,
    );

    await gotoHydrated(page, `/finance/gig/${gigId}`);
    await expect(page.getByTestId("finance-gig-members")).toBeVisible();
    await expect(page.getByTestId("finance-claims-members")).toContainText(
      MEMBER_USERNAME,
    );
    await page.getByTestId("finance-edit-gig").click();
    await expect(page.getByTestId("finance-members-share")).toBeChecked();
  });

  test("participant deletes a gig from the detail page", async ({
    page,
  }, testInfo) => {
    const gigName = financeEntryName("gig", testInfo.workerIndex);
    const gigId = await createGig(
      page.request,
      {
        name: gigName,
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
      },
      bag,
    );

    await gotoHydrated(page, `/finance/gig/${gigId}`);
    await page.getByTestId("finance-delete-gig").click();
    await page.getByTestId("finance-cancel-delete").click();
    await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
    await page.getByTestId("finance-delete-gig").click();
    await page.getByTestId("finance-confirm-delete").click();
    await expect(page.getByTestId("finance-page")).toBeVisible();
    await expect(
      page.getByTestId("finance-gig-row").filter({ hasText: gigName }),
    ).toHaveCount(0);
  });

  test("gig costs can exceed the fee", async ({ page }, testInfo) => {
    const gigName = financeEntryName("loss gig", testInfo.workerIndex);

    await gotoHydrated(page, "/finance/gig/new");
    await page.getByTestId("finance-gig-name").fill(gigName);
    await page.getByTestId("finance-gig-fee").fill("10.00");
    await page.getByTestId("finance-add-cost").click();
    await page.getByTestId("finance-cost-description").fill("PA");
    await page.getByTestId("finance-cost-amount").fill("50.00");
    await page.getByTestId("finance-save-gig").click();

    await page.waitForURL(/\/finance\/gig\/[0-9a-f-]{36}$/);
    rememberFinanceId(page, bag, "gigs");
    await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
    await expect(page.getByTestId("finance-gig-summary")).toContainText(
      /40[.,]00 €/,
    );
  });

  test("participant edits a gig repayment", async ({ page }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    const gigName = financeEntryName("gig", testInfo.workerIndex);
    const expenseId = await createBandExpense(page.request, expenseName, bag);
    const gigId = await createGig(
      page.request,
      {
        name: gigName,
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
        repayments: [{ expense_id: expenseId, amount_cents: REPAYMENT_CENTS }],
      },
      bag,
    );

    await gotoHydrated(page, `/finance/gig/${gigId}/edit`);
    await repaymentAmount(page, expenseName).fill("40.00");
    await page.getByTestId("finance-save-gig").click();
    await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
    await expect(
      page
        .getByTestId("finance-repayment-row")
        .filter({ hasText: expenseName }),
    ).toContainText(/40[.,]00 €/);

    await gotoHydrated(page, `/finance/expense/${expenseId}`);
    await expect(page.getByTestId("finance-open-hint")).toContainText(
      /40[.,]00 €/,
    );
  });

  test("expense payer stays locked after a repayment", async ({
    page,
  }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    const gigName = financeEntryName("gig", testInfo.workerIndex);
    const expenseId = await createBandExpense(page.request, expenseName, bag);
    await createGig(
      page.request,
      {
        name: gigName,
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
        repayments: [{ expense_id: expenseId, amount_cents: REPAYMENT_CENTS }],
      },
      bag,
    );

    await gotoHydrated(page, `/finance/expense/${expenseId}/edit`);
    await expect(page.getByTestId("finance-expense-paid-by")).toBeDisabled();
    await expect(page.getByTestId("finance-payer-locked")).toBeVisible();
  });
});

test.describe("GbR payouts", { lock: FINANCE_BOOKS_LOCK }, () => {
  test.describe.configure({ mode: "serial" });
  test.use({ storageState: PARTICIPANT_FILE });
  const bag = emptyFinanceBag();

  test.afterEach(async ({ page }) => {
    await cleanupFinanceBag(page.request, bag);
  });

  test("participant pays out a gig and sees the remaining expense", async ({
    page,
  }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    const gigName = financeEntryName("gig", testInfo.workerIndex);
    const expenseId = await createBandExpense(page.request, expenseName, bag);
    const gigId = await createGig(
      page.request,
      {
        name: gigName,
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
        repayments: [{ expense_id: expenseId, amount_cents: REPAYMENT_CENTS }],
      },
      bag,
    );

    await gotoHydrated(page, `/finance/gig/${gigId}`);
    const claims = await gigClaims(page.request, gigId);
    for (const claim of claims) {
      const due = payoutInput(claim.due_cents).replace(".", "[.,]");
      const row = page
        .getByTestId("finance-claim-row")
        .filter({ hasText: claim.name });
      await expect(row.getByTestId("finance-payout-due")).toHaveText(
        new RegExp(`${due} €`),
      );
      await expect(row.locator("header")).not.toContainText("€");
    }
    await fillPayouts(page, claims);
    for (const claim of claims) {
      await expect(
        page
          .getByTestId("finance-claim-row")
          .filter({ hasText: claim.name })
          .getByTestId("finance-payout-due"),
      ).toHaveCount(0);
    }
    await page.getByTestId("finance-save-payouts").click();
    await expect(
      page.getByTestId("finance-payout-settled").first(),
    ).toBeVisible();
    await expect(page.getByTestId("finance-payout-open")).toHaveCount(0);

    await gotoHydrated(page, "/finance");
    await expect(
      page
        .getByTestId("finance-expense-row")
        .filter({ hasText: expenseName })
        .getByTestId("finance-open-hint"),
    ).toContainText(/50[.,]00 €/);

    await gotoHydrated(page, `/finance/expense/${expenseId}`);
    await expect(page.getByTestId("finance-expense-payer")).toContainText(
      /Bezahlt von|Paid by/,
    );
    await expect(
      page
        .getByTestId("finance-expense-summary")
        .getByText(/Bezahlt von|Paid by/),
    ).toHaveCount(0);
    await expect(
      page
        .getByTestId("finance-expense-summary")
        .getByTestId("finance-repayment-row")
        .filter({ hasText: gigName }),
    ).toContainText(/30[.,]00 €/);
    await expect(page.getByTestId("finance-open-hint")).toContainText(
      /50[.,]00 €/,
    );
    await expect(page.getByTestId("finance-delete-expense")).toBeEnabled();
    await page.getByTestId("finance-delete-expense").click();
    await page.getByTestId("finance-confirm-delete").click();
    await expect(page.getByTestId("finance-delete-dialog")).toContainText(
      /Rückzahlungen entfernt|repayments are removed/,
    );
    await page.getByTestId("finance-cancel-delete").click();
    await expect(page.getByTestId("finance-expense-detail")).toBeVisible();
  });

  test("partial payouts stay open and carry to the next gig", async ({
    page,
  }, testInfo) => {
    const firstName = financeEntryName("first gig", testInfo.workerIndex);
    const secondName = financeEntryName("second gig", testInfo.workerIndex);
    const firstId = await createGig(
      page.request,
      {
        name: firstName,
        played_on: financeYesterday(),
        fee_cents: GIG_FEE_CENTS,
      },
      bag,
    );
    const participantId = await currentMemberId(page.request);

    await gotoHydrated(page, `/finance/gig/${firstId}`);
    await fillPayouts(page, await gigClaims(page.request, firstId), (claim) =>
      claim.member_id === participantId
        ? claim.due_cents - 1_000
        : claim.due_cents,
    );
    await page.getByTestId("finance-save-payouts").click();
    await expect(page.getByTestId("finance-payout-open")).toContainText(
      /10[.,]00 €/,
    );

    const secondId = await createGig(
      page.request,
      {
        name: secondName,
        played_on: financeToday(),
        fee_cents: GIG_FEE_CENTS,
      },
      bag,
    );
    await gotoHydrated(page, `/finance/gig/${secondId}`);
    await expect(
      page
        .getByTestId("finance-claim-row")
        .filter({ hasText: PARTICIPANT_USERNAME }),
    ).toContainText(/Carry-over|Übertrag/);
  });
});
