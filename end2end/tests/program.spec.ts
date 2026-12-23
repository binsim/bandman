import { expect, test, type Page } from "@playwright/test";
import { ADMIN_FILE, gotoHydrated, reloadHydrated } from "./helpers";
import {
  baseURL,
  createSong,
  deleteSong,
  testRunId,
} from "./wishlist-fixtures";

test.use({ storageState: ADMIN_FILE, baseURL });

async function moveSongToProgram(page: Page, songId: string): Promise<void> {
  await gotoHydrated(page, `/wishlist/song/${songId}`);
  await page.getByTestId("wishlist-move-to-program").click();
  await page.getByTestId("wishlist-confirm-move-to-program").click();
  await page.waitForURL((url) => url.pathname === "/");
}

function category(page: Page, name: string) {
  return page
    .getByTestId("program-category")
    .filter({ has: page.getByRole("heading", { name, exact: true }) });
}

function entry(page: Page, title: string) {
  return page.getByTestId("program-entry").filter({
    has: page.getByText(title, { exact: true }),
  });
}

async function dragEntryTo(
  page: Page,
  title: string,
  target: ReturnType<typeof category>,
) {
  const source = entry(page, title);
  await expect(source).toBeVisible();
  // Keep the source in the lower part of the viewport so a round above stays visible.
  await source.evaluate((element) => element.scrollIntoView({ block: "end" }));
  const startBox = (await source.boundingBox())!;
  await page.mouse.move(
    startBox.x + startBox.width / 2,
    startBox.y + startBox.height / 2,
  );
  await page.mouse.down();
  await page.mouse.move(
    startBox.x + startBox.width / 2 + 20,
    startBox.y + startBox.height / 2,
    {
      steps: 4,
    },
  );
  // Empty "no round" and the new-round zone appear once the drag starts.
  await expect(target).toBeVisible();
  await target.evaluate((element) =>
    element.scrollIntoView({ inline: "nearest", block: "nearest" }),
  );
  // Live preview can move the drop zone, so keep aiming until it stays put.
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

async function dragRoundTo(
  page: Page,
  header: ReturnType<Page["locator"]>,
  target: ReturnType<typeof category>,
) {
  await expect(header).toBeVisible();
  await header.evaluate((element) => element.scrollIntoView({ block: "end" }));
  const startBox = (await header.boundingBox())!;
  await page.mouse.move(startBox.x + 24, startBox.y + startBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(startBox.x + 24, startBox.y + startBox.height / 2 + 16, {
    steps: 4,
  });
  // Empty "no round" appears once a round drag starts.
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

test("songs move from the wishlist into program rounds", async ({
  page,
  request,
}) => {
  const songTitle = `Program song ${testRunId}`;
  const medleySongTitles = [
    `Program medley A ${testRunId}`,
    `Program medley B ${testRunId}`,
  ];
  const medleyName = `Program medley ${testRunId}`;
  // A category of its own keeps the rounds independent of other test data.
  const categoryName = `Program ${testRunId}`;
  const categoryResponse = await request.post(
    "/api/admin_create_song_category",
    { form: { name: categoryName } },
  );
  expect(categoryResponse.ok(), await categoryResponse.text()).toBeTruthy();
  const categoryId = ((await categoryResponse.json()) as { id: string }).id;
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
    for (const item of [song, medleySongs[0]]) {
      const moved = await request.post("/api/wishlist_move_category", {
        form: { item_id: item.id, category_id: categoryId },
      });
      expect(moved.ok(), await moved.text()).toBeTruthy();
    }
    await gotoHydrated(page, `/wishlist/song/${medleySongs[0].id}`);
    await page.getByTestId("wishlist-create-medley-from-song").click();
    await page.getByTestId("medley-name-input").fill(medleyName);
    await page.getByTestId(`wishlist-song-picker-${medleySongs[1].id}`).check();
    await page.getByTestId("save-medley").click();
    await expect(page.getByTestId("wishlist-medley-detail")).toBeVisible();

    await moveSongToProgram(page, song.id);
    await gotoHydrated(page, "/wishlist");
    await page.locator(`[data-medley-name="${medleyName}"] a`).first().click();
    await page.waitForURL(/\/wishlist\/medley\//);
    await expect(page.getByTestId("wishlist-medley-detail")).toBeVisible();
    await page.getByTestId("wishlist-move-to-program").click();
    await page.getByTestId("wishlist-confirm-move-to-program").click();
    await page.waitForURL((url) => url.pathname === "/");

    await gotoHydrated(page, "/wishlist");
    await expect(page.getByText(songTitle)).toHaveCount(0);
    await expect(page.getByText(medleyName)).toHaveCount(0);

    await gotoHydrated(page, "/");
    const groups = page.getByTestId("program-category");
    expect(await groups.count()).toBeGreaterThan(1);
    const first = await groups.nth(0).boundingBox();
    const second = await groups.nth(1).boundingBox();
    expect(first).not.toBeNull();
    expect(second).not.toBeNull();
    expect(Math.abs(first!.y - second!.y)).toBeLessThan(3);
    expect(first!.x).toBeLessThan(second!.x);

    const uncategorized = category(page, categoryName);
    await uncategorized.evaluate((element) =>
      element.scrollIntoView({ inline: "nearest", block: "nearest" }),
    );
    const noRound = uncategorized.locator("[data-program-round='none']");
    await expect(noRound.getByText(songTitle)).toBeVisible();
    await expect(noRound.getByText(medleyName)).toBeVisible();
    await expect(noRound.getByText(medleySongTitles[1])).toBeVisible();

    await expect(uncategorized.getByTestId("program-add-round")).toHaveCount(0);
    const created = await request.post("/api/program_create_round", {
      form: { category_id: categoryId, name: "Waltz" },
    });
    expect(created.ok(), await created.text()).toBeTruthy();
    await reloadHydrated(page);
    const programCategory = category(page, categoryName);
    await programCategory.evaluate((element) =>
      element.scrollIntoView({ inline: "nearest", block: "nearest" }),
    );
    const roundTitles = programCategory.getByTestId("program-round-title");
    await expect(roundTitles).toHaveCount(1);
    await expect(roundTitles.nth(0)).toContainText("Waltz");

    const rounds = programCategory.locator(
      "[data-program-round]:not([data-program-round='none'])",
    );
    await dragEntryTo(page, songTitle, rounds.nth(0));
    await expect(rounds.nth(0).getByText(songTitle)).toBeVisible();
    await dragEntryTo(
      page,
      songTitle,
      programCategory.getByTestId("program-new-round-drop"),
    );
    await expect(roundTitles).toHaveCount(1);
    await expect(rounds.nth(0).getByText(songTitle)).toBeVisible();
    await expect(roundTitles.nth(0)).not.toContainText("Waltz");
    await dragEntryTo(
      page,
      medleyName,
      programCategory.getByTestId("program-new-round-drop"),
    );
    await expect(roundTitles).toHaveCount(2);
    await expect(rounds.nth(1).getByText(medleyName)).toBeVisible();
    await expect(noRound).toHaveCount(0);
    await dragEntryTo(page, songTitle, noRound);
    await expect(noRound.getByText(songTitle)).toBeVisible();
    await expect(roundTitles).toHaveCount(1);
    await expect(rounds.nth(0).getByText(medleyName)).toBeVisible();
    await dragEntryTo(
      page,
      songTitle,
      programCategory.getByTestId("program-new-round-drop"),
    );
    await expect(roundTitles).toHaveCount(2);
    await expect(rounds.nth(1).getByText(songTitle)).toBeVisible();

    const firstHeader = rounds.nth(0).locator(".program-round-header");
    const secondRound = rounds.nth(1);
    await firstHeader.evaluate((element) =>
      element.scrollIntoView({ block: "end" }),
    );
    await secondRound.evaluate((element) =>
      element.scrollIntoView({ inline: "nearest", block: "nearest" }),
    );
    const headerBox = (await firstHeader.boundingBox())!;
    const secondBox = (await secondRound.boundingBox())!;
    await page.mouse.move(headerBox.x + 24, headerBox.y + headerBox.height / 2);
    await page.mouse.down();
    await page.mouse.move(
      headerBox.x + 24,
      headerBox.y + headerBox.height / 2 + 16,
      {
        steps: 4,
      },
    );
    await page.mouse.move(
      secondBox.x + secondBox.width / 2,
      secondBox.y + secondBox.height * 0.75,
      { steps: 10 },
    );
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/program_save_layout"),
      ),
      page.mouse.up(),
    ]);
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

    await dragRoundTo(
      page,
      reloadedRounds.nth(0).locator(".program-round-header"),
      reloadedCategory.locator("[data-program-round='none']"),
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
    for (const id of createdSongIds) {
      await deleteSong(request, id);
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
});

test("songs can be moved between rounds on a phone", { tag: "@mobile" }, async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(!isMobile, "Song buttons are shown on small and touch screens");
  const firstTitle = `Program song mobile ${testRunId}`;
  const secondTitle = `Program song mobile ${testRunId}b`;
  const categoryName = `Program mobile ${testRunId}`;
  const categoryResponse = await request.post(
    "/api/admin_create_song_category",
    { form: { name: categoryName } },
  );
  expect(categoryResponse.ok(), await categoryResponse.text()).toBeTruthy();
  const categoryId = ((await categoryResponse.json()) as { id: string }).id;
  const createdSongIds: string[] = [];
  try {
    const first = await createSong(request, { title: firstTitle });
    const second = await createSong(request, { title: secondTitle });
    createdSongIds.push(first.id, second.id);
    for (const song of [first, second]) {
      const movedCategory = await request.post("/api/wishlist_move_category", {
        form: { item_id: song.id, category_id: categoryId },
      });
      expect(movedCategory.ok(), await movedCategory.text()).toBeTruthy();
      await moveSongToProgram(page, song.id);
    }

    await gotoHydrated(page, "/");
    const programCategory = category(page, categoryName);
    const noRound = programCategory.locator("[data-program-round='none']");
    const rounds = programCategory.locator(
      "[data-program-round]:not([data-program-round='none'])",
    );
    await expect(noRound.getByText(firstTitle, { exact: true })).toBeVisible();
    await expect(noRound.getByText(secondTitle, { exact: true })).toBeVisible();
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
      rounds.nth(0).getByTestId("program-entry").nth(0).getByText(secondTitle, {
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
    await expect(noRound.getByText(secondTitle, { exact: true })).toBeVisible();
    await expect(
      rounds.nth(0).getByText(firstTitle, { exact: true }),
    ).toBeVisible();
  } finally {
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
    for (const id of createdSongIds) {
      await deleteSong(request, id);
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
});
