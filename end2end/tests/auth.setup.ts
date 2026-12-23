import { test as setup, BrowserContext } from "@playwright/test";
import {
  ADMIN_FILE,
  ADMIN_PASSWORD,
  ADMIN_USERNAME,
  MEMBER_FILE,
  MEMBER_PASSWORD,
  MEMBER_USERNAME,
  PARTICIPANT_FILE,
  PARTICIPANT_PASSWORD,
  PARTICIPANT_USERNAME,
  setPassword,
} from "./helpers";

export async function loginAsMember(
  context: BrowserContext,
  username: string,
  password: string,
) {
  const response = await context.request.post("/api/login", {
    form: { name: username, password },
  });
  if (!response.ok()) {
    throw new Error(
      `Login failed: ${response.status()} ${await response.text()}`,
    );
  }
}

async function createMember(
  context: BrowserContext,
  role: "member" | "participant",
) {
  const response = await context.request.post("/api/admin_create_member", {
    form: {
      name: role == "member" ? MEMBER_USERNAME : PARTICIPANT_USERNAME,
      role,
    },
  });
  if (!response.ok()) {
    const errorMessage = await response.text();
    if (errorMessage.includes("A member with this name already exists")) {
      return;
    }
    throw new Error(
      `Creating member failed: ${response.status()} ${errorMessage}`,
    );
  }
}

setup("authenticate as admin", async ({ browser }) => {
  const context = await browser.newContext();
  await loginAsMember(context, ADMIN_USERNAME, ADMIN_PASSWORD);
  await context.storageState({ path: ADMIN_FILE });
  await context.close();
});

setup("authenticate as participant", async ({ browser }) => {
  const context = await browser.newContext();
  await loginAsMember(context, ADMIN_USERNAME, ADMIN_PASSWORD);
  await createMember(context, "participant");
  await setPassword(context, PARTICIPANT_USERNAME, PARTICIPANT_PASSWORD);
  await loginAsMember(context, PARTICIPANT_USERNAME, PARTICIPANT_PASSWORD);
  await context.storageState({ path: PARTICIPANT_FILE });
  await context.close();
});

setup("authenticate as member", async ({ browser }) => {
  const context = await browser.newContext();
  await loginAsMember(context, ADMIN_USERNAME, ADMIN_PASSWORD);
  await createMember(context, "member");
  await setPassword(context, MEMBER_USERNAME, MEMBER_PASSWORD);
  await loginAsMember(context, MEMBER_USERNAME, MEMBER_PASSWORD);
  await context.storageState({ path: MEMBER_FILE });
  await context.close();
});
