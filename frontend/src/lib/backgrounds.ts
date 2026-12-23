// Optimierte HD-Druckraster-Stadionhintergründe für FS27 (WebP, relative BASE_URL für Tauri + PWA).
const base = (import.meta.env.BASE_URL || "./").replace(/\/$/, "");

export const FS27_BACKGROUNDS = [
  "bg-01-barca-camp-nou.webp",
  "bg-02-bayern-allianz-arena.webp",
  "bg-03-bvb-suedtribuene.webp",
  "bg-04-bvb-signal-iduna-park.webp",
  "bg-05-chelsea-stamford-bridge.webp",
  "bg-06-chelsea-flags.webp",
  "bg-07-liverpool-anfield-kop.webp",
  "bg-08-napoli-maradona.webp",
  "bg-09-manutd-old-trafford.webp",
  "bg-10-psg-parc-des-princes.webp",
  "bg-11-psg-trocadero-paris.webp",
  "bg-12-psg-fans-flags.webp",
] as const;

export type Fs27BgFile = (typeof FS27_BACKGROUNDS)[number];

export type Fs27Scene =
  | "start"
  | "wizard-leagues"
  | "wizard-cups"
  | "saison"
  | "tabellen"
  | "pokale"
  | "transfer"
  | "statistiken"
  | "spieltag";

const SCENE_BG: Record<Fs27Scene, Fs27BgFile> = {
  start: "bg-01-barca-camp-nou.webp",
  "wizard-leagues": "bg-03-bvb-suedtribuene.webp",
  "wizard-cups": "bg-06-chelsea-flags.webp",
  saison: "bg-02-bayern-allianz-arena.webp",
  tabellen: "bg-08-napoli-maradona.webp",
  pokale: "bg-05-chelsea-stamford-bridge.webp",
  transfer: "bg-04-bvb-signal-iduna-park.webp",
  statistiken: "bg-09-manutd-old-trafford.webp",
  spieltag: "bg-07-liverpool-anfield-kop.webp",
};

export function backgroundUrl(file: Fs27BgFile): string {
  return `${base}/backgrounds/${file}`;
}

export function sceneBackgroundUrl(scene: Fs27Scene): string {
  return backgroundUrl(SCENE_BG[scene]);
}
