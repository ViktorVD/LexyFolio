// Signed automatic updates. The updater downloads from GitHub Releases and only
// installs files signed with the project's private key (checked in Rust).
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type { Update };

/** Returns the available update, or null when up to date. Throws on network errors. */
export async function findUpdate(): Promise<Update | null> {
  return await check({ timeout: 15000 });
}

/** Download, verify and install, then restart. `onProgress` receives 0..100. */
export async function installUpdate(update: Update, onProgress: (pct: number) => void): Promise<void> {
  let total = 0;
  let done = 0;
  await update.downloadAndInstall((e) => {
    if (e.event === "Started") total = e.data.contentLength ?? 0;
    if (e.event === "Progress") {
      done += e.data.chunkLength;
      if (total) onProgress(Math.min(100, Math.round((done / total) * 100)));
    }
    if (e.event === "Finished") onProgress(100);
  });
  await relaunch();
}
