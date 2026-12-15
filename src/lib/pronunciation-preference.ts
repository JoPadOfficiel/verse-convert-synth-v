import type { PronunciationProfile } from "@/lib/tauri";

const PROFILE_KEY = "verse.pronunciationProfile";
const LECTURA_VERSION_KEY = "verse.lecturaVersion";

export type LecturaVersionChoice = "auto" | "v1";

/** Restore a supported choice; a fresh installation starts with offline Automatic. */
export function storedPronunciationProfile(): PronunciationProfile {
  try {
    const value = localStorage.getItem(PROFILE_KEY);
    if (value === "automaticFrenchEnglish") return "automatic";
    if (
      value === "automatic" ||
      value === "frenchMillefeuille" ||
      value === "englishArpabet" ||
      value === "spanishDiffSinger" ||
      value === "portugueseDiffSinger" ||
      value === "germanDiffSinger" ||
      value === "default"
    ) return value;
  } catch {
    // Unavailable storage must not prevent the application from opening.
  }
  return "automatic";
}

/** Called only after the selected profile's analysis has been accepted. */
export function storePronunciationProfile(profile: PronunciationProfile): void {
  try {
    localStorage.setItem(PROFILE_KEY, profile);
  } catch {
    // The accepted choice still works for this session when storage is disabled.
  }
}

/** Restore Automatic until a service contract has been validated this session. */
export function storedLecturaVersion(): LecturaVersionChoice {
  try {
    return localStorage.getItem(LECTURA_VERSION_KEY) === "v1" ? "v1" : "auto";
  } catch {
    return "auto";
  }
}

export function storeLecturaVersion(version: LecturaVersionChoice): void {
  try {
    localStorage.setItem(LECTURA_VERSION_KEY, version);
  } catch {
    // The accepted choice still works for this session when storage is disabled.
  }
}
