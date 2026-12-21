import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const fixtureDir = join(__dirname, "../playwright");

export default async function globalSetup(): Promise<void> {
  mkdirSync(fixtureDir, { recursive: true });
  for (const name of readdirSync(fixtureDir)) {
    if (name === ".e2e-run-id" || name.startsWith(".fixture-")) {
      rmSync(join(fixtureDir, name), { force: true });
    }
  }
  writeFileSync(join(fixtureDir, ".e2e-run-id"), `${Date.now()}`);
}
