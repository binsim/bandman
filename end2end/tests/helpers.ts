import type { BrowserContext, Page } from "@playwright/test";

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
  await page.locator("[data-testid='topbar']").waitFor({ state: "visible" });
  await page
    .locator("body[data-hydrated='true']")
    .waitFor({ state: "attached" });
}

export async function gotoHydrated(page: Page, path: string): Promise<void> {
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
    throw new Error(
      `Setup link failed: ${link.status()} ${await link.text()}`,
    );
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

export async function reloadHydrated(page: Page): Promise<void> {
  await page.reload();
  await waitForHydration(page);
}
