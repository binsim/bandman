import type { Page, Route } from "@playwright/test";

const LOOKUP_SONGS = [
  {
    id: "stub-master-of-puppets",
    title: "Master of Puppets",
    artist: "Metallica",
    musicalKey: "E minor",
  },
  {
    id: "stub-schrei-nach-liebe",
    title: "Schrei nach Liebe",
    artist: "Die Ärzte",
    musicalKey: "D minor",
  },
  {
    id: "stub-atemlos",
    title: "Atemlos durch die Nacht",
    artist: "Helene Fischer",
    musicalKey: "B major",
  },
];

function form(route: Route): URLSearchParams {
  return new URLSearchParams(route.request().postData() ?? "");
}

function sameText(left: string, right: string): boolean {
  return left.trim().toLowerCase() === right.trim().toLowerCase();
}

function songFor(title: string, artist: string) {
  return LOOKUP_SONGS.find(
    (song) => sameText(song.title, title) && sameText(song.artist, artist),
  );
}

function featuresFor(title: string, artist: string) {
  const song = songFor(title, artist);
  return song
    ? { tempo: 120, musical_key: song.musicalKey }
    : { tempo: null, musical_key: null };
}

async function fulfillJson(route: Route, body: unknown): Promise<void> {
  await route.fulfill({
    status: 200,
    contentType: "application/json",
    body: JSON.stringify(body),
  });
}

export async function stubSongLookup(page: Page): Promise<void> {
  await page.route("**/api/wishlist_suggest", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 250));
    const params = form(route);
    const title = (params.get("title") ?? "").trim();
    const artist = (params.get("artist") ?? "").trim();
    if (params.get("kind") === "Artist") {
      await fulfillJson(
        route,
        sameText(artist, "Metallica") ? [{ Artist: "Metallica" }] : [],
      );
      return;
    }
    const song = LOOKUP_SONGS.find((item) => sameText(item.title, title));
    await fulfillJson(
      route,
      song
        ? [
            {
              Track: {
                id: song.id,
                title: song.title,
                artist: song.artist,
              },
            },
          ]
        : [],
    );
  });

  await page.route("**/api/wishlist_lookup_song_features", async (route) => {
    const params = form(route);
    await fulfillJson(
      route,
      featuresFor(params.get("title") ?? "", params.get("artist") ?? ""),
    );
  });

  await page.route("**/api/wishlist_lookup_track_features", async (route) => {
    const trackId = form(route).get("track_id") ?? "";
    const song = LOOKUP_SONGS.find((item) => item.id === trackId);
    await fulfillJson(
      route,
      song
        ? { tempo: 120, musical_key: song.musicalKey }
        : { tempo: null, musical_key: null },
    );
  });
}
