import type { ReleaseAsset } from "../hooks/useReleases";

export type System = "Windows" | "Mac" | "Linux";

const agent = navigator.userAgent;

/** The visitor's system, or nothing on a phone. */
export const here: System | undefined = /Android|iPhone|iPad/i.test(agent) ? undefined
  : /Windows/i.test(agent) ? "Windows" : /Macintosh/i.test(agent) && navigator.maxTouchPoints < 2 ? "Mac" : /Linux|X11/i.test(agent) ? "Linux" : undefined;

export const systems = ["Windows", "Mac", "Linux"] as const;

export const isProgram = ({ name }: ReleaseAsset) => /\.(exe|dmg|AppImage)$/i.test(name);
export const isPortable = ({ name }: ReleaseAsset) => /\.zip$/i.test(name);

export const systemOf = (name: string): System => (/-Mac-/.test(name) ? "Mac" : /-Linux-/.test(name) ? "Linux" : "Windows");

const processorOf = (name: string) => /arm64|x64|x86/i.exec(name)?.[0].toLowerCase();

/** Every Mac tells websites it has Intel, so there both are. */
export const isForThisProcessor = (name: string) => here === "Mac" || processorOf(name) === (/arm64|aarch64/i.test(agent) ? "arm64" : "x64");

/** The system and processor a file is for, like "Windows (x64)". */
export function kindOf(name: string) {
  const system = systemOf(name);
  const processor = processorOf(name);
  if (system === "Mac") return processor === "arm64" ? "Mac (Apple silicon)" : "Mac (Intel)";
  return processor ? `${system} (${processor === "arm64" ? "Arm64" : processor})` : system;
}
