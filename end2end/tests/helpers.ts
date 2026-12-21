import type { Page } from "@playwright/test";

export const ADMIN_FILE = "playwright/.auth/admin.json";
export const PARTICIPANT_FILE = "playwright/.auth/participant.json";
export const MEMBER_FILE = "playwright/.auth/member.json";
export const PARTICIPANT_USERNAME = "TestParticipant";
export const MEMBER_USERNAME = "TestMember";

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

export async function reloadHydrated(page: Page): Promise<void> {
  await page.reload();
  await waitForHydration(page);
}
