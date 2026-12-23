import type { APIRequestContext } from "@playwright/test";

export const FINANCE_TEST_PREFIX = "E2E Finance ";

export type FinancePerson = { id: string; name: string };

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

export async function createExpense(
  request: APIRequestContext,
  expense: {
    description: string;
    amount_cents: number;
    spent_on: string;
    paid_by: string;
  },
): Promise<string> {
  const response = await request.post("/api/finance_save_expense", {
    data: { draft: { id: null, ...expense } },
  });
  if (!response.ok()) {
    throw new Error(`Could not create expense: ${await response.text()}`);
  }
  return (await response.json()) as string;
}

export async function createGig(
  request: APIRequestContext,
  gig: {
    name: string;
    played_on: string;
    fee_cents: number | null;
    member_ids?: string[];
    repayments?: { expense_id: string; amount_cents: number }[];
  },
): Promise<string> {
  const response = await request.post("/api/finance_save_gig", {
    data: {
      draft: {
        id: null,
        name: gig.name,
        played_on: gig.played_on,
        fee_cents: gig.fee_cents,
        member_ids: gig.member_ids ?? [],
        costs: [],
        repayments: gig.repayments ?? [],
      },
    },
  });
  if (!response.ok()) {
    throw new Error(`Could not create gig: ${await response.text()}`);
  }
  return (await response.json()) as string;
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

export async function cleanupFinanceTestData(
  request: APIRequestContext,
  names?: string[],
): Promise<void> {
  const first = await request.post("/api/finance_overview", {
    form: { year: String(new Date().getFullYear()) },
  });
  if (!first.ok()) {
    throw new Error(`Could not list finances: ${await first.text()}`);
  }
  const overview = (await first.json()) as { years: number[] };
  const gigIds = new Set<string>();
  const expenseIds = new Set<string>();
  const matches = (value: string) =>
    names ? names.includes(value) : value.startsWith(FINANCE_TEST_PREFIX);

  for (const year of overview.years) {
    const response = await request.post("/api/finance_overview", {
      form: { year: String(year) },
    });
    if (!response.ok()) {
      throw new Error(
        `Could not list finances for ${year}: ${await response.text()}`,
      );
    }
    const data = (await response.json()) as {
      gigs: { id: string; name: string }[];
      expenses: { id: string; description: string }[];
    };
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
  }

  for (const gigId of gigIds) {
    await deleteGig(request, gigId);
  }
  for (const expenseId of expenseIds) {
    await deleteExpense(request, expenseId);
  }
}
