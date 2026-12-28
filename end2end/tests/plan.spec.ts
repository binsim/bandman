import { expect, test, type Page } from "@playwright/test";
import { ADMIN_FILE, gotoHydrated } from "./helpers";
import {
  addCatalogEntry,
  addPlanMedley,
  addPlanSong,
  addPlanSpecial,
  addSpecialWish,
  cleanupPlanEntries,
  deleteSongs,
  dragPlanEntry,
  planEntry,
  planSection,
  type PlanSectionName,
} from "./plan-helpers";
import {
  createCategory,
  createMedley,
  moveSongToCategory,
  moveSongToProgram,
} from "./program-helpers";
import { baseURL, createSong, testRunId } from "./wishlist-fixtures";

test.use({ storageState: ADMIN_FILE, baseURL });

test("songs and special wishes can be planned for rehearsal", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song ${testRunId}`;
  const specialTitle = `Plan special ${testRunId}`;
  const editedTitle = `Plan special edited ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await gotoHydrated(page, "/plan");
    await expect(
      page.getByRole("heading", { name: "Plan", exact: true }),
    ).toBeVisible();
    await expect(planSection(page, "preparing")).toBeVisible();
    await expect(planSection(page, "next")).toBeVisible();
    await expect(planSection(page, "repeat")).toBeVisible();
    await expectPlanSectionOrder(page, ["preparing", "next", "repeat"]);

    await addCatalogEntry(page, "preparing", songTitle);
    await addSpecialWish(page, "next", {
      title: specialTitle,
      artist: "Guest Band",
      link: "https://example.com/special",
    });
    await expect(
      planEntry(page, specialTitle).locator(".wishlist-artist"),
    ).toHaveText("Guest Band");

    await planEntry(page, specialTitle)
      .getByTestId("wishlist-open-details")
      .click();
    await expect(page).toHaveURL(/\/wishlist\/song\/.+\?from=plan/);
    await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
    await expect(
      page.getByRole("heading", { name: specialTitle, exact: true }),
    ).toBeVisible();
    await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
      "Guest Band",
    );
    await expect(page.getByTestId("wishlist-song-link")).toHaveAttribute(
      "href",
      "https://example.com/special",
    );
    await expect(
      page.getByTestId("wishlist-song-information-panel"),
    ).toBeVisible();
    await page.getByTestId("wishlist-detail-edit").click();
    await expect(page.getByTestId("wishlist-song-edit-form")).toBeVisible();
    await page.getByTestId("add-song-name").fill(editedTitle);
    await page.getByTestId("add-song-name").press("Enter");
    await expect(page.getByTestId("wishlist-song-edit-form")).toBeHidden();
    await expect(
      page.getByRole("heading", { name: editedTitle, exact: true }),
    ).toBeVisible();
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);
    await expect(
      planSection(page, "next").getByText(editedTitle, { exact: true }),
    ).toBeVisible();

    const note = planEntry(page, songTitle).getByTestId("plan-entry-note");
    await note.fill("Bridge üben");
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_set_note"),
      ),
      note.blur(),
    ]);

    const plan = await request.post("/api/plan_list");
    expect(plan.ok()).toBeTruthy();
    const planData = (await plan.json()) as {
      entries: { note: string | null }[];
      catalog: { title: string }[];
    };
    expect(planData.entries.some((entry) => entry.note === "Bridge üben")).toBe(
      true,
    );
    expect(planData.catalog.some((song) => song.title === editedTitle)).toBe(
      true,
    );
  } finally {
    await cleanupPlanEntries(request, [specialTitle, editedTitle]);
    await deleteSongs(request, [song.id]);
  }
});

test("the add dialog distinguishes songs with the same title", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song same title ${testRunId}`;
  const [first, second] = await Promise.all([
    createSong(request, { title: songTitle, artist: "First Band" }),
    createSong(request, { title: songTitle, artist: "Second Band" }),
  ]);
  try {
    await gotoHydrated(page, "/plan");
    await planSection(page, "preparing").getByTestId("plan-add").click();
    await expect(page.getByTestId("plan-add-search")).toBeFocused();
    await expect(page.getByTestId("plan-add-hint")).toBeVisible();
    await expect(page.getByTestId("plan-add-special")).toHaveCount(0);
    await expect(page.getByTestId("plan-add-candidate")).toHaveCount(0);
    await page.getByTestId("plan-add-search").fill(songTitle);
    const candidates = page.getByTestId("plan-add-candidate").filter({
      has: page.locator(".plan-add-candidate-title", { hasText: songTitle }),
    });
    await expect(candidates).toHaveCount(2);
    await expect(candidates.filter({ hasText: "First Band" })).toBeVisible();
    await expect(candidates.filter({ hasText: "Second Band" })).toBeVisible();
    await page.getByTestId("plan-add-search").fill("Second Band");
    await expect(candidates).toHaveCount(1);
    await expect(candidates.getByText("Second Band")).toBeVisible();
    await candidates.click();
    await expect(
      planSection(page, "preparing").getByText("Second Band"),
    ).toBeVisible();
    await expect(
      planSection(page, "preparing").getByText("First Band"),
    ).toHaveCount(0);
  } finally {
    await deleteSongs(request, [first.id, second.id]);
  }
});

test("plan entries can be dragged between sections", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const songTitle = `Plan song drag ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanSong(request, song.id, "preparing");
    await gotoHydrated(page, "/plan");
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-up"),
    ).toBeHidden();
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-move"),
    ).toBeHidden();
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-remove"),
    ).toBeHidden();
    await dragPlanEntry(
      page,
      planEntry(page, songTitle),
      planSection(page, "repeat"),
    );
    await expect(
      planSection(page, "repeat").getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      planSection(page, "preparing").getByText(songTitle, { exact: true }),
    ).toHaveCount(0);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("dropping a plan entry outside the board returns it home", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const songTitle = `Plan song outside ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanSong(request, song.id, "repeat");
    await gotoHydrated(page, "/plan");
    const source = planEntry(page, songTitle);
    await source.evaluate((element) =>
      element.scrollIntoView({ block: "end" }),
    );
    const startBox = (await source.boundingBox())!;
    const boardBox = (await page.locator(".plan-board").boundingBox())!;
    await page.mouse.move(startBox.x + 12, startBox.y + 12);
    await page.mouse.down();
    await page.mouse.move(startBox.x + 32, startBox.y + 28, { steps: 4 });
    await page.mouse.move(boardBox.x + 40, boardBox.y - 24, { steps: 10 });
    await page.mouse.up();
    await expect
      .poll(async () => {
        const box = await source.boundingBox();
        return box ? Math.abs(box.y - startBox.y) : Number.POSITIVE_INFINITY;
      })
      .toBeLessThan(8);
    await expect(
      planSection(page, "repeat").getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      planSection(page, "preparing").getByText(songTitle, { exact: true }),
    ).toHaveCount(0);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test(
  "plan sections follow rehearsal priority on a phone",
  { tag: "@mobile" },
  async ({ page, isMobile }) => {
    test.skip(!isMobile, "Stacked sections use the phone order");
    await gotoHydrated(page, "/plan");
    await expectPlanSectionOrder(page, ["next", "repeat", "preparing"]);
  },
);

test(
  "plan entries can be moved with buttons on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "Order buttons are shown on small and touch screens");
    const firstTitle = `Plan song mobile ${testRunId}`;
    const secondTitle = `Plan song mobile ${testRunId}b`;
    const [first, second] = await Promise.all([
      createSong(request, { title: firstTitle }),
      createSong(request, { title: secondTitle }),
    ]);
    try {
      await addPlanSong(request, first.id, "preparing");
      await addPlanSong(request, second.id, "preparing");
      await gotoHydrated(page, "/plan");
      const heading = planSection(page, "preparing").getByRole("heading", {
        name: "In preparation",
      });
      const add = planSection(page, "preparing").getByTestId("plan-add");
      await expect(add).toBeVisible();
      const headingBox = (await heading.boundingBox())!;
      const addBox = (await add.boundingBox())!;
      expect(Math.abs(headingBox.y - addBox.y)).toBeLessThan(12);
      expect(addBox.x).toBeGreaterThan(headingBox.x);
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-down"),
      ).toBeVisible();
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-remove"),
      ).toBeVisible();
      const preparingTitlesBefore = await planSection(page, "preparing")
        .getByRole("heading", { level: 3 })
        .allTextContents();
      expect(preparingTitlesBefore.indexOf(firstTitle)).toBeLessThan(
        preparingTitlesBefore.indexOf(secondTitle),
      );
      if (preparingTitlesBefore[0] === firstTitle) {
        await expect(
          planEntry(page, firstTitle).getByTestId("plan-entry-up"),
        ).toBeDisabled();
      }
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-down"),
      ).toBeEnabled();

      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_move_entry"),
        ),
        planEntry(page, firstTitle).getByTestId("plan-entry-down").click(),
      ]);
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-up"),
      ).toBeEnabled();
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-down"),
      ).not.toBeFocused();
      const preparingTitles = await planSection(page, "preparing")
        .getByRole("heading", { level: 3 })
        .allTextContents();
      expect(preparingTitles.indexOf(firstTitle)).toBeGreaterThan(
        preparingTitles.indexOf(secondTitle),
      );

      await planEntry(page, firstTitle).getByTestId("plan-entry-move").click();
      await expect(page.getByTestId("plan-place-dialog")).toBeVisible();
      await expect(page.getByTestId("plan-place-section")).toHaveCount(2);
      await expect(
        page
          .getByTestId("plan-place-section")
          .filter({ hasText: "In preparation" }),
      ).toHaveCount(0);
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_move_entry"),
        ),
        page
          .getByTestId("plan-place-section")
          .filter({ hasText: "Repeat" })
          .click(),
      ]);
      await expect(
        planSection(page, "repeat").getByText(firstTitle, { exact: true }),
      ).toBeVisible();
    } finally {
      await deleteSongs(request, [first.id, second.id]);
    }
  },
);

test(
  "plan entries can be removed with the button on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "Remove buttons are shown on small and touch screens");
    const songTitle = `Plan song mobile remove ${testRunId}`;
    const specialTitle = `Plan special mobile remove ${testRunId}`;
    const song = await createSong(request, { title: songTitle });
    try {
      await Promise.all([
        addPlanSong(request, song.id, "preparing"),
        addPlanSpecial(request, "preparing", { title: specialTitle }),
      ]);
      await gotoHydrated(page, "/plan");
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_remove_entry"),
        ),
        planEntry(page, songTitle).getByTestId("plan-entry-remove").click(),
      ]);
      await expect(planEntry(page, songTitle)).toHaveCount(0);
      await planEntry(page, specialTitle)
        .getByTestId("plan-entry-remove")
        .click();
      await expect(page.getByTestId("plan-song-leave-dialog")).toBeVisible();
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_dispose_item"),
        ),
        page.getByTestId("plan-song-leave-delete").click(),
      ]);
      await expect(planEntry(page, specialTitle)).toHaveCount(0);
    } finally {
      await cleanupPlanEntries(request, [specialTitle]);
      await deleteSongs(request, [song.id]);
    }
  },
);

test("plan entries can be removed by dropping them on the trash", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const songTitle = `Plan song remove ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanSong(request, song.id, "preparing");
    await gotoHydrated(page, "/plan");
    await dragPlanEntry(
      page,
      planEntry(page, songTitle),
      page.getByTestId("plan-remove-drop"),
      "/api/plan_remove_entry",
    );
    await expect(planEntry(page, songTitle)).toHaveCount(0);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("finishing a wishlist song moves it into the program", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song finish ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanSong(request, song.id, "repeat");
    await gotoHydrated(page, "/plan");
    await planEntry(page, songTitle).getByTestId("plan-entry-finish").click();
    await expect(page.getByTestId("plan-finish-dialog")).toBeVisible();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_finish_entry"),
      ),
      page.getByTestId("plan-confirm-finish").click(),
    ]);
    await expect(planEntry(page, songTitle)).toHaveCount(0);

    const program = await request.post("/api/program_list");
    expect(program.ok()).toBeTruthy();
    const programData = (await program.json()) as {
      items: { title: string }[];
    };
    expect(programData.items.some((item) => item.title === songTitle)).toBe(
      true,
    );
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("finishing a special wish asks whether to delete it or move it to the program", async ({
  page,
  request,
}) => {
  const deletedTitle = `Plan special finish ${testRunId}`;
  const programmedTitle = `Plan special program ${testRunId}`;
  try {
    await Promise.all([
      addPlanSpecial(request, "repeat", { title: deletedTitle }),
      addPlanSpecial(request, "repeat", { title: programmedTitle }),
    ]);
    await gotoHydrated(page, "/plan");
    await planEntry(page, deletedTitle)
      .getByTestId("plan-entry-finish")
      .click();
    await expect(page.getByTestId("plan-song-leave-dialog")).toBeVisible();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_dispose_item"),
      ),
      page.getByTestId("plan-song-leave-delete").click(),
    ]);
    await expect(planEntry(page, deletedTitle)).toHaveCount(0);

    await planEntry(page, programmedTitle)
      .getByTestId("plan-entry-finish")
      .click();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_dispose_item"),
      ),
      page.getByTestId("plan-song-leave-program").click(),
    ]);
    await expect(planEntry(page, programmedTitle)).toHaveCount(0);

    const program = await request.post("/api/program_list");
    expect(program.ok()).toBeTruthy();
    const programData = (await program.json()) as {
      items: { title: string }[];
    };
    expect(programData.items.some((item) => item.title === deletedTitle)).toBe(
      false,
    );
    expect(
      programData.items.some((item) => item.title === programmedTitle),
    ).toBe(true);
  } finally {
    await cleanupPlanEntries(request, [deletedTitle, programmedTitle]);
    const listed = await request.post("/api/wishlist_detail_list");
    if (listed.ok()) {
      const data = (await listed.json()) as {
        items: { id: string; title: string }[];
      };
      await deleteSongs(
        request,
        data.items
          .filter((item) => item.title === programmedTitle)
          .map((item) => item.id),
      );
    }
  }
});

test("a planned song leaves the plan when it joins a medley", async ({
  page,
  request,
}) => {
  const firstTitle = `Plan song medley ${testRunId}`;
  const secondTitle = `Plan song medley ${testRunId}b`;
  const medleyName = `Plan medley ${testRunId}`;
  const categoryName = `Plan ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const [first, second] = await Promise.all([
    createSong(request, { title: firstTitle }),
    createSong(request, { title: secondTitle }),
  ]);
  try {
    await Promise.all([
      moveSongToCategory(request, first.id, categoryId),
      moveSongToCategory(request, second.id, categoryId),
    ]);
    await addPlanSong(request, first.id, "preparing");
    await createMedley(request, [first.id, second.id], medleyName, categoryId);
    await gotoHydrated(page, "/plan");
    await expect(planEntry(page, firstTitle)).toHaveCount(0);

    await planSection(page, "preparing").getByTestId("plan-add").click();
    await page.getByTestId("plan-add-search").fill(firstTitle);
    await expect(
      page.getByTestId("plan-add-candidate").filter({ hasText: firstTitle }),
    ).toHaveCount(0);
    await page.getByTestId("plan-add-search").fill(medleyName);
    await expect(
      page.getByTestId("plan-add-candidate").filter({ hasText: medleyName }),
    ).toBeVisible();
    await page.getByTestId("plan-add-close").click();
  } finally {
    await deleteSongs(request, [first.id, second.id]);
    const deletedCategory = await request.post(
      "/api/admin_delete_song_category",
      {
        form: { id: categoryId },
      },
    );
    if (!deletedCategory.ok()) {
      throw new Error(
        `Could not delete test category ${categoryName}: ${await deletedCategory.text()}`,
      );
    }
  }
});

test("plan cards open song details and return to the plan", async ({
  page,
  request,
}) => {
  const wishlistTitle = `Plan song link ${testRunId}`;
  const programTitle = `Plan song program ${testRunId}`;
  const medleySongA = `Plan medley A ${testRunId}`;
  const medleySongB = `Plan medley B ${testRunId}`;
  const medleyName = `Plan medley link ${testRunId}`;
  const categoryName = `Plan link ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const createdSongIds: string[] = [];
  try {
    const [wishlistSong, programSong, songA, songB] = await Promise.all([
      createSong(request, { title: wishlistTitle }),
      createSong(request, { title: programTitle }),
      createSong(request, { title: medleySongA }),
      createSong(request, { title: medleySongB }),
    ]);
    createdSongIds.push(wishlistSong.id, programSong.id, songA.id, songB.id);
    await Promise.all([
      moveSongToCategory(request, songA.id, categoryId),
      moveSongToCategory(request, songB.id, categoryId),
    ]);
    const medleyId = await createMedley(
      request,
      [songA.id, songB.id],
      medleyName,
      categoryId,
    );
    await moveSongToProgram(request, programSong.id);
    await Promise.all([
      addPlanSong(request, wishlistSong.id, "preparing"),
      addPlanSong(request, programSong.id, "preparing"),
      addPlanMedley(request, medleyId, "preparing"),
    ]);
    await gotoHydrated(page, "/plan");

    await planEntry(page, wishlistTitle).getByTestId("plan-entry-note").click();
    await expect(page).toHaveURL(/\/plan$/);

    await planEntry(page, wishlistTitle)
      .getByTestId("wishlist-open-details")
      .click();
    await expect(page).toHaveURL(
      new RegExp(`/wishlist/song/${wishlistSong.id}\\?from=plan`),
    );
    await expect(page.getByTestId("wishlist-detail-back")).toHaveText(
      "Back to plan",
    );
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);

    await planEntry(page, programTitle).click({ position: { x: 12, y: 12 } });
    await expect(page).toHaveURL(
      new RegExp(`/wishlist/song/${programSong.id}\\?from=plan`),
    );
    await expect(page.getByTestId("wishlist-reviews-panel")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-move-to-program")).toHaveCount(0);
    await expect(
      page.getByTestId("wishlist-create-medley-from-song"),
    ).toHaveCount(0);
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);

    await planEntry(page, medleyName)
      .getByTestId("wishlist-open-medley-details")
      .click();
    await expect(page).toHaveURL(
      new RegExp(`/wishlist/medley/${medleyId}\\?from=plan`),
    );
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);
  } finally {
    await deleteSongs(request, createdSongIds);
    const deletedCategory = await request.post(
      "/api/admin_delete_song_category",
      {
        form: { id: categoryId },
      },
    );
    if (!deletedCategory.ok()) {
      throw new Error(
        `Could not delete test category ${categoryName}: ${await deletedCategory.text()}`,
      );
    }
  }
});

test("wishlist songs can move into the program and stay on the plan", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song to program ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanSong(request, song.id, "preparing");
    await gotoHydrated(page, "/plan");
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-program"),
    ).toHaveCount(0);
    await planEntry(page, songTitle)
      .getByTestId("wishlist-open-details")
      .click();
    await expect(page.getByTestId("wishlist-move-to-program")).toBeVisible();
    await page.getByTestId("wishlist-move-to-program").click();
    await expect(
      page.getByTestId("wishlist-move-to-program-dialog"),
    ).toBeVisible();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/wishlist_move_to_program"),
      ),
      page.getByTestId("wishlist-confirm-move-to-program").click(),
    ]);
    await expect(page).toHaveURL(/\/plan$/);
    await expect(
      planSection(page, "preparing").getByText(songTitle, { exact: true }),
    ).toBeVisible();

    const program = await request.post("/api/program_list");
    expect(program.ok()).toBeTruthy();
    const programData = (await program.json()) as {
      items: { title: string }[];
    };
    expect(programData.items.some((item) => item.title === songTitle)).toBe(
      true,
    );
    const wishlist = await request.post("/api/wishlist_list");
    expect(wishlist.ok()).toBeTruthy();
    const wishlistData = (await wishlist.json()) as {
      items: { title: string }[];
    };
    expect(wishlistData.items.some((item) => item.title === songTitle)).toBe(
      false,
    );
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test(
  "program song details keep a single line under the title on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "The stacked detail layout is used on small screens");
    const songTitle = `Plan song detail line ${testRunId}`;
    const song = await createSong(request, { title: songTitle });
    try {
      await moveSongToProgram(request, song.id);
      await addPlanSong(request, song.id, "next");
      await gotoHydrated(page, `/wishlist/song/${song.id}?from=plan`);
      const heading = page.locator(".wishlist-issue-heading");
      const labels = page.getByTestId("wishlist-song-labels-panel");
      await expect(heading).toBeVisible();
      await expect(labels).toBeVisible();
      expect(
        await heading.evaluate(
          (element) => getComputedStyle(element).borderBottomWidth,
        ),
      ).toBe("1px");
      expect(
        await labels.evaluate(
          (element) => getComputedStyle(element).borderTopWidth,
        ),
      ).toBe("0px");
      expect(
        await page
          .getByTestId("wishlist-song-information-panel")
          .evaluate((element) => getComputedStyle(element).borderTopWidth),
      ).toBe("1px");
      expect(
        await page
          .locator(".wishlist-issue-timeline-row")
          .evaluate((element) => getComputedStyle(element).borderTopWidth),
      ).toBe("1px");
    } finally {
      await deleteSongs(request, [song.id]);
    }
  },
);

test(
  "special wish details keep a line before the discussion on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "The stacked detail layout is used on small screens");
    const specialTitle = `Plan special detail line ${testRunId}`;
    try {
      const special = await addPlanSpecial(request, "next", {
        title: specialTitle,
        artist: "Guest Band",
        link: "https://example.com/special-line",
      });
      await gotoHydrated(page, `/wishlist/song/${special.songId}?from=plan`);
      await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
      await expect(page.getByTestId("wishlist-move-to-program")).toHaveCount(0);
      await expect(
        page.getByTestId("wishlist-create-medley-from-song"),
      ).toHaveCount(0);
      const blocked = await request.post("/api/wishlist_move_to_program", {
        form: { item_id: special.songId },
      });
      expect(blocked.ok()).toBeFalsy();
      await page.getByTestId("wishlist-delete").click();
      await expect(page.getByTestId("plan-song-leave-dialog")).toBeVisible();
      await page.getByTestId("plan-song-leave-cancel").click();
      await expect(page.getByTestId("plan-song-leave-dialog")).toBeHidden();
      expect(
        await page
          .getByTestId("wishlist-song-information-panel")
          .evaluate((element) => getComputedStyle(element).borderTopWidth),
      ).toBe("1px");
      expect(
        await page
          .getByTestId("wishlist-reviews-panel")
          .evaluate((element) => getComputedStyle(element).borderBottomWidth),
      ).toBe("1px");
      await page.getByTestId("wishlist-detail-edit").click();
      await expect(page.getByTestId("wishlist-song-edit-form")).toBeVisible();
      await expect(page.getByTestId("plan-special-form")).toHaveCount(0);
    } finally {
      await cleanupPlanEntries(request, [specialTitle]);
    }
  },
);

async function expectPlanSectionOrder(page: Page, expected: PlanSectionName[]) {
  const positions = await Promise.all(
    expected.map(async (section) => {
      const box = await planSection(page, section).boundingBox();
      expect(box).not.toBeNull();
      return { section, y: box!.y, x: box!.x };
    }),
  );
  const sameRow = positions.every(
    (item) => Math.abs(item.y - positions[0].y) < 8,
  );
  const visualOrder = [...positions]
    .sort((left, right) =>
      sameRow ? left.x - right.x : left.y - right.y || left.x - right.x,
    )
    .map((item) => item.section);
  expect(visualOrder).toEqual(expected);
}
