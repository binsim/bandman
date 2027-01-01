import { execFileSync } from "node:child_process";
import type { APIRequestContext, BrowserContext, Page } from "@playwright/test";
import { stubSongLookup } from "./song-lookup-stub";

export const ADMIN_FILE = "playwright/.auth/admin.json";
export const PARTICIPANT_FILE = "playwright/.auth/participant.json";
export const MEMBER_FILE = "playwright/.auth/member.json";
export const PARTICIPANT_USERNAME = "TestParticipant";
export const MEMBER_USERNAME = "TestMember";
export const ADMIN_USERNAME = process.env.ADMIN_NAME ?? "Admin";
export const ADMIN_PASSWORD =
  process.env.ADMIN_PASSWORD ?? "change-me-admin-password";
export const MEMBER_PASSWORD = "member-password-1";
export const PARTICIPANT_PASSWORD = "participant-password-1";

export function isArraySorted(arr: string[]): boolean {
  for (let i = 0; i < arr.length - 1; i++) {
    if (arr[i].localeCompare(arr[i + 1]) > 0) {
      return false;
    }
  }
  return true;
}

export async function waitForHydration(page: Page): Promise<void> {
  await page.locator("main").waitFor({ state: "visible" });
  await page
    .locator("body[data-hydrated='true']")
    .waitFor({ state: "attached" });
}

const stubbedPages = new WeakSet<Page>();

export async function gotoHydrated(page: Page, path: string): Promise<void> {
  if (!stubbedPages.has(page)) {
    stubbedPages.add(page);
    await stubSongLookup(page);
  }
  await page.goto(path);
  await waitForHydration(page);
}

export async function setPassword(
  context: BrowserContext,
  name: string,
  password: string,
) {
  const members = await (
    await context.request.post("/api/admin_list_members")
  ).json();
  const member = members.find((user: { name: string }) => user.name === name);
  if (!member) {
    throw new Error(`Member ${name} was not found`);
  }
  const link = await context.request.post("/api/admin_create_setup_link", {
    form: { member_id: member.id },
  });
  if (!link.ok()) {
    throw new Error(`Setup link failed: ${link.status()} ${await link.text()}`);
  }
  const path = (await link.json()) as string;
  const token = path.split("/").pop();
  const saved = await context.request.post(
    "/api/set_password_with_setup_link",
    {
      form: { token, password },
    },
  );
  if (!saved.ok()) {
    throw new Error(
      `Setting password failed: ${saved.status()} ${await saved.text()}`,
    );
  }
}

function assertMemberId(memberId: string): void {
  if (
    !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(
      memberId,
    )
  ) {
    throw new Error(`Invalid member id: ${memberId}`);
  }
}

function runSql(sql: string): void {
  const container = execFileSync(
    "docker",
    ["ps", "-q", "--filter", "publish=5432"],
    { encoding: "utf8" },
  )
    .trim()
    .split("\n")[0];
  if (!container) {
    throw new Error("No Postgres container is published on port 5432");
  }
  execFileSync("docker", [
    "exec",
    container,
    "psql",
    "-U",
    process.env.POSTGRES_USER ?? "bandman",
    "-d",
    process.env.POSTGRES_DB ?? "bandman",
    "-v",
    "ON_ERROR_STOP=1",
    "-c",
    sql,
  ]);
}

export function expireSetupLink(memberId: string): void {
  assertMemberId(memberId);
  runSql(
    `UPDATE members SET setup_expires_at = NOW() - INTERVAL '1 hour' WHERE id = '${memberId}'`,
  );
}

export function lockMember(memberId: string, seconds: number): void {
  assertMemberId(memberId);
  if (!Number.isInteger(seconds) || seconds < 1) {
    throw new Error(`Invalid lock duration: ${seconds}`);
  }
  runSql(
    `UPDATE members SET locked_until = NOW() + INTERVAL '${seconds} seconds' WHERE id = '${memberId}'`,
  );
}

export function unlockMember(memberId: string): void {
  assertMemberId(memberId);
  runSql(`UPDATE members SET locked_until = NULL WHERE id = '${memberId}'`);
}

const TEST_MEMBER_UUID =
  "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";
const TEST_MEMBER_NAME = new RegExp(
  `^(?:${MEMBER_USERNAME}|${PARTICIPANT_USERNAME}|${TEST_MEMBER_UUID}(?: Edited)?|(?:AAA|BBB|CCC|DDD) ${TEST_MEMBER_UUID}|(?:Setup|Expired|Password|Confirm|Inactive|Lock) \\d+)$`,
  "i",
);
const ADMIN_TEST_MEMBER_NAME = new RegExp(
  `^(?:${TEST_MEMBER_UUID}(?: Edited)?|(?:AAA|BBB|CCC|DDD) ${TEST_MEMBER_UUID})$`,
  "i",
);

export function isTestMemberName(name: string): boolean {
  return TEST_MEMBER_NAME.test(name);
}

export function isAdminTestMemberName(name: string): boolean {
  return ADMIN_TEST_MEMBER_NAME.test(name);
}

function detachTestMemberFinanceRecords(memberIds: string[]): void {
  if (memberIds.length === 0) {
    return;
  }
  for (const memberId of memberIds) {
    assertMemberId(memberId);
  }
  const ids = memberIds.map((memberId) => `'${memberId}'`).join(", ");
  runSql(
    `DELETE FROM finance_gig_payouts WHERE member_id IN (${ids});
     DELETE FROM finance_gig_participants WHERE member_id IN (${ids});
     DELETE FROM finance_gig_costs WHERE paid_by IN (${ids});`,
  );
}

export async function cleanupTestMembers(
  request: APIRequestContext,
  matches: (name: string) => boolean = isTestMemberName,
): Promise<void> {
  const response = await request.post("/api/admin_list_members");
  if (!response.ok()) {
    throw new Error(
      `Could not list members for test cleanup: ${await response.text()}`,
    );
  }
  const members = (await response.json()) as { id: string; name: string }[];
  const leftovers = members.filter((member) => matches(member.name));
  detachTestMemberFinanceRecords(leftovers.map((member) => member.id));
  for (const member of leftovers) {
    const deleted = await request.post("/api/admin_delete_member", {
      form: { member_id: member.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete test member "${member.name}": ${await deleted.text()}`,
      );
    }
  }
}

export async function reloadHydrated(page: Page): Promise<void> {
  await page.reload();
  await waitForHydration(page);
}
