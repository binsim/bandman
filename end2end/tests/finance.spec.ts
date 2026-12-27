import { expect, test } from "@playwright/test";
import {
  ADMIN_FILE,
  MEMBER_FILE,
  MEMBER_USERNAME,
  PARTICIPANT_FILE,
  PARTICIPANT_USERNAME,
  gotoHydrated,
} from "./helpers";
import {
  cleanupFinanceTestData,
  createExpense,
  createGig,
  createPrivateExpense,
  currentMemberId,
  FINANCE_TEST_PREFIX,
  gigClaims,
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
  return isoDate(new Date());
}

function yesterday(): string {
  const date = new Date();
  date.setDate(date.getDate() - 1);
  return isoDate(date);
}

function isoDate(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

test.describe("Finance access", () => {
  test("signed-out visitors cannot open finances", async ({ page }) => {
    await gotoHydrated(page, "/finance");
    await expect(page.getByTestId("finance-access-denied")).toBeVisible();
    await expect(page.getByTestId("finance-page")).toHaveCount(0);
  });

  test("signed-out visitors cannot load finance data", async ({ request }) => {
    const response = await request.post("/api/finance_overview", {
      form: { year: String(new Date().getFullYear()) },
    });
    expect(response.ok()).toBeFalsy();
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

    test("members cannot open nested finance pages", async ({ page }) => {
      await gotoHydrated(page, "/finance/gig/new");
      await expect(page.getByTestId("finance-access-denied")).toBeVisible();
      await gotoHydrated(page, "/finance/expense/new");
      await expect(page.getByTestId("finance-access-denied")).toBeVisible();
      await gotoHydrated(page, "/finance/private/new");
      await expect(page.getByTestId("finance-access-denied")).toBeVisible();
    });
  });
});

test.describe("GbR finances", () => {
  test.describe.configure({ mode: "serial" });
  test.use({ storageState: PARTICIPANT_FILE });
  const createdNames: string[] = [];

  test.afterEach(async ({ page }) => {
    await cleanupFinanceTestData(page.request, createdNames, {
      allYears: true,
    });
    createdNames.length = 0;
  });

  test("participant records an expense from the overview", async ({ page }) => {
    const expenseName = entryName("expense", createdNames);

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-add-expense").click();
    await expect(page.getByTestId("finance-expense-new")).toBeVisible();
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
    await expect(
      page.getByTestId("finance-expense-receipt-panel"),
    ).toBeVisible();
    await page.getByTestId("finance-expense-receipt").setInputFiles({
      name: "rechnung.pdf",
      mimeType: "application/pdf",
      buffer: Buffer.from("%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n"),
    });
    await expect(page.getByTestId("finance-expense-receipt-link")).toHaveText(
      "rechnung.pdf",
    );
    const receiptUrl = await page
      .getByTestId("finance-expense-receipt-link")
      .getAttribute("href");
    expect(receiptUrl).toBeTruthy();
    const receipt = await page.request.get(receiptUrl!);
    expect(receipt.ok()).toBeTruthy();
    expect(receipt.headers()["content-type"]).toContain("application/pdf");
  });

  test("participant records a private expense", async ({ page }) => {
    const expenseName = entryName("private", createdNames);

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-tab-private").click();
    await expect(page.getByTestId("finance-private-summary")).toBeVisible();
    await page.getByTestId("finance-add-private").click();
    await expect(page.getByTestId("finance-private-new")).toBeVisible();
    await page.getByTestId("finance-private-description").fill(expenseName);
    await page.getByTestId("finance-private-amount").fill("25.00");
    await page.getByTestId("finance-private-date").fill(today());
    await page.getByTestId("finance-save-private").click();

    await expect(page.getByTestId("finance-private-detail")).toBeVisible();
    await expect(
      page.getByRole("heading", { name: expenseName }),
    ).toBeVisible();
    await expect(
      page.getByTestId("finance-private-summary-detail"),
    ).toContainText(/25[.,]00 €/);
    await page.getByTestId("finance-expense-receipt").setInputFiles({
      name: "privat.pdf",
      mimeType: "application/pdf",
      buffer: Buffer.from("%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n"),
    });
    await expect(page.getByTestId("finance-expense-receipt-link")).toHaveText(
      "privat.pdf",
    );
    const receiptUrl = await page
      .getByTestId("finance-expense-receipt-link")
      .getAttribute("href");
    expect(receiptUrl).toContain("/api/finance/private/");
    const receipt = await page.request.get(receiptUrl!);
    expect(receipt.ok()).toBeTruthy();

    await page.getByTestId("finance-back").click();
    await expect(
      page.getByTestId("finance-private-row").filter({ hasText: expenseName }),
    ).toContainText(/25[.,]00 €/);
    await expect(page.getByTestId("finance-private-total")).toBeVisible();
  });

  test("participant edits an expense", async ({ page }) => {
    const expenseName = entryName("expense", createdNames);
    const editedName = entryName("expense edited", createdNames);
    const expenseId = await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });

    await gotoHydrated(page, `/finance/expense/${expenseId}`);
    await page.getByTestId("finance-edit-expense").click();
    await expect(page.getByTestId("finance-expense-edit")).toBeVisible();
    await page.getByTestId("finance-expense-description").fill(editedName);
    await page.getByTestId("finance-expense-amount").fill("90.00");
    await page.getByTestId("finance-save-expense").click();

    await expect(page.getByTestId("finance-expense-detail")).toBeVisible();
    await expect(page.getByRole("heading", { name: editedName })).toBeVisible();
    await expect(page.getByTestId("finance-open-hint")).toContainText(
      /90[.,]00 €/,
    );
  });

  test("participant records a gig with a partial repayment", async ({
    page,
  }) => {
    const expenseName = entryName("expense", createdNames);
    const gigName = entryName("gig", createdNames);
    await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-add-gig").click();
    await expect(page.getByTestId("finance-gig-new")).toBeVisible();
    await expect(page.getByTestId("finance-repayments")).toBeVisible();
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

    const repaidName = entryName("expense repaid", createdNames);
    const repaidId = await createExpense(page.request, {
      description: repaidName,
      amount_cents: REPAYMENT_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });
    await createGig(page.request, {
      name: entryName("gig repaid", createdNames),
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
      repayments: [{ expense_id: repaidId, amount_cents: REPAYMENT_CENTS }],
    });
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

  test("participant edits a gig and records costs", async ({ page }) => {
    const gigName = entryName("gig", createdNames);
    const editedName = entryName("gig edited", createdNames);
    const gigId = await createGig(page.request, {
      name: gigName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
    });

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

  test("planned gigs wait for a fee", async ({ page }) => {
    const gigName = entryName("planned gig", createdNames);

    await gotoHydrated(page, "/finance/gig/new");
    await page.getByTestId("finance-gig-name").fill(gigName);
    await page.getByTestId("finance-gig-date").fill(today());
    await page.getByTestId("finance-save-gig").click();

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

  test("members can share a gig", async ({ page, browser }) => {
    const gigName = entryName("shared gig", createdNames);
    await gotoHydrated(page, "/finance/gig/new");
    await expect(page.getByTestId("finance-member-shares")).toBeVisible();
    const admin = await browser.newContext({ storageState: ADMIN_FILE });
    const members = (await (
      await admin.request.post("/api/admin_list_members")
    ).json()) as { id: string; name: string }[];
    await admin.close();
    const member = members.find((item) => item.name === MEMBER_USERNAME);
    if (!member) {
      throw new Error(`${MEMBER_USERNAME} was not found`);
    }
    const gigId = await createGig(page.request, {
      name: gigName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
      member_ids: [member.id],
    });

    await gotoHydrated(page, `/finance/gig/${gigId}`);
    await expect(page.getByTestId("finance-gig-members")).toBeVisible();
    await expect(page.getByTestId("finance-claims-members")).toContainText(
      MEMBER_USERNAME,
    );
    await page.getByTestId("finance-edit-gig").click();
    await expect(page.getByTestId("finance-members-share")).toBeChecked();
  });

  test("participant pays out a gig and sees the remaining expense", async ({
    page,
  }) => {
    const expenseName = entryName("expense", createdNames);
    const gigName = entryName("gig", createdNames);
    const expenseId = await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });
    const gigId = await createGig(page.request, {
      name: gigName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
      repayments: [{ expense_id: expenseId, amount_cents: REPAYMENT_CENTS }],
    });

    await gotoHydrated(page, `/finance/gig/${gigId}`);
    for (const claim of await gigClaims(page.request, gigId)) {
      const due = payoutInput(claim.due_cents).replace(".", "[.,]");
      const row = page
        .getByTestId("finance-claim-row")
        .filter({ hasText: claim.name });
      await expect(row.getByTestId("finance-payout-due")).toHaveText(
        new RegExp(`${due} €`),
      );
      await expect(row.locator("header")).not.toContainText("€");
      await row
        .getByTestId("finance-payout-amount")
        .fill(payoutInput(claim.due_cents));
      await expect(row.getByTestId("finance-payout-due")).toHaveCount(0);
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

  test("participant deletes a gig from the detail page", async ({ page }) => {
    const gigName = entryName("gig", createdNames);
    const gigId = await createGig(page.request, {
      name: gigName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
    });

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

  test("participant deletes an expense after its gig is gone", async ({
    page,
  }) => {
    const expenseName = entryName("expense", createdNames);
    const expenseId = await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });

    await gotoHydrated(page, `/finance/expense/${expenseId}`);
    await page.getByTestId("finance-delete-expense").click();
    await page.getByTestId("finance-confirm-delete").click();
    await expect(page.getByTestId("finance-page")).toBeVisible();
    await expect(
      page.getByTestId("finance-expense-row").filter({ hasText: expenseName }),
    ).toHaveCount(0);
  });

  test("year filter shows earlier expenses", async ({ page }) => {
    const expenseName = entryName("last year", createdNames);
    const lastYear = new Date().getFullYear() - 1;
    await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: `${lastYear}-06-01`,
      paid_by: await currentMemberId(page.request),
    });

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-year").selectOption(String(lastYear));
    await expect(
      page.getByTestId("finance-expense-row").filter({ hasText: expenseName }),
    ).toBeVisible();
    await page.getByTestId("finance-tab-private").click();
    await expect(page.getByTestId("finance-year")).toHaveValue(
      String(lastYear),
    );
    await expect(page.getByTestId("finance-private-summary")).toBeVisible();
  });

  test("gig costs can exceed the fee", async ({ page }) => {
    const gigName = entryName("loss gig", createdNames);

    await gotoHydrated(page, "/finance/gig/new");
    await page.getByTestId("finance-gig-name").fill(gigName);
    await page.getByTestId("finance-gig-fee").fill("10.00");
    await page.getByTestId("finance-add-cost").click();
    await page.getByTestId("finance-cost-description").fill("PA");
    await page.getByTestId("finance-cost-amount").fill("50.00");
    await page.getByTestId("finance-save-gig").click();

    await expect(page.getByTestId("finance-gig-detail")).toBeVisible();
    await expect(page.getByTestId("finance-gig-summary")).toContainText(
      /40[.,]00 €/,
    );
  });

  test("gig form shows repayment errors next to the repayments", async ({
    page,
  }) => {
    const expenseName = entryName("expense", createdNames);
    await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });

    await gotoHydrated(page, "/finance/gig/new");
    await page
      .getByTestId("finance-gig-name")
      .fill(entryName("gig", createdNames));
    await page.getByTestId("finance-gig-fee").fill("10.00");
    await page
      .getByTestId("finance-repayments")
      .locator("label")
      .filter({ hasText: expenseName })
      .getByTestId("finance-repayment-amount")
      .fill("50.00");
    await page
      .getByTestId("finance-repayments")
      .locator("label")
      .filter({ hasText: expenseName })
      .getByTestId("finance-repayment-amount")
      .blur();

    const repayments = page.locator("section.card").filter({
      has: page.getByTestId("finance-repayments"),
    });
    const amount = page
      .getByTestId("finance-repayments")
      .locator("label")
      .filter({ hasText: expenseName })
      .getByTestId("finance-repayment-amount");
    await expect(amount).toHaveAttribute("aria-invalid", "true");
    await expect(repayments.getByTestId("finance-error")).toContainText(
      /fee after costs|Gage nach Kosten/,
    );
    await page.getByTestId("finance-save-gig").click();
    await expect(page.getByTestId("finance-gig-new")).toBeVisible();
  });

  test("gig form keeps member shares in repayment checks when costs change", async ({
    page,
  }) => {
    const expenseName = entryName("expense", createdNames);
    await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });

    await gotoHydrated(page, "/finance/gig/new");
    await page
      .getByTestId("finance-gig-name")
      .fill(entryName("gig", createdNames));
    await page.getByTestId("finance-gig-fee").fill("90.00");
    await page.getByTestId("finance-members-share").check();
    await page
      .getByTestId("finance-repayments")
      .locator("label")
      .filter({ hasText: expenseName })
      .getByTestId("finance-repayment-amount")
      .fill("50.00");
    await page.getByTestId("finance-add-cost").click();
    await page.getByTestId("finance-cost-description").fill("PA");
    await page.getByTestId("finance-cost-amount").fill("30.00");

    const amount = page
      .getByTestId("finance-repayments")
      .locator("label")
      .filter({ hasText: expenseName })
      .getByTestId("finance-repayment-amount");
    await expect(amount).toHaveAttribute("aria-invalid", "true");
    await expect(
      page
        .locator("section.card")
        .filter({ has: page.getByTestId("finance-repayments") })
        .getByTestId("finance-error"),
    ).toContainText(/fee after costs|Gage nach Kosten/);

    await page.getByTestId("finance-members-share").uncheck();
    await expect(amount).toHaveAttribute("aria-invalid", "false");
  });

  test("gig form shows every field error before saving", async ({ page }) => {
    await gotoHydrated(page, "/finance/gig/new");
    await page.getByTestId("finance-gig-fee").fill("abc");
    await page.getByTestId("finance-gig-fee").blur();
    await expect(page.getByTestId("finance-gig-fee")).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    await expect(page.getByTestId("finance-error")).toContainText(
      /valid amount|gültigen Betrag/,
    );
    await expect(page.getByTestId("finance-gig-name")).toHaveAttribute(
      "aria-invalid",
      "false",
    );

    await page.getByTestId("finance-add-cost").click();
    await page.getByTestId("finance-cost-description").click();
    await page.getByTestId("finance-save-gig").click();
    await expect(page.getByTestId("finance-cost-description")).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    await page.getByTestId("finance-cost-amount").fill("xyz");
    await expect(page.getByTestId("finance-cost-amount")).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    await page.getByTestId("finance-save-gig").click();
    await expect(page.getByTestId("finance-gig-name")).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    await expect(page.getByTestId("finance-cost-description")).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    await expect(page.getByTestId("finance-cost-amount")).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    await expect(page.getByTestId("finance-error")).toHaveCount(4);
    await expect(page.getByTestId("finance-gig-new")).toBeVisible();
  });

  test("expense form rejects an invalid amount", async ({ page }) => {
    await gotoHydrated(page, "/finance/expense/new");
    await page
      .getByTestId("finance-expense-description")
      .fill(entryName("invalid", createdNames));
    await page.getByTestId("finance-expense-amount").fill("abc");
    await page.getByTestId("finance-expense-amount").blur();
    await expect(page.getByTestId("finance-expense-amount")).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    await expect(page.getByTestId("finance-error")).toContainText(
      /valid amount|gültigen Betrag/,
    );
    await page.getByTestId("finance-save-expense").click();
    await expect(page.getByTestId("finance-expense-new")).toBeVisible();
  });

  test("missing finance entries show a not-found message", async ({ page }) => {
    const missingId = "00000000-0000-4000-8000-000000000001";
    await gotoHydrated(page, `/finance/gig/${missingId}`);
    await expect(page.getByTestId("finance-not-found")).toBeVisible();
    await gotoHydrated(page, `/finance/expense/${missingId}`);
    await expect(page.getByTestId("finance-not-found")).toBeVisible();
  });

  test("participant edits a gig repayment", async ({ page }) => {
    const expenseName = entryName("expense", createdNames);
    const gigName = entryName("gig", createdNames);
    const expenseId = await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });
    const gigId = await createGig(page.request, {
      name: gigName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
      repayments: [{ expense_id: expenseId, amount_cents: REPAYMENT_CENTS }],
    });

    await gotoHydrated(page, `/finance/gig/${gigId}/edit`);
    await page
      .getByTestId("finance-repayments")
      .locator("label")
      .filter({ hasText: expenseName })
      .getByTestId("finance-repayment-amount")
      .fill("40.00");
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

  test("expense payer stays locked after a repayment", async ({ page }) => {
    const expenseName = entryName("expense", createdNames);
    const gigName = entryName("gig", createdNames);
    const expenseId = await createExpense(page.request, {
      description: expenseName,
      amount_cents: EXPENSE_CENTS,
      spent_on: today(),
      paid_by: await currentMemberId(page.request),
    });
    await createGig(page.request, {
      name: gigName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
      repayments: [{ expense_id: expenseId, amount_cents: REPAYMENT_CENTS }],
    });

    await gotoHydrated(page, `/finance/expense/${expenseId}/edit`);
    await expect(page.getByTestId("finance-expense-paid-by")).toBeDisabled();
    await expect(page.getByTestId("finance-payer-locked")).toBeVisible();
  });

  test("partial payouts stay open and carry to the next gig", async ({
    page,
  }) => {
    await cleanupFinanceTestData(page.request, undefined, { allYears: true });
    const firstName = entryName("first gig", createdNames);
    const secondName = entryName("second gig", createdNames);
    const firstId = await createGig(page.request, {
      name: firstName,
      played_on: yesterday(),
      fee_cents: GIG_FEE_CENTS,
    });
    const participantId = await currentMemberId(page.request);

    await gotoHydrated(page, `/finance/gig/${firstId}`);
    for (const claim of await gigClaims(page.request, firstId)) {
      const paidCents =
        claim.member_id === participantId
          ? claim.due_cents - 1_000
          : claim.due_cents;
      await page
        .getByTestId("finance-claim-row")
        .filter({ hasText: claim.name })
        .getByTestId("finance-payout-amount")
        .fill(payoutInput(paidCents));
    }
    await page.getByTestId("finance-save-payouts").click();
    await expect(page.getByTestId("finance-payout-open")).toContainText(
      /10[.,]00 €/,
    );

    const secondId = await createGig(page.request, {
      name: secondName,
      played_on: today(),
      fee_cents: GIG_FEE_CENTS,
    });
    await gotoHydrated(page, `/finance/gig/${secondId}`);
    await expect(
      page
        .getByTestId("finance-claim-row")
        .filter({ hasText: PARTICIPANT_USERNAME }),
    ).toContainText(/Carry-over|Übertrag/);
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
      await expect(page.getByTestId("finance-private-summary")).toBeVisible();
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

  test("admin cannot see another person's private expense", async ({
    page,
    browser,
  }) => {
    const expenseName = `${FINANCE_TEST_PREFIX}private hidden ${Date.now()}`;
    const participant = await browser.newContext({
      storageState: PARTICIPANT_FILE,
    });
    const participantPage = await participant.newPage();
    const expenseId = await createPrivateExpense(participantPage.request, {
      description: expenseName,
      amount_cents: 2_500,
      spent_on: today(),
    });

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
      await participantPage.request.post(
        "/api/finance_delete_private_expense",
        {
          form: { expense_id: expenseId },
        },
      );
      await participant.close();
    }
  });
});
