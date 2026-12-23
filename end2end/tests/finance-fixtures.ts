import type { APIRequestContext } from "@playwright/test";

export const FINANCE_TEST_PREFIX = "E2E Finance ";

type FinanceOverview = {
  years: number[];
  gigs: { id: string; name: string }[];
  expenses: { id: string; description: string }[];
};

type GigDetail = {
  claims: { name: string; due_cents: number }[];
};

let cachedMemberId: string | undefined;

export async function currentMemberId(
  request: APIRequestContext,
): Promise<string> {
  if (cachedMemberId) {
    return cachedMemberId;
  }
  const response = await request.post("/api/current_member");
  if (!response.ok()) {
    throw new Error(`Could not load current member: ${await response.text()}`);
  }
  const member = (await response.json()) as { id: string } | null;
  if (!member) {
    throw new Error("Current member is missing");
  }
  cachedMemberId = member.id;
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

export async function gigDueCents(
  request: APIRequestContext,
  gigId: string,
  personName: string,
): Promise<number> {
  const response = await request.post("/api/finance_gig", {
    form: { gig_id: gigId },
  });
  if (!response.ok()) {
    throw new Error(`Could not load gig ${gigId}: ${await response.text()}`);
  }
  const detail = (await response.json()) as GigDetail;
  const claim = detail.claims.find((item) => item.name === personName);
  if (!claim) {
    throw new Error(`No settlement for ${personName}`);
  }
  return claim.due_cents;
}

export function payoutInput(cents: number): string {
  return (cents / 100).toFixed(2);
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
}
