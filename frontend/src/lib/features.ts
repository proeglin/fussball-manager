/**
 * Zentrale Feature-Flags der FS27-Oberfläche.
 *
 * `COLLECTIBLE_CARDS_ENABLED = false` blendet das gesamte Sammelkarten- & Achievement-Feature
 * vollständig aus der UI aus (Startscreen-Kachel, Unlock-Toasts, Modals, Reveals, Vorschau-Menüs),
 * während sämtliche Datenmodelle, Komponenten und Backend-Hooks erhalten bleiben und jederzeit
 * über dieses eine Flag wieder aktivierbar sind.
 */
export const COLLECTIBLE_CARDS_ENABLED = false;
