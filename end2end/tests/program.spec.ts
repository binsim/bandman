import { expect, test } from "@playwright/test";
import { ADMIN_FILE, gotoHydrated, reloadHydrated } from "./helpers";
import {
  category,
  cleanupProgramFixture,
  createCategory,
  createMedley,
  dragTo,
  entry,
  moveMedleyToProgram,
  moveSongToCategory,
  moveSongToProgram,
} from "./program-helpers";
import { baseURL, createSong, testRunId } from "./wishlist-fixtures";

test.use({ storageState: ADMIN_FILE, baseURL });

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
    const song = await createSong(request, { title: songTitle });
    createdSongIds.push(song.id);
    const medleySongs = [];
    for (const title of medleySongTitles) {
      const medleySong = await createSong(request, { title });
      createdSongIds.push(medleySong.id);
      medleySongs.push(medleySong);
    }
    for (const item of [song, medleySongs[0], medleySongs[1]]) {
      await moveSongToCategory(request, item.id, categoryId);
    }
    const medleyId = await createMedley(
      request,
      [medleySongs[0].id, medleySongs[1].id],
      medleyName,
      categoryId,
    );
    await moveSongToProgram(request, song.id);
    await moveMedleyToProgram(request, medleyId);

    await gotoHydrated(page, "/");
    const groups = page.getByTestId("program-category");
    expect(await groups.count()).toBeGreaterThan(1);
    const first = await groups.nth(0).boundingBox();
    const second = await groups.nth(1).boundingBox();
    expect(first).not.toBeNull();
    expect(second).not.toBeNull();
    expect(Math.abs(first!.y - second!.y)).toBeLessThan(3);
    expect(first!.x).toBeLessThan(second!.x);

    const programCategory = category(page, categoryName);
    await programCategory.evaluate((element) =>
      element.scrollIntoView({ inline: "nearest", block: "nearest" }),
    );
    const noRound = programCategory.locator("[data-program-round='none']");
    await expect(noRound.getByText(songTitle)).toBeVisible();
    await expect(noRound.getByText(medleyName)).toBeVisible();
    await expect(noRound.getByText(medleySongTitles[1])).toBeVisible();

    const roundTitles = programCategory.getByTestId("program-round-title");
    const rounds = programCategory.locator(
      "[data-program-round]:not([data-program-round='none'])",
    );
    await dragTo(
      page,
      entry(page, songTitle),
      programCategory.getByTestId("program-new-round-drop"),
    );
    await expect(roundTitles).toHaveCount(1);
    await expect(rounds.nth(0).getByText(songTitle)).toBeVisible();
    await dragTo(
      page,
      entry(page, medleyName),
      programCategory.getByTestId("program-new-round-drop"),
    );
    await expect(roundTitles).toHaveCount(2);
    await expect(rounds.nth(1).getByText(medleyName)).toBeVisible();
    await expect(noRound).toHaveCount(0);
    await dragTo(page, entry(page, songTitle), noRound);
    await expect(noRound.getByText(songTitle)).toBeVisible();
    await expect(roundTitles).toHaveCount(1);
    await expect(rounds.nth(0).getByText(medleyName)).toBeVisible();
    await dragTo(
      page,
      entry(page, songTitle),
      programCategory.getByTestId("program-new-round-drop"),
    );
    await expect(roundTitles).toHaveCount(2);
    await expect(rounds.nth(1).getByText(songTitle)).toBeVisible();

    await dragTo(
      page,
      rounds.nth(0).locator(".program-round-header"),
      rounds.nth(1),
      24,
    );
    await expect(rounds.nth(0).getByText(songTitle)).toBeVisible();
    await expect(rounds.nth(1).getByText(medleyName)).toBeVisible();
    await expect(rounds.nth(0).getByTestId("program-round-up")).toBeHidden();
    await expect(rounds.nth(0).getByTestId("program-round-down")).toBeHidden();
    await expect(
      rounds.nth(0).getByTestId("program-round-delete"),
    ).toBeHidden();

    await reloadHydrated(page);
    const reloadedCategory = category(page, categoryName);
    const reloadedRounds = reloadedCategory.locator(
      "[data-program-round]:not([data-program-round='none'])",
    );
    await expect(reloadedRounds.nth(0).getByText(songTitle)).toBeVisible();
    await expect(reloadedRounds.nth(1).getByText(medleyName)).toBeVisible();

    await dragTo(
      page,
      reloadedRounds.nth(0).locator(".program-round-header"),
      reloadedCategory.locator("[data-program-round='none']"),
      24,
    );
    const reloadedNoRound = reloadedCategory.locator(
      "[data-program-round='none']",
    );
    await expect(reloadedNoRound.getByText(songTitle)).toBeVisible();
    await expect(reloadedRounds).toHaveCount(1);
    await expect(reloadedRounds.nth(0).getByText(medleyName)).toBeVisible();
    await expect(
      reloadedRounds.nth(0).getByTestId("program-entry-up"),
    ).toBeHidden();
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
    await gotoHydrated(page, `/wishlist/song/${song.id}`);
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
      const first = await createSong(request, { title: firstTitle });
      const second = await createSong(request, { title: secondTitle });
      createdSongIds.push(first.id, second.id);
      for (const song of [first, second]) {
        await moveSongToCategory(request, song.id, categoryId);
        await moveSongToProgram(request, song.id);
      }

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
