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
  /^(?:Heavy Cross (?:Member|Participant|Admin) .+|Medley Song (?:Member|Participant|Admin) .+|TestSong (?:Member|Participant|Admin) .+|Dummy Title (?:Member|Participant|Admin) .+|Medley candidate (?:Member|Participant|Admin) .+)$/;

export const testMedleyNamePattern =
  /^(?:Test Medley|Edit Medley) (?:Member|Participant|Admin) .+$/;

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
    const medleySongs = [];
    for (const index of [1, 2, 3]) {
      medleySongs.push(
        await createSong(
          roleContext.request,
          { title: medleySongTitleFor(role, index) },
          role,
        ),
      );
    }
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

export async function cleanupWishlistTestData(
  request: APIRequestContext,
): Promise<void> {
  const response = await request.post("/api/wishlist_list");
  if (!response.ok()) {
    throw new Error(
      `Could not list wishlist for cleanup: ${await response.text()}`,
    );
  }
  const items = (await response.json()) as {
    id: string;
    title: string;
    medley_id: string | null;
    medley_name: string | null;
  }[];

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
  await Promise.all(
    [...medleyIds].map(async (medleyId) => {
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

  const refreshed = await request.post("/api/wishlist_list");
  if (!refreshed.ok()) {
    throw new Error(
      `Could not list songs after medley cleanup: ${await refreshed.text()}`,
    );
  }
  const remaining = (await refreshed.json()) as { id: string; title: string }[];
  await Promise.all(
    remaining
      .filter(({ title }) => testSongTitlePattern.test(title))
      .map(async ({ id, title }) => {
        const deleted = await request.post("/api/wishlist_delete", {
          form: { item_id: id },
        });
        if (!deleted.ok()) {
          throw new Error(
            `Could not delete leftover test song "${title}": ${await deleted.text()}`,
          );
        }
      }),
  );
}
