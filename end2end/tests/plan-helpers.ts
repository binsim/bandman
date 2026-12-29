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

export function planAddCandidate(page: Page, title: string) {
  return page.getByTestId("plan-add-candidate").filter({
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
  await planAddCandidate(page, title).click();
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

export async function addPlanEntry(
  request: APIRequestContext,
  entry: { song: string } | { medley: string },
  section: PlanSectionName,
): Promise<void> {
  const form =
    "song" in entry
      ? { "entry[Song]": entry.song, section }
      : { "entry[Medley]": entry.medley, section };
  const response = await request.post("/api/plan_add_entry", { form });
  if (!response.ok()) {
    throw new Error(`Could not add entry to plan: ${await response.text()}`);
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

async function settledBox(locator: Locator) {
  await expect(locator).toBeVisible();
  let previous = await locator.boundingBox();
  let stableCount = 0;
  await expect
    .poll(async () => {
      const next = await locator.boundingBox();
      const stable =
        previous !== null &&
        next !== null &&
        Math.abs(previous.x - next.x) < 0.5 &&
        Math.abs(previous.y - next.y) < 0.5 &&
        Math.abs(previous.width - next.width) < 0.5 &&
        Math.abs(previous.height - next.height) < 0.5;
      previous = next;
      stableCount = stable ? stableCount + 1 : 0;
      return stableCount >= 3;
    })
    .toBe(true);
  return previous!;
}

export async function dragPlanEntry(
  page: Page,
  source: Locator,
  target: Locator,
  apiPath: string | null = "/api/plan_move_entry",
): Promise<void> {
  await startPlanDrag(page, source);
  await target.evaluate((element) =>
    element.scrollIntoView({ inline: "nearest", block: "nearest" }),
  );
  const dropBox = await settledBox(target);
  const dropOnSection =
    (await target.getAttribute("data-plan-section")) !== null;
  await page.mouse.move(
    dropBox.x + dropBox.width / 2,
    dropOnSection
      ? dropBox.y + dropBox.height / 2
      : dropBox.y + Math.min(16, dropBox.height / 3),
    { steps: 10 },
  );
  if (apiPath) {
    const [response] = await Promise.all([
      page.waitForResponse((response) => response.url().includes(apiPath)),
      page.mouse.up(),
    ]);
    if (!response.ok()) {
      throw new Error(
        `Plan drag request failed: ${response.status()} ${await response.text()}`,
      );
    }
    return;
  }
  await page.mouse.up();
}

export async function startPlanDrag(
  page: Page,
  source: Locator,
): Promise<void> {
  await page.evaluate(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
  await source.evaluate((element) => element.scrollIntoView({ block: "end" }));
  const startBox = await settledBox(source);
  const startX = startBox.x + 24;
  const startY = startBox.y + Math.min(24, startBox.height / 3);
  await page.mouse.move(startX, startY);
  await page.mouse.down();
  await page.mouse.move(startX + 20, startY + 16, { steps: 4 });
  await expect(source).toHaveClass(/is-pointer-dragging/);
}

type PlanListSong = {
  id: string;
  title: string;
  plan_only: boolean;
};

export async function cleanupPlanSongs(
  request: APIRequestContext,
  songIds: string[],
): Promise<void> {
  for (const id of songIds) {
    const disposed = await request.post("/api/plan_dispose_item", {
      form: { item_id: id, delete_song: true },
    });
    if (disposed.ok()) {
      continue;
    }
    await deleteSong(request, id);
  }
}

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
  await cleanupPlanSongs(request, songIds);
}

export async function expectProgramHasTitle(
  request: APIRequestContext,
  title: string,
  present = true,
): Promise<void> {
  const program = await request.post("/api/program_list");
  expect(program.ok()).toBeTruthy();
  const programData = (await program.json()) as {
    items: { title: string }[];
  };
  expect(programData.items.some((item) => item.title === title)).toBe(present);
}

export async function deleteSongs(
  request: APIRequestContext,
  songIds: string[],
): Promise<void> {
  for (const id of songIds) {
    await deleteSong(request, id);
  }
}
