import {
  expect,
  type APIRequestContext,
  type Locator,
  type Page,
} from "@playwright/test";
import { deleteSong } from "./wishlist-fixtures";

export type PlanSectionName = "preparing" | "next" | "repeat";

export function planSection(page: Page, section: PlanSectionName) {
  return page.locator(`[data-plan-section="${section}"]`);
}

export function planEntry(page: Page, title: string) {
  return page.getByTestId("plan-entry").filter({
    has: page.getByText(title, { exact: true }),
  });
}

export async function addCatalogEntry(
  page: Page,
  section: PlanSectionName,
  title: string,
): Promise<void> {
  await planSection(page, section).getByTestId("plan-add").click();
  await expect(page.getByTestId("plan-add-dialog")).toBeVisible();
  await page.getByTestId("plan-add-search").fill(title);
  await page
    .getByTestId("plan-add-candidate")
    .filter({
      has: page.locator(".plan-add-candidate-title", { hasText: title }),
    })
    .click();
  await expect(page.getByTestId("plan-add-dialog")).toBeHidden();
  await expect(
    planSection(page, section).getByText(title, { exact: true }),
  ).toBeVisible();
}

export async function addSpecialWish(
  page: Page,
  section: PlanSectionName,
  wish: { title: string; artist?: string; link?: string },
): Promise<void> {
  await planSection(page, section).getByTestId("plan-add").click();
  await expect(page.getByTestId("plan-add-dialog")).toBeVisible();
  await expect(page.getByTestId("plan-add-search")).toBeFocused();
  await page.getByTestId("plan-add-search").fill(wish.title);
  await page.getByTestId("plan-add-special").click();
  await expect(page.getByTestId("plan-special-title")).toHaveValue(wish.title);
  if (wish.artist) {
    await page.getByTestId("plan-special-artist").fill(wish.artist);
  }
  if (wish.link) {
    await page.getByTestId("plan-special-link").fill(wish.link);
  }
  await page.getByTestId("plan-special-save").click();
  await expect(page.getByTestId("plan-add-dialog")).toBeHidden();
  await expect(
    planSection(page, section).getByText(wish.title, { exact: true }),
  ).toBeVisible();
}

export async function addPlanSong(
  request: APIRequestContext,
  songId: string,
  section: PlanSectionName,
): Promise<void> {
  const response = await request.post("/api/plan_add_entry", {
    form: { "entry[Song]": songId, section },
  });
  if (!response.ok()) {
    throw new Error(`Could not add song to plan: ${await response.text()}`);
  }
}

export async function addPlanMedley(
  request: APIRequestContext,
  medleyId: string,
  section: PlanSectionName,
): Promise<void> {
  const response = await request.post("/api/plan_add_entry", {
    form: { "entry[Medley]": medleyId, section },
  });
  if (!response.ok()) {
    throw new Error(`Could not add medley to plan: ${await response.text()}`);
  }
}

export async function addPlanSpecial(
  request: APIRequestContext,
  section: PlanSectionName,
  wish: { title: string; artist?: string; link?: string },
): Promise<{ id: string; songId: string }> {
  const response = await request.post("/api/plan_add_special", {
    form: {
      title: wish.title,
      artist: wish.artist ?? "",
      link: wish.link ?? "",
      section,
    },
  });
  if (!response.ok()) {
    throw new Error(`Could not add special wish: ${await response.text()}`);
  }
  const entry = (await response.json()) as {
    id: string;
    kind: { Song: string };
  };
  return { id: entry.id, songId: entry.kind.Song };
}

export async function disposePlanSong(
  request: APIRequestContext,
  songId: string,
  deleteSong: boolean,
): Promise<void> {
  const response = await request.post("/api/plan_dispose_item", {
    form: { item_id: songId, delete_song: deleteSong },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not dispose plan song ${songId}: ${await response.text()}`,
    );
  }
}

export async function dragPlanEntry(
  page: Page,
  source: Locator,
  target: Locator,
  apiPath = "/api/plan_move_entry",
): Promise<void> {
  await expect(source).toBeVisible();
  await source.evaluate((element) => element.scrollIntoView({ block: "end" }));
  const startBox = (await source.boundingBox())!;
  const startX = startBox.x + 12;
  const startY = startBox.y + 12;
  await page.mouse.move(startX, startY);
  await page.mouse.down();
  await page.mouse.move(startX + 20, startY + 16, { steps: 4 });
  await expect(target).toBeVisible();
  await target.evaluate((element) =>
    element.scrollIntoView({ inline: "nearest", block: "nearest" }),
  );
  const dropBox = (await target.boundingBox())!;
  await page.mouse.move(
    dropBox.x + dropBox.width / 2,
    dropBox.y + dropBox.height / 2,
    { steps: 10 },
  );
  await Promise.all([
    page.waitForResponse((response) => response.url().includes(apiPath)),
    page.mouse.up(),
  ]);
}

type PlanListSong = {
  id: string;
  title: string;
  plan_only: boolean;
};

export async function cleanupPlanEntries(
  request: APIRequestContext,
  titles: string[],
): Promise<void> {
  const response = await request.post("/api/plan_list");
  if (!response.ok()) {
    throw new Error(
      `Could not list plan for cleanup: ${await response.text()}`,
    );
  }
  const data = (await response.json()) as { catalog: PlanListSong[] };
  const titleSet = new Set(titles);
  const songIds = data.catalog
    .filter((song) => song.plan_only && titleSet.has(song.title))
    .map((song) => song.id);
  for (const id of songIds) {
    await disposePlanSong(request, id, true);
  }
}

export async function deleteSongs(
  request: APIRequestContext,
  songIds: string[],
): Promise<void> {
  for (const id of songIds) {
    await deleteSong(request, id);
  }
}
