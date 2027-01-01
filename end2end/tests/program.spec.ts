import { expect, test } from "@playwright/test";
import { ADMIN_FILE, gotoHydrated, reloadHydrated } from "./helpers";
import {
  category,
  cleanupProgramFixture,
  createCategory,
  createRound,
  dragTo,
  entry,
  moveMedleyToProgram,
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
import { stubSongLookup } from "./song-lookup-stub";

test.use({ storageState: ADMIN_FILE, baseURL });

async function createProgramSongs(
  request: Parameters<typeof createSong>[0],
  titles: string[],
  createdSongIds: string[],
) {
  return Promise.all(
    titles.map(async (title) => {
      const song = await createSong(request, { title });
      createdSongIds.push(song.id);
      return song;
    }),
  );
}

test("program categories sit side by side", async ({ page, request }) => {
  const categoryName = `Program columns ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  try {
    await gotoHydrated(page, "/");
    const groups = page.getByTestId("program-category");
    expect(await groups.count()).toBeGreaterThan(1);
    const first = await groups.nth(0).boundingBox();
    const second = await groups.nth(1).boundingBox();
    expect(first).not.toBeNull();
    expect(second).not.toBeNull();
    expect(Math.abs(first!.y - second!.y)).toBeLessThan(3);
    expect(first!.x).toBeLessThan(second!.x);
  } finally {
    await cleanupProgramFixture(request, categoryId, categoryName, []);
  }
});

test("program rounds keep their saved arrangement", async ({
  page,
  request,
}) => {
  const songTitle = `Program song layout ${testRunId}`;
  const medleySongTitles = [
    `Program medley A layout ${testRunId}`,
    `Program medley B layout ${testRunId}`,
  ];
  const medleyName = `Program medley layout ${testRunId}`;
  const categoryName = `Program layout ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const createdSongIds: string[] = [];
  try {
    const [song, medleySongA, medleySongB] = await createProgramSongs(
      request,
      [songTitle, ...medleySongTitles],
      createdSongIds,
    );
    await Promise.all(
      [song, medleySongA, medleySongB].map((item) =>
        moveSongToCategory(request, item.id, categoryId),
      ),
    );
    const medleyId = await createMedley(
      request,
      [medleySongA.id, medleySongB.id],
      medleyName,
      categoryId,
    );
    await Promise.all([
      moveSongToProgram(request, song.id),
      moveMedleyToProgram(request, medleyId),
    ]);
    const songRoundId = await createRound(request, categoryId);
    const medleyRoundId = await createRound(request, categoryId);
    await saveLayout(request, categoryId, [
      { round_id: songRoundId, entries: [{ song: song.id }] },
      { round_id: medleyRoundId, entries: [{ medley: medleyId }] },
    ]);

    await gotoHydrated(page, "/");
    const programCategory = category(page, categoryName);
    const rounds = programCategory.locator(
      "[data-program-round]:not([data-program-round='none'])",
    );
    await expect(rounds).toHaveCount(2);
    await expect(
      rounds.nth(0).getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      rounds.nth(1).getByText(medleyName, { exact: true }),
    ).toBeVisible();
    await expect(rounds.nth(0).getByTestId("program-round-up")).toBeHidden();
    await expect(rounds.nth(0).getByTestId("program-round-down")).toBeHidden();
    await expect(
      rounds.nth(0).getByTestId("program-round-delete"),
    ).toBeHidden();
    await expect(rounds.nth(0).getByTestId("program-entry-up")).toBeHidden();

    const saved = await request.post("/api/program_list");
    expect(saved.ok()).toBeTruthy();
    const savedData = (await saved.json()) as {
      rounds: { id: string }[];
    };
    expect(savedData.rounds.map((round) => round.id)).toEqual(
      expect.arrayContaining([songRoundId, medleyRoundId]),
    );
  } finally {
    await cleanupProgramFixture(
      request,
      categoryId,
      categoryName,
      createdSongIds,
    );
  }
});

test("songs can be arranged into program rounds", async ({ page, request }) => {
  const songTitle = `Program song ${testRunId}`;
  const medleySongTitles = [
    `Program medley A ${testRunId}`,
    `Program medley B ${testRunId}`,
  ];
  const medleyName = `Program medley ${testRunId}`;
  const categoryName = `Program ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const createdSongIds: string[] = [];
  try {
    const [song, medleySongA, medleySongB] = await createProgramSongs(
      request,
      [songTitle, ...medleySongTitles],
      createdSongIds,
    );
    await Promise.all(
      [song, medleySongA, medleySongB].map((item) =>
        moveSongToCategory(request, item.id, categoryId),
      ),
    );
    const medleyId = await createMedley(
      request,
      [medleySongA.id, medleySongB.id],
      medleyName,
      categoryId,
    );
    await Promise.all([
      moveSongToProgram(request, song.id),
      moveMedleyToProgram(request, medleyId),
    ]);
    const medleyRoundId = await createRound(request, categoryId);
    await saveLayout(request, categoryId, [
      { round_id: medleyRoundId, entries: [{ medley: medleyId }] },
      { round_id: null, entries: [{ song: song.id }] },
    ]);

    await gotoHydrated(page, "/");
    const programCategory = category(page, categoryName);
    await programCategory.evaluate((element) =>
      element.scrollIntoView({ inline: "nearest", block: "nearest" }),
    );
    const noRound = programCategory.locator("[data-program-round='none']");
    const rounds = programCategory.locator(
      "[data-program-round]:not([data-program-round='none'])",
    );
    await expect(noRound.getByText(songTitle, { exact: true })).toBeVisible();
    await expect(
      rounds.nth(0).getByText(medleyName, { exact: true }),
    ).toBeVisible();

    await dragTo(
      page,
      entry(page, songTitle),
      programCategory.getByTestId("program-new-round-drop"),
    );
    await expect(rounds).toHaveCount(2);
    await expect(
      rounds.nth(1).getByText(songTitle, { exact: true }),
    ).toBeVisible();

    const otherCategory = page
      .getByTestId("program-category")
      .filter({ hasNotText: categoryName })
      .first();
    await otherCategory.scrollIntoViewIfNeeded();
    const songEntry = entry(page, songTitle);
    await songEntry.scrollIntoViewIfNeeded();
    const songBox = await songEntry.boundingBox();
    const otherBox = await otherCategory.boundingBox();
    if (!songBox || !otherBox) {
      throw new Error("Could not measure the program cross-category drag");
    }
    await page.mouse.move(
      songBox.x + songBox.width / 2,
      songBox.y + songBox.height / 2,
    );
    await page.mouse.down();
    await page.mouse.move(
      songBox.x + songBox.width / 2 + 20,
      songBox.y + songBox.height / 2,
      { steps: 4 },
    );
    await expect(songEntry).toHaveClass(/is-pointer-dragging/);
    await page.mouse.move(otherBox.x + otherBox.width / 2, otherBox.y + 40, {
      steps: 8,
    });
    await page.mouse.up();
    await expect(
      programCategory.getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      otherCategory.getByText(songTitle, { exact: true }),
    ).toHaveCount(0);

    await dragTo(
      page,
      rounds.nth(0).locator(".program-round-header"),
      rounds.nth(1),
      24,
      async () => {
        await expect(programCategory).toHaveClass(/is-pointer-drop-target/);
      },
    );
    await expect(
      rounds.nth(0).getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      rounds.nth(1).getByText(medleyName, { exact: true }),
    ).toBeVisible();

    await reloadHydrated(page);
    const reloadedCategory = category(page, categoryName);
    const reloadedRounds = reloadedCategory.locator(
      "[data-program-round]:not([data-program-round='none'])",
    );
    await expect(
      reloadedRounds.nth(0).getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      reloadedRounds.nth(1).getByText(medleyName, { exact: true }),
    ).toBeVisible();

    await dragTo(
      page,
      reloadedRounds.nth(0).locator(".program-round-header"),
      reloadedCategory.locator("[data-program-round='none']"),
      24,
    );
    await expect(
      reloadedCategory
        .locator("[data-program-round='none']")
        .getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(reloadedRounds).toHaveCount(1);
    await expect(
      reloadedRounds.nth(0).getByText(medleyName, { exact: true }),
    ).toBeVisible();
  } finally {
    await cleanupProgramFixture(
      request,
      categoryId,
      categoryName,
      createdSongIds,
    );
  }
});

test("program cards open details and return to the program", async ({
  page,
  request,
}) => {
  await stubSongLookup(page);
  const songTitle = `Program song link ${testRunId}`;
  const editedTitle = `Program song link edited ${testRunId}`;
  const medleySongTitles = [
    `Program medley A link ${testRunId}`,
    `Program medley B link ${testRunId}`,
  ];
  const medleyName = `Program medley link ${testRunId}`;
  const categoryName = `Program link ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const createdSongIds: string[] = [];
  try {
    const [song, medleySongA, medleySongB] = await createProgramSongs(
      request,
      [songTitle, ...medleySongTitles],
      createdSongIds,
    );
    await Promise.all(
      [song, medleySongA, medleySongB].map((item) =>
        moveSongToCategory(request, item.id, categoryId),
      ),
    );
    const medleyId = await createMedley(
      request,
      [medleySongA.id, medleySongB.id],
      medleyName,
      categoryId,
    );
    await Promise.all([
      moveSongToProgram(request, song.id),
      moveMedleyToProgram(request, medleyId),
    ]);

    await gotoHydrated(page, "/");
    const programCategory = category(page, categoryName);
    await programCategory.evaluate((element) =>
      element.scrollIntoView({ inline: "nearest", block: "nearest" }),
    );

    await entry(page, songTitle).click({ position: { x: 12, y: 12 } });
    await expect(page).toHaveURL(new RegExp(`/song/${song.id}\\?from=program`));
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/$/);

    await entry(page, songTitle).getByTestId("wishlist-open-details").click();
    await expect(page).toHaveURL(new RegExp(`/song/${song.id}\\?from=program`));
    await expect(page.getByTestId("wishlist-detail-back")).toHaveText(
      "Back to program",
    );
    await expect(page.getByTestId("wishlist-reviews-panel")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-move-to-program")).toHaveCount(0);
    await page.getByTestId("wishlist-detail-edit").click();
    await page.getByTestId("add-song-name").fill(editedTitle);
    await page.getByTestId("add-song-name").press("Enter");
    await expect(
      page.getByRole("heading", { name: editedTitle }),
    ).toBeVisible();
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByText(editedTitle, { exact: true })).toBeVisible();

    await entry(page, medleyName)
      .getByTestId("wishlist-open-medley-details")
      .click();
    await expect(page).toHaveURL(
      new RegExp(`/medley/${medleyId}\\?from=program`),
    );
    await expect(page.getByTestId("medley-edit-button")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-move-to-program")).toHaveCount(0);
    await page.getByTestId("wishlist-detail-back").click();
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

test("a song can be moved from the wishlist into the program", async ({
  page,
  request,
}) => {
  const songTitle = `Program song ${testRunId}b`;
  const song = await createSong(request, { title: songTitle });
  try {
    await gotoHydrated(page, `/song/${song.id}`);
    await page.getByTestId("wishlist-move-to-program").click();
    await page.getByTestId("wishlist-confirm-move-to-program").click();
    await page.waitForURL((url) => url.pathname === "/");
    await expect(page.getByText(songTitle, { exact: true })).toBeVisible();

    await gotoHydrated(page, "/wishlist");
    await expect(page.getByText(songTitle)).toHaveCount(0);
  } finally {
    const deleted = await request.post("/api/wishlist_delete", {
      form: { item_id: song.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete song ${song.id}: ${await deleted.text()}`,
      );
    }
  }
});

test(
  "songs can be moved between rounds on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "Song buttons are shown on small and touch screens");
    const firstTitle = `Program song mobile ${testRunId}`;
    const secondTitle = `Program song mobile ${testRunId}b`;
    const categoryName = `Program mobile ${testRunId}`;
    const categoryId = await createCategory(request, categoryName);
    const createdSongIds: string[] = [];
    try {
      const [first, second] = await createProgramSongs(
        request,
        [firstTitle, secondTitle],
        createdSongIds,
      );
      await Promise.all(
        [first, second].map((song) =>
          moveSongToCategory(request, song.id, categoryId),
        ),
      );
      await Promise.all(
        [first, second].map((song) => moveSongToProgram(request, song.id)),
      );

      await gotoHydrated(page, "/");
      const programCategory = category(page, categoryName);
      const noRound = programCategory.locator("[data-program-round='none']");
      const rounds = programCategory.locator(
        "[data-program-round]:not([data-program-round='none'])",
      );
      await expect(
        noRound.getByText(firstTitle, { exact: true }),
      ).toBeVisible();
      await expect(
        noRound.getByText(secondTitle, { exact: true }),
      ).toBeVisible();
      await expect(
        entry(page, firstTitle).getByTestId("program-entry-plus"),
      ).toBeVisible();
      await expect(
        entry(page, firstTitle).getByTestId("program-entry-up"),
      ).toHaveCount(0);

      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/program_save_layout"),
        ),
        entry(page, firstTitle).getByTestId("program-entry-plus").click(),
      ]);
      await expect(rounds).toHaveCount(1);
      await expect(
        rounds.nth(0).getByText(firstTitle, { exact: true }),
      ).toBeVisible();
      await expect(
        entry(page, firstTitle).getByTestId("program-entry-move"),
      ).toBeVisible();

      await entry(page, secondTitle).getByTestId("program-entry-plus").click();
      await expect(page.getByTestId("program-place-dialog")).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(page.getByTestId("program-place-dialog")).toBeHidden();

      await entry(page, secondTitle).getByTestId("program-entry-plus").click();
      await expect(page.getByTestId("program-place-dialog")).toBeVisible();
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/program_save_layout"),
        ),
        page.getByTestId("program-place-round").click(),
      ]);
      await expect(
        rounds.nth(0).getByText(secondTitle, { exact: true }),
      ).toBeVisible();

      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/program_save_layout"),
        ),
        entry(page, firstTitle).getByTestId("program-entry-down").click(),
      ]);
      await expect(
        rounds
          .nth(0)
          .getByTestId("program-entry")
          .nth(0)
          .getByText(secondTitle, {
            exact: true,
          }),
      ).toBeVisible();

      await entry(page, secondTitle).getByTestId("program-entry-move").click();
      await expect(page.getByTestId("program-place-dialog")).toBeVisible();
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/program_save_layout"),
        ),
        page.getByTestId("program-place-no-round").click(),
      ]);
      await expect(
        noRound.getByText(secondTitle, { exact: true }),
      ).toBeVisible();
      await expect(
        rounds.nth(0).getByText(firstTitle, { exact: true }),
      ).toBeVisible();
    } finally {
      await cleanupProgramFixture(
        request,
        categoryId,
        categoryName,
        createdSongIds,
      );
    }
  },
);
