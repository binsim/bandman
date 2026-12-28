import { expect, test } from "@playwright/test";
import {
  PARTICIPANT_FILE,
  PARTICIPANT_USERNAME,
  gotoHydrated,
} from "../helpers";
import {
  cleanupFinanceBag,
  createBandExpense,
  createExpense,
  currentMemberId,
  emptyFinanceBag,
  financeEntryName,
  financeToday,
  rememberFinanceId,
} from "./fixtures";

const EXPENSE_CENTS = 8_000;

test.describe("Finance expenses", () => {
  test.use({ storageState: PARTICIPANT_FILE });
  const bag = emptyFinanceBag();

  test.afterEach(async ({ page }) => {
    await cleanupFinanceBag(page.request, bag);
  });

  test("participant records an expense from the overview", async ({
    page,
  }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-add-expense").click();
    await expect(page.getByTestId("finance-expense-new")).toBeVisible();
    await page.getByTestId("finance-expense-description").fill(expenseName);
    await page.getByTestId("finance-expense-amount").fill("80.00");
    await page.getByTestId("finance-expense-date").fill(financeToday());
    await page
      .getByTestId("finance-expense-paid-by")
      .selectOption({ label: PARTICIPANT_USERNAME });
    await expect(
      page.getByTestId("finance-expense-receipt-panel"),
    ).toBeVisible();
    await page.getByTestId("finance-expense-receipt").setInputFiles({
      name: "rechnung.pdf",
      mimeType: "application/pdf",
      buffer: Buffer.from("%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n"),
    });
    await expect(page.getByTestId("finance-expense-receipt-name")).toHaveText(
      "rechnung.pdf",
    );
    await page.getByTestId("finance-save-expense").click();

    await page.waitForURL(/\/finance\/expense\/[0-9a-f-]{36}$/);
    rememberFinanceId(page, bag, "expenses");
    await expect(page.getByTestId("finance-expense-detail")).toBeVisible();
    await expect(
      page.getByRole("heading", { name: expenseName }),
    ).toBeVisible();
    await expect(page.getByTestId("finance-open-hint")).toContainText(
      /80[.,]00 €/,
    );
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

  test("participant records a private expense", async ({ page }, testInfo) => {
    const expenseName = financeEntryName("private", testInfo.workerIndex);

    await gotoHydrated(page, "/finance");
    await page.getByTestId("finance-tab-private").click();
    await expect(page.getByTestId("finance-private-summary")).toBeVisible();
    await page.getByTestId("finance-add-private").click();
    await expect(page.getByTestId("finance-private-new")).toBeVisible();
    await page.getByTestId("finance-private-description").fill(expenseName);
    await page.getByTestId("finance-private-amount").fill("25.00");
    await page.getByTestId("finance-private-date").fill(financeToday());
    await page.getByTestId("finance-expense-receipt").setInputFiles({
      name: "privat.pdf",
      mimeType: "application/pdf",
      buffer: Buffer.from("%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n"),
    });
    await expect(page.getByTestId("finance-expense-receipt-name")).toHaveText(
      "privat.pdf",
    );
    await page.getByTestId("finance-save-private").click();

    await page.waitForURL(/\/finance\/private\/[0-9a-f-]{36}$/);
    rememberFinanceId(page, bag, "privateExpenses");
    await expect(page.getByTestId("finance-private-detail")).toBeVisible();
    await expect(
      page.getByRole("heading", { name: expenseName }),
    ).toBeVisible();
    await expect(
      page.getByTestId("finance-private-summary-detail"),
    ).toContainText(/25[.,]00 €/);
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

  test("participant edits an expense", async ({ page }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    const editedName = financeEntryName("expense edited", testInfo.workerIndex);
    const expenseId = await createBandExpense(page.request, expenseName, bag);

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

  test("participant deletes an unrepaid expense", async ({
    page,
  }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    const expenseId = await createBandExpense(page.request, expenseName, bag);

    await gotoHydrated(page, `/finance/expense/${expenseId}`);
    await page.getByTestId("finance-delete-expense").click();
    await page.getByTestId("finance-confirm-delete").click();
    await expect(page.getByTestId("finance-page")).toBeVisible();
    await expect(
      page.getByTestId("finance-expense-row").filter({ hasText: expenseName }),
    ).toHaveCount(0);
  });

  test("year filter shows earlier expenses", async ({ page }, testInfo) => {
    const expenseName = financeEntryName("last year", testInfo.workerIndex);
    const lastYear = new Date().getFullYear() - 1;
    await createExpense(
      page.request,
      {
        description: expenseName,
        amount_cents: EXPENSE_CENTS,
        spent_on: `${lastYear}-06-01`,
        paid_by: await currentMemberId(page.request),
      },
      bag,
    );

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
