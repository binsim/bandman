import { expect, test } from "@playwright/test";
import { PARTICIPANT_FILE, gotoHydrated } from "../helpers";
import {
  cleanupFinanceBag,
  createBandExpense,
  emptyFinanceBag,
  financeEntryName,
  repaymentAmount,
} from "./fixtures";

test.describe("Finance forms", () => {
  test.use({ storageState: PARTICIPANT_FILE });
  const bag = emptyFinanceBag();

  test.afterEach(async ({ page }) => {
    await cleanupFinanceBag(page.request, bag);
  });

  test("gig form shows repayment errors next to the repayments", async ({
    page,
  }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    await createBandExpense(page.request, expenseName, bag);

    await gotoHydrated(page, "/finance/gig/new");
    await page
      .getByTestId("finance-gig-name")
      .fill(financeEntryName("gig", testInfo.workerIndex));
    await page.getByTestId("finance-gig-fee").fill("10.00");
    await repaymentAmount(page, expenseName).fill("50.00");
    await repaymentAmount(page, expenseName).blur();

    const repayments = page.locator("section.card").filter({
      has: page.getByTestId("finance-repayments"),
    });
    const amount = repaymentAmount(page, expenseName);
    await expect(amount).toHaveAttribute("aria-invalid", "true");
    await expect(repayments.getByTestId("finance-error")).toContainText(
      /fee after costs|Gage nach Kosten/,
    );
    await page.getByTestId("finance-save-gig").click();
    await expect(page.getByTestId("finance-gig-new")).toBeVisible();
  });

  test("gig form keeps member shares in repayment checks when costs change", async ({
    page,
  }, testInfo) => {
    const expenseName = financeEntryName("expense", testInfo.workerIndex);
    await createBandExpense(page.request, expenseName, bag);

    await gotoHydrated(page, "/finance/gig/new");
    await page
      .getByTestId("finance-gig-name")
      .fill(financeEntryName("gig", testInfo.workerIndex));
    await page.getByTestId("finance-gig-fee").fill("90.00");
    await page.getByTestId("finance-members-share").check();
    await repaymentAmount(page, expenseName).fill("50.00");
    await page.getByTestId("finance-add-cost").click();
    await page.getByTestId("finance-cost-description").fill("PA");
    await page.getByTestId("finance-cost-amount").fill("30.00");

    const amount = repaymentAmount(page, expenseName);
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

  test("expense form rejects an invalid amount", async ({ page }, testInfo) => {
    await gotoHydrated(page, "/finance/expense/new");
    await page
      .getByTestId("finance-expense-description")
      .fill(financeEntryName("invalid", testInfo.workerIndex));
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
});
