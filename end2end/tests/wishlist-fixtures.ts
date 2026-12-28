import type { APIRequestContext, Browser } from "@playwright/test";
import {
  closeSync,
  existsSync,
  openSync,
  readFileSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { ADMIN_FILE, MEMBER_FILE, PARTICIPANT_FILE } from "./helpers";

const fixtureDir = join(__dirname, "../playwright");
export const testRunId = readFileSync(
  join(fixtureDir, ".e2e-run-id"),
  "utf8",
).trim();
export const baseURL =
  process.env.PLAYWRIGHT_BASE_URL ?? "http://127.0.0.1:3000";

export const wishlistRoles = [
  ["Member", MEMBER_FILE],
  ["Participant", PARTICIPANT_FILE],
  ["Admin", ADMIN_FILE],
] as const;

export type WishlistRole = (typeof wishlistRoles)[number][0];

export type CreatedSong = { id: string; title: string; role?: WishlistRole };

export type RoleFixtures = {
  role: WishlistRole;
  heavyCross: CreatedSong;
  medleySongs: CreatedSong[];
};

const fixtureCache = new Map<WishlistRole, Promise<RoleFixtures>>();

export function heavyCrossTitleFor(role: WishlistRole): string {
  return `Heavy Cross ${role} ${testRunId}`;
}

export function medleySongTitleFor(role: WishlistRole, index: number): string {
  return `Medley Song ${role} ${index} ${testRunId}`;
}

export const testSongTitlePattern =
  /^(?:Heavy Cross .+|Medley Song (?:Member|Participant|Admin) .+|TestSong (?:Member|Participant|Admin) .+|Metadata song (?:Member|Participant|Admin) .+|Column song (?:Member|Participant|Admin) .+|Existing category song (?:Member|Participant|Admin) .+|Editable metadata (?:Member|Participant|Admin) .+|A very long formatted song title that must stay inside its card (?:Member|Participant|Admin) .+|Medley source (?:Member|Participant|Admin) .+|Medley addition (?:Member|Participant|Admin) .+|Uncategorized group (?:Member|Participant|Admin) .+|Dummy Title (?:Member|Participant|Admin) .+|Detail title (?:Member|Participant|Admin) .+|Detail info (?:Member|Participant|Admin) .+|Detail field (?:Member|Participant|Admin) .+|Detail feedback (?:Member|Participant|Admin) .+|Detail delete (?:Member|Participant|Admin) .+|Detail category (?:Member|Participant|Admin) .+|Medley candidate (?:Member|Participant|Admin) .+|Medley edit candidate (?:Member|Participant|Admin) .+|Detail viewport .+|Move menu .+|Drag move .+|Mobile drag .+|Medley created song (?:Member|Participant|Admin) .+|Program song (?:mobile |layout |link |link edited )?\d{13}b?|Program medley [AB] (?:layout |link )?\d{13}|Plan song (?:.+\s)?\d{13}[a-z]?|Plan special (?:.+\s)?\d{13}|Plan medley [AB] \d{13})$/;

export const testMedleyNamePattern =
  /^(?:(?:Test Medley|Edit Medley|Details medley) (?:Member|Participant|Admin) .+|A medley title that should wrap safely within its column .+|Program medley (?:layout |link )?\d{13}|Plan medley (?:link |drag )?\d{13})$/;

const testCategoryNamePattern =
  /^(?:Party (?:board|detail|medley|layout) (?:Member|Participant|Admin) \d{13}|Party \d{13}|Program (?:mobile |layout |columns |link )?\d{13}|Plan (?:link |drag )?\d{13})$/;

const testLabelNamePattern =
  /^(?:(?:Short|Zed) (?:board|detail|medley|layout) (?:Member|Participant|Admin) \d{13}|(?:Short|Two guitars) \d{13})$/;

export async function createSong(
  request: APIRequestContext,
  songInfo: {
    title: string;
    artist?: string;
    link?: string;
    tempo?: string;
    musical_key?: string;
  },
  role?: WishlistRole,
): Promise<CreatedSong> {
  const response = await request.post("/api/wishlist_create", {
    form: {
      title: songInfo.title,
      artist: songInfo.artist ?? "",
      link: songInfo.link ?? "",
      tempo: songInfo.tempo ?? "",
      musical_key: songInfo.musical_key ?? "",
    },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not create song: ${JSON.stringify(songInfo)} due to ${await response.text()}`,
    );
  }
  const song = (await response.json()) as { id: string };
  return { id: song.id, title: songInfo.title, ...(role && { role }) };
}

export async function moveSongToCategory(
  request: APIRequestContext,
  itemId: string,
  categoryId: string,
): Promise<void> {
  const moved = await request.post("/api/wishlist_move_category", {
    form: { item_id: itemId, category_id: categoryId },
  });
  if (!moved.ok()) {
    throw new Error(
      `Could not move song ${itemId} to category ${categoryId}: ${await moved.text()}`,
    );
  }
}

export async function deleteSong(
  request: APIRequestContext,
  itemId: string,
): Promise<void> {
  const response = await request.post("/api/wishlist_delete", {
    form: { item_id: itemId },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not delete song ${itemId}: ${await response.text()}`,
    );
  }
}

function fixturePath(role: WishlistRole): string {
  return join(fixtureDir, `.fixture-${role}.json`);
}

function readSharedFixtures(role: WishlistRole): RoleFixtures | undefined {
  const path = fixturePath(role);
  if (!existsSync(path)) return undefined;
  return JSON.parse(readFileSync(path, "utf8")) as RoleFixtures;
}

async function withRoleFixtureLock(
  role: WishlistRole,
  run: () => Promise<RoleFixtures>,
): Promise<RoleFixtures> {
  const lock = join(fixtureDir, `.fixture-${role}.lock`);
  const started = Date.now();
  while (true) {
    try {
      closeSync(openSync(lock, "wx"));
      break;
    } catch {
      const shared = readSharedFixtures(role);
      if (shared) return shared;
      if (Date.now() - started > 30_000) {
        throw new Error(`Timed out waiting for ${role} wishlist fixtures`);
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }

  try {
    const shared = readSharedFixtures(role);
    if (shared) return shared;
    return await run();
  } finally {
    try {
      unlinkSync(lock);
    } catch {
      // Another worker may already have cleaned up the lock file.
    }
  }
}

async function createRoleFixtures(
  browser: Browser,
  role: WishlistRole,
): Promise<RoleFixtures> {
  const storageState =
    wishlistRoles.find(([name]) => name === role)?.[1] ?? MEMBER_FILE;
  const roleContext = await browser.newContext({ baseURL, storageState });
  try {
    const heavyCross = await createSong(
      roleContext.request,
      {
        title: heavyCrossTitleFor(role),
        artist: "Gossip",
        link: "https://www.youtube.com/watch?v=tjc36rR4Mq0",
        tempo: "120",
        musical_key: "C major",
      },
      role,
    );
    const medleySongs = await Promise.all(
      [1, 2, 3].map((index) =>
        createSong(
          roleContext.request,
          { title: medleySongTitleFor(role, index) },
          role,
        ),
      ),
    );
    const fixtures = { role, heavyCross, medleySongs };
    writeFileSync(fixturePath(role), JSON.stringify(fixtures));
    return fixtures;
  } finally {
    await roleContext.close();
  }
}

export async function ensureRoleFixtures(
  browser: Browser,
  role: WishlistRole,
): Promise<RoleFixtures> {
  const cached = fixtureCache.get(role);
  if (cached) return cached;

  const pending = (async () => {
    const shared = readSharedFixtures(role);
    if (shared) return shared;
    return withRoleFixtureLock(role, () => createRoleFixtures(browser, role));
  })();

  fixtureCache.set(role, pending);
  return pending;
}

export async function ensureAllRoleFixtures(
  browser: Browser,
): Promise<RoleFixtures[]> {
  const fixtures = [];
  for (const [role] of wishlistRoles) {
    fixtures.push(await ensureRoleFixtures(browser, role));
  }
  return fixtures;
}

type CleanupSong = {
  id: string;
  title: string;
  medley_id: string | null;
  medley_name: string | null;
  plan_only?: boolean;
};

async function listCleanupData(request: APIRequestContext): Promise<{
  items: CleanupSong[];
  programItems: CleanupSong[];
  rounds: { id: string; category_id: string | null }[];
  categories: { id: string; name: string }[];
  labels: { id: string; name: string }[];
}> {
  const [wishlistResponse, programResponse, planResponse] = await Promise.all([
    request.post("/api/wishlist_list"),
    request.post("/api/program_list"),
    request.post("/api/plan_list"),
  ]);
  if (!wishlistResponse.ok()) {
    throw new Error(
      `Could not list wishlist for cleanup: ${await wishlistResponse.text()}`,
    );
  }
  if (!programResponse.ok()) {
    throw new Error(
      `Could not list program for cleanup: ${await programResponse.text()}`,
    );
  }
  if (!planResponse.ok()) {
    throw new Error(
      `Could not list plan for cleanup: ${await planResponse.text()}`,
    );
  }
  const wishlist = (await wishlistResponse.json()) as {
    items: CleanupSong[];
    metadata: {
      categories: { id: string; name: string }[];
      labels: { id: string; name: string }[];
    };
  };
  const program = (await programResponse.json()) as {
    items: CleanupSong[];
    rounds: { id: string; category_id: string | null }[];
  };
  const plan = (await planResponse.json()) as {
    catalog: Array<CleanupSong & { plan_only: boolean }>;
  };
  const songs = new Map<string, CleanupSong>();
  for (const item of [
    ...wishlist.items,
    ...program.items,
    ...plan.catalog.filter((song) => song.plan_only),
  ]) {
    songs.set(item.id, item);
  }
  return {
    items: [...songs.values()],
    programItems: program.items,
    rounds: program.rounds,
    categories: wishlist.metadata.categories,
    labels: wishlist.metadata.labels,
  };
}

export async function cleanupWishlistTestData(
  request: APIRequestContext,
): Promise<void> {
  const listed = await listCleanupData(request);
  const items = listed.items;

  const medleyIds = new Set(
    items
      .filter(
        (item) =>
          item.medley_id &&
          ((item.medley_name && testMedleyNamePattern.test(item.medley_name)) ||
            testSongTitlePattern.test(item.title)),
      )
      .map((item) => item.medley_id as string),
  );
  const programMedleyIds = new Set(
    listed.programItems
      .filter(
        (item) =>
          item.medley_id &&
          ((item.medley_name && testMedleyNamePattern.test(item.medley_name)) ||
            testSongTitlePattern.test(item.title)),
      )
      .map((item) => item.medley_id as string),
  );
  await Promise.all(
    [...medleyIds]
      .filter((medleyId) => !programMedleyIds.has(medleyId))
      .map(async (medleyId) => {
        const disband = await request.post("/api/wishlist_disband_medley", {
          form: { medley_id: medleyId },
        });
        if (!disband.ok()) {
          throw new Error(
            `Could not disband test medley ${medleyId}: ${await disband.text()}`,
          );
        }
      }),
  );

  for (const item of items.filter(({ title }) =>
    testSongTitlePattern.test(title),
  )) {
    if ("plan_only" in item && item.plan_only) {
      const disposed = await request.post("/api/plan_dispose_item", {
        form: { item_id: item.id, delete_song: true },
      });
      if (!disposed.ok()) {
        throw new Error(
          `Could not dispose leftover plan song "${item.title}": ${await disposed.text()}`,
        );
      }
      continue;
    }
    const deleted = await request.post("/api/wishlist_delete", {
      form: { item_id: item.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete leftover test song "${item.title}": ${await deleted.text()}`,
      );
    }
  }

  const testCategories = listed.categories.filter(({ name }) =>
    testCategoryNamePattern.test(name),
  );
  const testCategoryIds = new Set(testCategories.map(({ id }) => id));
  for (const round of listed.rounds.filter(
    (round) => round.category_id && testCategoryIds.has(round.category_id),
  )) {
    const deleted = await request.post("/api/program_delete_round", {
      form: { round_id: round.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete leftover test round ${round.id}: ${await deleted.text()}`,
      );
    }
  }
  for (const category of testCategories) {
    const deleted = await request.post("/api/admin_delete_song_category", {
      form: { id: category.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete test category "${category.name}": ${await deleted.text()}`,
      );
    }
  }
  for (const label of listed.labels.filter(({ name }) =>
    testLabelNamePattern.test(name),
  )) {
    const deleted = await request.post("/api/admin_delete_song_label", {
      form: { id: label.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete test label "${label.name}": ${await deleted.text()}`,
      );
    }
  }
}
