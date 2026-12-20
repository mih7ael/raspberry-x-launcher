// Native file/folder dialogs. Only the chosen path is returned to the UI;
// the backend validates it before use.
import { open, save } from "@tauri-apps/plugin-dialog";

import { t } from "../i18n";
export async function pickExecutable(title = t("Choose a program")): Promise<string | null> {
  const r = await open({ title, multiple: false, directory: false, filters: [{ name: t("Programs"), extensions: ["exe"] }] });
  return typeof r === "string" ? r : null;
}

export async function pickFolder(title = t("Choose a folder")): Promise<string | null> {
  const r = await open({ title, multiple: false, directory: true });
  return typeof r === "string" ? r : null;
}

export async function pickImage(): Promise<string | null> {
  const r = await open({
    title: t("Choose artwork"),
    multiple: false,
    filters: [{ name: t("Images"), extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp"] }],
  });
  return typeof r === "string" ? r : null;
}

export async function pickJsonToOpen(title = t("Import profiles")): Promise<string | null> {
  const r = await open({ title, multiple: false, filters: [{ name: "Raspberry X export", extensions: ["json"] }] });
  return typeof r === "string" ? r : null;
}

export async function pickJsonToSave(title = t("Export profiles"), name = "raspberry-x-launcher"): Promise<string | null> {
  const date = new Date().toISOString().slice(0, 10);
  return await save({ title, defaultPath: `${name}-${date}.json`, filters: [{ name: "Raspberry X export", extensions: ["json"] }] });
}
