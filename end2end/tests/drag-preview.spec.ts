import { expect, test, type Locator, type Page } from "@playwright/test";
import { ADMIN_FILE, gotoHydrated } from "./helpers";
import {
  addPlanEntry,
  deleteSongs,
  planEntry,
  planSection,
  startPlanDrag,
} from "./plan-helpers";
import {
  category,
  cleanupProgramFixture,
  createCategory,
  createRound,
  entry,
  moveSongToProgram,
  saveLayout,
} from "./program-helpers";
import {
  baseURL,
  createMedley,
  createSong,
  moveSongToCategory,
  testRunId,
} from "./wishlist-fixtures";
import { getSongRow, visibleColumnDropPoint } from "./wishlist/ui";

test.use({ storageState: ADMIN_FILE, baseURL });

async function startDrag(page: Page, x: number, y: number) {
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 24, y, { steps: 3 });
  await expect(page.locator(".is-pointer-dragging").first()).toBeVisible();
}

async function expectNoTextSelection(page: Page) {
  expect(
    await page.evaluate(() => window.getSelection()?.toString() ?? ""),
  ).toBe("");
}

async function textColor(card: Locator) {
  return card.evaluate((element) => getComputedStyle(element).color);
}

async function expectPointerInside(card: Locator, x: number, y: number) {
  const box = await card.boundingBox();
  if (!box) throw new Error("Could not measure the dragged card");
  expect(x).toBeGreaterThanOrEqual(box.x);
  expect(x).toBeLessThanOrEqual(box.x + box.width);
  expect(y).toBeGreaterThanOrEqual(box.y);
  expect(y).toBeLessThanOrEqual(box.y + box.height);
}

async function cancelDrag(page: Page) {
  await page.mouse.move(8, 8);
  await page.mouse.up();
  await expect(page.locator("[data-drag-placeholder]")).toHaveCount(0);
}

test("wishlist drag shows a placeholder, keeps text color, and cancels outside", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const categoryName = `Drag preview ${testRunId}`;
  const title = `Drag move preview ${testRunId}`;
  const [categoryId, song] = await Promise.all([
    createCategory(request, categoryName),
    createSong(request, { title }),
  ]);
  try {
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId("filter-all-songs").click();
    const card = getSongRow(page, title).getByTestId("wishlist-item");
    const target = page.locator(`[data-category-id="${categoryId}"]`);
    await card.scrollIntoViewIfNeeded();
    const box = await card.boundingBox();
    if (!box) throw new Error("Could not measure the wishlist song");

    for (const theme of ["light", "dark"] as const) {
      await page.evaluate((value) => {
        document.documentElement.setAttribute("data-theme", value);
      }, theme);
      const color = await textColor(card);
      await startDrag(page, box.x + 8, box.y + 8);
      const dropPoint = await visibleColumnDropPoint(page, target);
      await page.mouse.move(dropPoint.x, dropPoint.y, { steps: 4 });
      await expect(target.locator("[data-drag-placeholder]")).toBeVisible();
      await expect(card).toHaveCSS("color", color);
      await expectNoTextSelection(page);
      await cancelDrag(page);
      await expect(
        page.getByTestId("wishlist-category-group").filter({ has: card }),
      ).toHaveAttribute("data-category-id", "");
      await expectNoTextSelection(page);
    }
  } finally {
    await request.post("/api/wishlist_delete", { form: { item_id: song.id } });
    await request.post("/api/admin_delete_song_category", {
      form: { id: categoryId },
    });
  }
});

test("wishlist drag keeps the card under the pointer while moving", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const title = `Drag move hold ${testRunId}`;
  const song = await createSong(request, { title });
  try {
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId("filter-all-songs").click();
    const card = getSongRow(page, title).getByTestId("wishlist-item");
    await card.scrollIntoViewIfNeeded();
    const box = await card.boundingBox();
    if (!box) throw new Error("Could not measure the wishlist song");
    await startDrag(page, box.x + 8, box.y + 8);
    for (let step = 0; step < 9; step++) {
      const jump = [48, 120, 220][step % 3];
      const x = 140 + ((step * jump) % 700);
      const y = 220 + ((step * 36) % 180);
      await page.mouse.move(x, y);
      await expectPointerInside(card, x, y);
    }
    await cancelDrag(page);
    await expect(
      page.getByTestId("wishlist-category-group").filter({ has: card }),
    ).toHaveAttribute("data-category-id", "");
    const link = card.getByTestId("wishlist-open-details");
    const linkBox = await link.boundingBox();
    if (!linkBox) throw new Error("Could not measure the wishlist song link");
    await startDrag(page, linkBox.x + 4, linkBox.y + 4);
    await page.mouse.up();
    await expect(page).toHaveURL(/\/wishlist$/);
  } finally {
    await request.post("/api/wishlist_delete", { form: { item_id: song.id } });
  }
});

test("wishlist drag can reach a category outside the visible board", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  await page.setViewportSize({ width: 960, height: 700 });
  const songTitle = `Drag move offscreen ${testRunId}`;
  const categoryIds = await Promise.all(
    [0, 1, 2, 3].map((index) =>
      createCategory(request, `Drag preview ${testRunId} ${index}`),
    ),
  );
  const song = await createSong(request, { title: songTitle });
  try {
    await moveSongToCategory(request, song.id, categoryIds[3]);
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId("filter-all-songs").click();
    const card = page.locator(
      `[data-testid="wishlist-item"][data-song-name="${songTitle}"]`,
    );
    const target = page.locator(`[data-category-id="${categoryIds[0]}"]`);
    const groups = page.locator(".wishlist-category-groups");
    await card.scrollIntoViewIfNeeded();
    const targetBefore = await target.boundingBox();
    const groupsBox = await groups.boundingBox();
    if (!targetBefore || !groupsBox) {
      throw new Error("Could not measure the off-screen wishlist category");
    }
    expect(targetBefore.x + targetBefore.width).toBeLessThan(groupsBox.x);
    const box = await card.boundingBox();
    if (!box) throw new Error("Could not measure the wishlist song");
    const scrollBefore = await groups.evaluate((element) => element.scrollLeft);
    await startDrag(page, box.x + 8, box.y + 8);
    await page.mouse.move(groupsBox.x + 12, box.y + 8, { steps: 4 });
    await expect
      .poll(async () => groups.evaluate((element) => element.scrollLeft))
      .toBeLessThan(scrollBefore);
    await expect
      .poll(async () => {
        const targetBox = await target.boundingBox();
        const visibleBoard = await groups.boundingBox();
        if (!targetBox || !visibleBoard) return false;
        const dropX = targetBox.x + targetBox.width / 2;
        return (
          dropX > visibleBoard.x && dropX < visibleBoard.x + visibleBoard.width
        );
      })
      .toBe(true);
    const targetBox = await target.boundingBox();
    if (!targetBox) {
      throw new Error("Could not measure the revealed wishlist category");
    }
    await page.mouse.move(
      targetBox.x + targetBox.width / 2,
      targetBox.y + Math.min(48, targetBox.height / 2),
      { steps: 4 },
    );
    await page.mouse.up();
    await expect(
      page.getByTestId("wishlist-category-group").filter({ has: card }),
    ).toHaveAttribute("data-category-id", categoryIds[0]);
  } finally {
    await request.post("/api/wishlist_delete", { form: { item_id: song.id } });
    await Promise.all(
      categoryIds.map((categoryId) =>
        request.post("/api/admin_delete_song_category", {
          form: { id: categoryId },
        }),
      ),
    );
  }
});

test("plan drag shows a placeholder in the target section", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const songTitle = `Plan song preview ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanEntry(request, { song: song.id }, "preparing");
    await gotoHydrated(page, "/plan");
    const source = planEntry(page, songTitle);
    const color = await textColor(source);
    await startPlanDrag(page, source);
    const target = planSection(page, "repeat");
    const box = await target.boundingBox();
    if (!box) throw new Error("Could not measure the plan section");
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, {
      steps: 4,
    });
    await expect(target.locator("[data-drag-placeholder]")).toBeVisible();
    await expect(source).toHaveCSS("color", color);
    await expectNoTextSelection(page);
    await page.mouse.up();
    await expect(
      planSection(page, "repeat").getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(page).toHaveURL(/\/plan$/);
    await expectNoTextSelection(page);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("program drag shows a placeholder and keeps the card under the pointer", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const categoryName = `Program preview ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const firstTitle = `Program song preview ${testRunId}`;
  const secondTitle = `Program song preview ${testRunId}b`;
  const createdSongIds: string[] = [];
  try {
    const [first, second] = await Promise.all([
      createSong(request, { title: firstTitle }),
      createSong(request, { title: secondTitle }),
    ]);
    createdSongIds.push(first.id, second.id);
    await Promise.all([
      moveSongToCategory(request, first.id, categoryId),
      moveSongToCategory(request, second.id, categoryId),
    ]);
    await Promise.all([
      moveSongToProgram(request, first.id),
      moveSongToProgram(request, second.id),
    ]);
    const [firstRound, secondRound] = await Promise.all([
      createRound(request, categoryId),
      createRound(request, categoryId),
    ]);
    await saveLayout(request, categoryId, [
      { round_id: firstRound, entries: [{ song: first.id }] },
      { round_id: secondRound, entries: [{ song: second.id }] },
    ]);
    await gotoHydrated(page, "/");
    const source = entry(page, firstTitle);
    const target = category(page, categoryName).locator(
      `[data-program-round="${secondRound}"]`,
    );
    await source.scrollIntoViewIfNeeded();
    const box = await source.boundingBox();
    if (!box) throw new Error("Could not measure the program entry");
    const startX = box.x + 24;
    const startY = box.y + box.height / 2;
    const color = await textColor(source);
    await startDrag(page, startX, startY);
    await page.mouse.move(8, 8, { steps: 4 });
    await page.mouse.up();
    await expect(source).toBeVisible();
    await expect(
      category(page, categoryName)
        .locator(`[data-program-round="${firstRound}"]`)
        .getByText(firstTitle, { exact: true }),
    ).toBeVisible();
    const restart = await source.boundingBox();
    if (!restart) throw new Error("Could not measure the program entry");
    await startDrag(page, restart.x + 24, restart.y + restart.height / 2);
    const dropBox = await target.boundingBox();
    if (!dropBox) throw new Error("Could not measure the target round");
    const dropX = dropBox.x + dropBox.width / 2;
    const dropY = dropBox.y + dropBox.height / 2;
    await page.mouse.move(dropX, dropY, { steps: 4 });
    await expect(target.locator("[data-drag-placeholder]")).toBeVisible();
    await expect(source).toHaveCSS("color", color);
    await expectPointerInside(source, dropX, dropY);
    await expectNoTextSelection(page);
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/program_save_layout"),
      ),
      page.mouse.up(),
    ]);
    await expect(target.getByText(firstTitle, { exact: true })).toBeVisible();
    await expect(page).toHaveURL(/\/$/);
  } finally {
    await cleanupProgramFixture(
      request,
      categoryId,
      categoryName,
      createdSongIds,
    );
  }
});

test("program drag keeps a partly visible entry under the pointer", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  await page.setViewportSize({ width: 960, height: 700 });
  const categoryNames = [0, 1, 2, 3].map(
    (index) => `Program partial ${testRunId} ${index}`,
  );
  const categoryIds = await Promise.all(
    categoryNames.map((name) => createCategory(request, name)),
  );
  const songTitle = `Program song partial ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    const categoryId = categoryIds[categoryIds.length - 1];
    await moveSongToCategory(request, song.id, categoryId);
    await moveSongToProgram(request, song.id);
    await gotoHydrated(page, "/");
    const groups = page.locator(".wishlist-category-groups");
    const source = entry(page, songTitle);
    await source.evaluate((element) => {
      const board = element.closest(".wishlist-category-groups");
      if (!(board instanceof HTMLElement)) return;
      const card = element.getBoundingClientRect();
      const bounds = board.getBoundingClientRect();
      board.scrollLeft += card.left - (bounds.right - 40);
    });
    const groupsBox = await groups.boundingBox();
    const sourceBox = await source.boundingBox();
    if (!groupsBox || !sourceBox) {
      throw new Error("Could not measure the partly visible program entry");
    }
    expect(sourceBox.x + sourceBox.width).toBeGreaterThan(
      groupsBox.x + groupsBox.width,
    );
    const startX = Math.min(
      sourceBox.x + 12,
      groupsBox.x + groupsBox.width - 8,
    );
    const startY = sourceBox.y + Math.min(16, sourceBox.height / 2);
    const scrollLeft = await groups.evaluate((element) => element.scrollLeft);
    await startDrag(page, startX, startY);
    await page.mouse.move(startX - 80, startY + 12, { steps: 4 });
    await expect(source).toBeVisible();
    await expect(source).toHaveCSS("position", "fixed");
    expect(await groups.evaluate((element) => element.scrollLeft)).toBe(
      scrollLeft,
    );
    const moving = await source.boundingBox();
    if (!moving) throw new Error("Could not measure the dragged program entry");
    expect(moving.width).toBeGreaterThan(sourceBox.width - 2);
    expect(moving.x + moving.width).toBeGreaterThan(
      groupsBox.x + groupsBox.width,
    );
    await expectPointerInside(source, startX - 80, startY + 12);
    await page.mouse.move(groupsBox.x + 12, startY, { steps: 4 });
    await expect
      .poll(async () => groups.evaluate((element) => element.scrollLeft))
      .toBeLessThan(scrollLeft);
    await cancelDrag(page);
    await expect(source).toBeVisible();
  } finally {
    await cleanupProgramFixture(
      request,
      categoryIds[categoryIds.length - 1],
      categoryNames[categoryNames.length - 1],
      [song.id],
    );
    await Promise.all(
      categoryIds
        .slice(0, -1)
        .map((categoryId, index) =>
          cleanupProgramFixture(request, categoryId, categoryNames[index], []),
        ),
    );
  }
});

test("medley editor drag shows a placeholder and cancels outside the list", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const firstTitle = `Medley preview A ${testRunId}`;
  const secondTitle = `Medley preview B ${testRunId}`;
  const medleyName = `Medley preview ${testRunId}`;
  const categoryName = `Drag preview ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const [first, second] = await Promise.all([
    createSong(request, { title: firstTitle }),
    createSong(request, { title: secondTitle }),
  ]);
  let medleyId: string | undefined;
  try {
    await Promise.all([
      moveSongToCategory(request, first.id, categoryId),
      moveSongToCategory(request, second.id, categoryId),
    ]);
    medleyId = await createMedley(
      request,
      [first.id, second.id],
      medleyName,
      categoryId,
    );
    await gotoHydrated(page, `/medley/${medleyId}`);
    await page.getByTestId("medley-edit-button").click();
    const rows = page.locator(".wishlist-medley-edit-row h3");
    await expect(rows).toHaveText([firstTitle, secondTitle]);
    const secondRow = page
      .locator(".wishlist-medley-edit-row")
      .filter({ hasText: secondTitle });
    const handle = secondRow.getByTestId("medley-drag-song-handle");
    const firstRow = page
      .locator(".wishlist-medley-edit-row")
      .filter({ hasText: firstTitle });
    const handleBox = await handle.boundingBox();
    const firstBox = await firstRow.boundingBox();
    if (!handleBox || !firstBox) {
      throw new Error("Could not measure medley drag handles");
    }
    const color = await textColor(secondRow);
    await startDrag(
      page,
      handleBox.x + handleBox.width / 2,
      handleBox.y + handleBox.height / 2,
    );
    await page.mouse.move(
      firstBox.x + firstBox.width / 2,
      firstBox.y + firstBox.height * 0.25,
      { steps: 4 },
    );
    await expect(
      page.locator(".wishlist-medley-edit-list [data-drag-placeholder]"),
    ).toBeVisible();
    await expect(secondRow).toHaveCSS("color", color);
    await expectNoTextSelection(page);
    await cancelDrag(page);
    await expect(rows).toHaveText([firstTitle, secondTitle]);
    await expectNoTextSelection(page);
  } finally {
    if (medleyId) {
      await request.post("/api/wishlist_disband_medley", {
        form: { medley_id: medleyId },
      });
    }
    await deleteSongs(request, [first.id, second.id]);
    await request.post("/api/admin_delete_song_category", {
      form: { id: categoryId },
    });
  }
});
