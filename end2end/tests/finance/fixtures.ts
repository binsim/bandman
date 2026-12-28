import type { APIRequestContext, Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { MEMBER_USERNAME } from "../helpers";

export const FINANCE_TEST_PREFIX = "E2E Finance ";
export const FINANCE_BOOKS_LOCK = "finance-books";

const fixtureDir = join(__dirname, "../../playwright");
export const testRunId = readFileSync(
  join(fixtureDir, ".e2e-run-id"),
  "utf8",
).trim();

type FinanceOverview = {
  years: number[];
  gigs: { id: string; name: string }[];
  expenses: { id: string; description: string }[];
};

type PrivateOverview = {
  years: number[];
  expenses: { id: string; description: string }[];
};

type GigDetail = {
  claims: { member_id: string; name: string; due_cents: number }[];
};

export type FinanceBag = {
  gigs: string[];
  expenses: string[];
  privateExpenses: string[];
};

const memberIds = new Map<string, string>();

export function emptyFinanceBag(): FinanceBag {
  return { gigs: [], expenses: [], privateExpenses: [] };
}

export function financeToday(): string {
  return isoDate(new Date());
}

export function financeYesterday(): string {
  const date = new Date();
  date.setDate(date.getDate() - 1);
  return isoDate(date);
}

function isoDate(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

export function financeEntryName(
  kind: string,
  workerIndex: number,
  bag?: FinanceBag,
): string {
  return `${FINANCE_TEST_PREFIX}${kind} ${testRunId} w${workerIndex} ${Date.now()}`;
}

export function financeIdFromUrl(page: Page): string {
  const id = new URL(page.url()).pathname.split("/").filter(Boolean).pop();
  if (!id) {
    throw new Error(`Could not read a finance id from ${page.url()}`);
  }
  return id;
}

export function rememberFinanceId(
  page: Page,
  bag: FinanceBag,
  kind: keyof FinanceBag,
): string {
  const id = financeIdFromUrl(page);
  if (!bag[kind].includes(id)) {
    bag[kind].push(id);
  }
  return id;
}

export async function currentMemberId(
  request: APIRequestContext,
): Promise<string> {
  const response = await request.post("/api/current_member");
  if (!response.ok()) {
    throw new Error(`Could not load current member: ${await response.text()}`);
  }
  const member = (await response.json()) as { id: string } | null;
  if (!member) {
    throw new Error("Current member is missing");
  }
  return member.id;
}

export async function createBandExpense(
  request: APIRequestContext,
  description: string,
  bag?: FinanceBag,
): Promise<string> {
  return createExpense(
    request,
    {
      description,
      amount_cents: 8_000,
      spent_on: financeToday(),
      paid_by: await currentMemberId(request),
    },
    bag,
  );
}

export async function memberIdFromGigForm(
  request: APIRequestContext,
  name: string = MEMBER_USERNAME,
): Promise<string> {
  const cached = memberIds.get(name);
  if (cached) {
    return cached;
  }
  const response = await request.post("/api/finance_gig_form", {
    data: { gig_id: null },
  });
  if (!response.ok()) {
    throw new Error(`Could not load gig form: ${await response.text()}`);
  }
  const form = (await response.json()) as {
    people: { id: string; name: string }[];
  };
  const member = form.people.find((item) => item.name === name);
  if (!member) {
    throw new Error(`${name} was not found`);
  }
  memberIds.set(name, member.id);
  return member.id;
}

export async function createExpense(
  request: APIRequestContext,
  expense: {
    description: string;
    amount_cents: number;
    spent_on: string;
    paid_by: string;
  },
  bag?: FinanceBag,
): Promise<string> {
  const response = await request.post("/api/finance_save_expense", {
    data: { draft: { id: null, ...expense } },
  });
  if (!response.ok()) {
    throw new Error(`Could not create expense: ${await response.text()}`);
  }
  const id = (await response.json()) as string;
  bag?.expenses.push(id);
  return id;
}

export async function createPrivateExpense(
  request: APIRequestContext,
  expense: {
    description: string;
    amount_cents: number;
    spent_on: string;
  },
  bag?: FinanceBag,
): Promise<string> {
  const response = await request.post("/api/finance_save_private_expense", {
    data: { draft: { id: null, ...expense } },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not create private expense: ${await response.text()}`,
    );
  }
  const id = (await response.json()) as string;
  bag?.privateExpenses.push(id);
  return id;
}

export async function createGig(
  request: APIRequestContext,
  gig: {
    name: string;
    played_on: string;
    fee_cents: number | null;
    member_ids?: string[];
    costs?: {
      description: string;
      amount_cents: number;
      paid_by: string | null;
    }[];
    repayments?: { expense_id: string; amount_cents: number }[];
  },
  bag?: FinanceBag,
): Promise<string> {
  const response = await request.post("/api/finance_save_gig", {
    data: {
      draft: {
        id: null,
        name: gig.name,
        played_on: gig.played_on,
        fee_cents: gig.fee_cents,
        member_ids: gig.member_ids ?? [],
        costs: gig.costs ?? [],
        repayments: gig.repayments ?? [],
      },
    },
  });
  if (!response.ok()) {
    throw new Error(`Could not create gig: ${await response.text()}`);
  }
  const id = (await response.json()) as string;
  bag?.gigs.push(id);
  return id;
}

export async function gigClaims(
  request: APIRequestContext,
  gigId: string,
): Promise<{ member_id: string; name: string; due_cents: number }[]> {
  const response = await request.post("/api/finance_gig", {
    form: { gig_id: gigId },
  });
  if (!response.ok()) {
    throw new Error(`Could not load gig ${gigId}: ${await response.text()}`);
  }
  return ((await response.json()) as GigDetail).claims;
}

export function payoutInput(cents: number): string {
  return (cents / 100).toFixed(2);
}

export async function fillPayouts(
  page: Page,
  claims: { name: string; due_cents: number; member_id: string }[],
  paidCents?: (claim: {
    name: string;
    due_cents: number;
    member_id: string;
  }) => number,
): Promise<void> {
  for (const claim of claims) {
    const amount = paidCents ? paidCents(claim) : claim.due_cents;
    await page
      .getByTestId("finance-claim-row")
      .filter({ hasText: claim.name })
      .getByTestId("finance-payout-amount")
      .fill(payoutInput(amount));
  }
}

export function repaymentAmount(page: Page, expenseName: string) {
  return page
    .getByTestId("finance-repayments")
    .locator("label")
    .filter({ hasText: expenseName })
    .getByTestId("finance-repayment-amount");
}

export async function attachReceipt(
  page: Page,
  filename: string,
): Promise<void> {
  await page.getByTestId("finance-expense-receipt").setInputFiles({
    name: filename,
    mimeType: "application/pdf",
    buffer: Buffer.from("%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n"),
  });
  await page.getByTestId("finance-expense-receipt-link").waitFor();
}

export async function deleteGig(
  request: APIRequestContext,
  gigId: string,
): Promise<void> {
  const response = await request.post("/api/finance_delete_gig", {
    form: { gig_id: gigId },
  });
  if (!response.ok()) {
    throw new Error(`Could not delete gig ${gigId}: ${await response.text()}`);
  }
}

export async function deleteExpense(
  request: APIRequestContext,
  expenseId: string,
): Promise<void> {
  const response = await request.post("/api/finance_delete_expense", {
    form: { expense_id: expenseId },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not delete expense ${expenseId}: ${await response.text()}`,
    );
  }
}

export async function deletePrivateExpense(
  request: APIRequestContext,
  expenseId: string,
): Promise<void> {
  const response = await request.post("/api/finance_delete_private_expense", {
    form: { expense_id: expenseId },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not delete private expense ${expenseId}: ${await response.text()}`,
    );
  }
}

async function ignoreMissing(deleteEntry: () => Promise<void>): Promise<void> {
  try {
    await deleteEntry();
  } catch (error) {
    if (!/not found/i.test(String(error))) {
      throw error;
    }
  }
}

export async function cleanupFinanceBag(
  request: APIRequestContext,
  bag: FinanceBag,
): Promise<void> {
  for (const gigId of bag.gigs) {
    await ignoreMissing(() => deleteGig(request, gigId));
  }
  for (const expenseId of bag.expenses) {
    await ignoreMissing(() => deleteExpense(request, expenseId));
  }
  for (const expenseId of bag.privateExpenses) {
    await ignoreMissing(() => deletePrivateExpense(request, expenseId));
  }
  bag.gigs.length = 0;
  bag.expenses.length = 0;
  bag.privateExpenses.length = 0;
}

async function loadOverview(
  request: APIRequestContext,
  year: number,
): Promise<FinanceOverview> {
  const response = await request.post("/api/finance_overview", {
    form: { year: String(year) },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not list finances for ${year}: ${await response.text()}`,
    );
  }
  return (await response.json()) as FinanceOverview;
}

export async function cleanupFinanceTestData(
  request: APIRequestContext,
  names?: string[],
  options?: { allYears?: boolean },
): Promise<void> {
  const currentYear = new Date().getFullYear();
  const first = await loadOverview(request, currentYear);
  const years = options?.allYears ? first.years : [currentYear];
  const gigIds = new Set<string>();
  const expenseIds = new Set<string>();
  const matches = (value: string) =>
    names ? names.includes(value) : value.startsWith(FINANCE_TEST_PREFIX);

  const collect = (data: FinanceOverview) => {
    for (const gig of data.gigs) {
      if (matches(gig.name)) {
        gigIds.add(gig.id);
      }
    }
    for (const expense of data.expenses) {
      if (matches(expense.description)) {
        expenseIds.add(expense.id);
      }
    }
  };

  collect(first);
  for (const year of years) {
    if (year !== currentYear) {
      collect(await loadOverview(request, year));
    }
  }

  await Promise.all([...gigIds].map((gigId) => deleteGig(request, gigId)));
  await Promise.all(
    [...expenseIds].map((expenseId) => deleteExpense(request, expenseId)),
  );
  await cleanupPrivateTestData(request, names, options);
}

async function loadPrivateOverview(
  request: APIRequestContext,
  year: number,
): Promise<PrivateOverview> {
  const response = await request.post("/api/finance_private_overview", {
    form: { year: String(year) },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not list private finances for ${year}: ${await response.text()}`,
    );
  }
  return (await response.json()) as PrivateOverview;
}

async function cleanupPrivateTestData(
  request: APIRequestContext,
  names?: string[],
  options?: { allYears?: boolean },
): Promise<void> {
  const currentYear = new Date().getFullYear();
  const first = await loadPrivateOverview(request, currentYear);
  const years = options?.allYears ? first.years : [currentYear];
  const expenseIds = new Set<string>();
  const matches = (value: string) =>
    names ? names.includes(value) : value.startsWith(FINANCE_TEST_PREFIX);

  const collect = (data: PrivateOverview) => {
    for (const expense of data.expenses) {
      if (matches(expense.description)) {
        expenseIds.add(expense.id);
      }
    }
  };

  collect(first);
  for (const year of years) {
    if (year !== currentYear) {
      collect(await loadPrivateOverview(request, year));
    }
  }

  await Promise.all(
    [...expenseIds].map((expenseId) =>
      deletePrivateExpense(request, expenseId),
    ),
  );
}
