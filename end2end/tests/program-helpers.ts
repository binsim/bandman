import {
  expect,
  type APIRequestContext,
  type Locator,
  type Page,
} from "@playwright/test";
import { moveSongToCategory } from "./wishlist-fixtures";

export { moveSongToCategory };

export function category(page: Page, name: string) {
  return page
    .getByTestId("program-category")
    .filter({ has: page.getByRole("heading", { name, exact: true }) });
}

export function entry(page: Page, title: string) {
  return page.getByTestId("program-entry").filter({
    has: page.getByText(title, { exact: true }),
  });
}

export async function createCategory(
  request: APIRequestContext,
  name: string,
): Promise<string> {
  const response = await request.post("/api/admin_create_song_category", {
    form: { name },
  });
  expect(response.ok(), await response.text()).toBeTruthy();
  return ((await response.json()) as { id: string }).id;
}

export async function createMedley(
  request: APIRequestContext,
  itemIds: string[],
  name: string,
  categoryId: string,
): Promise<string> {
  const body = new URLSearchParams();
  itemIds.forEach((id, index) => body.append(`item_ids[${index}]`, id));
  body.set("name", name);
  body.set("category_id", categoryId);
  const response = await request.post("/api/wishlist_create_medley", {
    headers: { "content-type": "application/x-www-form-urlencoded" },
    data: body.toString(),
  });
  expect(response.ok(), await response.text()).toBeTruthy();
  return (await response.json()) as string;
}

export async function moveSongToProgram(
  request: APIRequestContext,
  itemId: string,
): Promise<void> {
  const response = await request.post("/api/wishlist_move_to_program", {
    form: { item_id: itemId },
  });
  expect(response.ok(), await response.text()).toBeTruthy();
}

export async function moveMedleyToProgram(
  request: APIRequestContext,
  medleyId: string,
): Promise<void> {
  const response = await request.post("/api/wishlist_move_medley_to_program", {
    form: { medley_id: medleyId },
  });
  expect(response.ok(), await response.text()).toBeTruthy();
}

export type ProgramLayoutEntry = { song: string } | { medley: string };

export type ProgramLayoutRound = {
  round_id: string | null;
  entries: ProgramLayoutEntry[];
};

export async function createRound(
  request: APIRequestContext,
  categoryId: string,
): Promise<string> {
  const response = await request.post("/api/program_create_round", {
    form: { category_id: categoryId },
  });
  expect(response.ok(), await response.text()).toBeTruthy();
  return ((await response.json()) as { id: string }).id;
}

export async function saveLayout(
  request: APIRequestContext,
  categoryId: string,
  rounds: ProgramLayoutRound[],
): Promise<void> {
  const body = new URLSearchParams();
  body.set("category_id", categoryId);
  rounds.forEach((round, roundIndex) => {
    if (round.round_id) {
      body.set(`rounds[${roundIndex}][round_id]`, round.round_id);
    }
    round.entries.forEach((entry, entryIndex) => {
      if ("song" in entry) {
        body.set(
          `rounds[${roundIndex}][entries][${entryIndex}][Song]`,
          entry.song,
        );
      } else {
        body.set(
          `rounds[${roundIndex}][entries][${entryIndex}][Medley]`,
          entry.medley,
        );
      }
    });
  });
  const response = await request.post("/api/program_save_layout", {
    headers: { "content-type": "application/x-www-form-urlencoded" },
    data: body.toString(),
  });
  expect(response.ok(), await response.text()).toBeTruthy();
}

export async function cleanupProgramFixture(
  request: APIRequestContext,
  categoryId: string,
  categoryName: string,
  songIds: string[],
): Promise<void> {
  const programResponse = await request.post("/api/program_list");
  if (!programResponse.ok()) {
    throw new Error(
      `Could not list program for cleanup: ${await programResponse.text()}`,
    );
  }
  const program = (await programResponse.json()) as {
    rounds: { id: string; category_id: string | null }[];
  };
  for (const round of program.rounds.filter(
    (round) => round.category_id === categoryId,
  )) {
    const deleted = await request.post("/api/program_delete_round", {
      form: { round_id: round.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete test round ${round.id}: ${await deleted.text()}`,
      );
    }
  }
  for (const id of songIds) {
    const deleted = await request.post("/api/wishlist_delete", {
      form: { item_id: id },
    });
    if (!deleted.ok()) {
      throw new Error(`Could not delete song ${id}: ${await deleted.text()}`);
    }
  }
  const deletedCategory = await request.post(
    "/api/admin_delete_song_category",
    { form: { id: categoryId } },
  );
  if (!deletedCategory.ok()) {
    throw new Error(
      `Could not delete test category ${categoryName}: ${await deletedCategory.text()}`,
    );
  }
}

export async function dragTo(
  page: Page,
  source: Locator,
  target: Locator,
  startOffsetX?: number,
): Promise<void> {
  await expect(source).toBeVisible();
  await source.evaluate((element) => element.scrollIntoView({ block: "end" }));
  const startBox = (await source.boundingBox())!;
  const startX =
    startOffsetX === undefined
      ? startBox.x + startBox.width / 2
      : startBox.x + startOffsetX;
  const startY = startBox.y + startBox.height / 2;
  await page.mouse.move(startX, startY);
  await page.mouse.down();
  await page.mouse.move(
    startX + 20,
    startY + (startOffsetX === undefined ? 0 : 16),
    {
      steps: 4,
    },
  );
  await expect(target).toBeVisible();
  await target.evaluate((element) =>
    element.scrollIntoView({ inline: "nearest", block: "nearest" }),
  );
  let dropBox = (await target.boundingBox())!;
  for (let attempt = 0; attempt < 5; attempt++) {
    await page.mouse.move(
      dropBox.x + dropBox.width / 2,
      dropBox.y + dropBox.height / 2,
      { steps: attempt === 0 ? 10 : 1 },
    );
    await page.evaluate(
      () =>
        new Promise((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(resolve)),
        ),
    );
    const nextBox = (await target.boundingBox())!;
    if (
      Math.abs(nextBox.x - dropBox.x) < 1 &&
      Math.abs(nextBox.y - dropBox.y) < 1
    ) {
      dropBox = nextBox;
      break;
    }
    dropBox = nextBox;
  }
  await Promise.all([
    page.waitForResponse((response) =>
      response.url().includes("/api/program_save_layout"),
    ),
    page.mouse.up(),
  ]);
}
