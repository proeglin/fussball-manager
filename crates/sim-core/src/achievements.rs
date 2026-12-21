//! Spielstandübergreifendes Achievement- & Sammelkarten-System (39 versteckte Slots).
//!
//! Die 39 Definitionen werden zentral aus `data/achievements/catalog.json` geladen.
//! Der Spielerfortschritt (`AchievementProfile`) lebt auf Profil-Ebene, völlig unabhängig
//! vom aktiven Liga-Spielstand oder historischen Turnier.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub const ACHIEVEMENT_SCHEMA_VERSION: u32 = 1;
pub const EXPECTED_CATALOG_SIZE: usize = 39;

const CATALOG_JSON: &str = include_str!("../data/achievements/catalog.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementCategory {
    Season,
    Matchday,
    TransferMarket,
    Statistics,
    Tournaments,
    Editor,
    Secret,
}

impl AchievementCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Season => "Saison",
            Self::Matchday => "Spieltag",
            Self::TransferMarket => "Transfermarkt",
            Self::Statistics => "Statistiken",
            Self::Tournaments => "Historische Turniere",
            Self::Editor => "Editor",
            Self::Secret => "Geheimnis",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardRarity {
    Common,
    Rare,
    Epic,
    Legend,
}

impl CardRarity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Common => "Gewöhnlich",
            Self::Rare => "Selten",
            Self::Epic => "Episch",
            Self::Legend => "Legendär",
        }
    }
}

/// Typisierte, abwärtskompatible Auslösebedingung für Achievements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AchievementCondition {
    /// Platzhalter-Slot: löst im normalen Spielbetrieb niemals unbeabsichtigt aus.
    Unconfigured,
    SeasonsStarted {
        min: u32,
    },
    MatchesSimulated {
        min: u32,
    },
    ManualMatchesPlayed {
        min: u32,
    },
    GoalsInSingleMatch {
        min: u8,
    },
    GoalDiffInSingleMatch {
        min_diff: u8,
    },
    TransfersCompleted {
        min: u32,
    },
    SingleTransferFeeAtLeast {
        min_eur: u64,
    },
    TopTransferOrFee {
        min_overall: u8,
        min_fee_eur: u64,
    },
    TransfersOrVolume {
        min_transfers: u32,
        min_volume_eur: u64,
    },
    SeasonsCompleted {
        min: u32,
    },
    TournamentCompleted {
        min: u32,
    },
    HistoricalTournamentsCompleted {
        min: u32,
        #[serde(default)]
        require_both_kinds: bool,
    },
    StatsTabsVisited {
        required: Vec<String>,
    },
    EditorActions {
        min: u32,
    },
    CustomFlag {
        key: String,
    },
    /// Platin-Karte: schaltet automatisch frei, sobald alle anderen Katalog-Karten freigeschaltet sind.
    AllOtherUnlocked,
}

/// Metadaten der zugehörigen exklusiven digitalen Sammelkarte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollectibleCardMeta {
    pub card_id: String,
    pub card_number: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub artwork_path: Option<String>,
    #[serde(default)]
    pub reveal_video_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_freeze_at_sec: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_zoom_origin: Option<[f64; 2]>,
    pub flavor_text: String,
}

/// Ein Eintrag im zentralen Achievement-Katalog (`catalog.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AchievementDefinition {
    pub id: String,
    pub number: u16,
    #[serde(default = "default_hidden")]
    pub hidden: bool,
    pub category: AchievementCategory,
    pub rarity: CardRarity,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub hint: Option<String>,
    pub condition: AchievementCondition,
    pub card: CollectibleCardMeta,
}

fn default_hidden() -> bool {
    true
}

fn default_schema_version() -> u32 {
    ACHIEVEMENT_SCHEMA_VERSION
}

/// Ein freigeschaltetes Achievement im Spielerprofil.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlockedAchievement {
    pub id: String,
    pub unlocked_at_iso: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_note: Option<String>,
}

/// Spielstandübergreifende kumulative Zähler für die Auswertung von Achievement-Bedingungen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AchievementStats {
    pub matches_simulated: u32,
    pub manual_matches_played: u32,
    pub transfers_completed: u32,
    pub total_transfer_volume_eur: u64,
    pub seasons_started: u32,
    pub seasons_completed: u32,
    pub tournaments_completed: u32,
    pub max_goals_in_match: u8,
    pub max_goal_diff_in_match: u8,
    pub max_transfer_fee_eur: u64,
    pub max_transfer_player_overall: u8,
    pub editor_actions: u32,
    pub stats_tabs_visited: BTreeSet<String>,
    pub historical_tournaments_played: BTreeSet<String>,
    pub historical_wc_completed: bool,
    pub historical_euro_completed: bool,
    pub custom_flags: BTreeSet<String>,
}

/// Persistentes Spielerprofil für Achievements & Sammelkarten (spielstandübergreifend).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AchievementProfile {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub unlocked: BTreeMap<String, UnlockedAchievement>,
    #[serde(default)]
    pub stats: AchievementStats,
    /// Nicht-persistierte Warteschlange für neu freigeschaltete Toasts aus Backend-Hooks.
    #[serde(skip)]
    pub pending_notices: Vec<UnlockedAchievementNotice>,
}

impl Default for AchievementProfile {
    fn default() -> Self {
        Self {
            schema_version: ACHIEVEMENT_SCHEMA_VERSION,
            unlocked: BTreeMap::new(),
            stats: AchievementStats::default(),
            pending_notices: Vec::new(),
        }
    }
}

impl AchievementProfile {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self)
            .map_err(|e| format!("Achievement-Profil konnte nicht serialisiert werden: {e}"))
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let mut parsed: Self = serde_json::from_str(raw)
            .map_err(|e| format!("Achievement-Profil ist ungültig: {e}"))?;
        if parsed.schema_version == 0 {
            parsed.schema_version = ACHIEVEMENT_SCHEMA_VERSION;
        }
        if parsed.schema_version != ACHIEVEMENT_SCHEMA_VERSION {
            return Err(format!(
                "Nicht unterstützte Achievement-Profil-Version: {} (erwartet: {})",
                parsed.schema_version, ACHIEVEMENT_SCHEMA_VERSION
            ));
        }
        Ok(parsed)
    }

    pub fn reset(&mut self) {
        self.unlocked.clear();
        self.stats = AchievementStats::default();
        self.pending_notices.clear();
    }

    pub fn drain_pending_notices(&mut self) -> Vec<UnlockedAchievementNotice> {
        std::mem::take(&mut self.pending_notices)
    }
}

/// Ereignisse aus dem Spielverlauf, die das Profil fortschreiben und gegen den Katalog prüfen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AchievementEvent {
    SeasonStarted {
        #[serde(default)]
        context_note: Option<String>,
    },
    MatchesSimulated {
        count: u32,
        #[serde(default)]
        max_goals_in_match: u8,
        #[serde(default)]
        max_goal_diff_in_match: u8,
        #[serde(default)]
        context_note: Option<String>,
    },
    MatchSubmitted {
        total_goals: u8,
        #[serde(default)]
        goal_diff: u8,
        #[serde(default)]
        context_note: Option<String>,
    },
    TransferCompleted {
        fee_eur: u64,
        #[serde(default)]
        player_overall: u8,
        #[serde(default)]
        context_note: Option<String>,
    },
    SeasonCompleted {
        #[serde(default)]
        season_label: Option<String>,
    },
    TournamentMatchPlayed {
        total_goals: u8,
        #[serde(default)]
        tournament_finished: bool,
        #[serde(default)]
        tournament_id: Option<String>,
        #[serde(default)]
        tournament_kind: Option<String>,
        #[serde(default)]
        tournament_name: Option<String>,
    },
    StatsTabVisited {
        tab: String,
    },
    EditorAction {
        action: String,
    },
    CustomFlag {
        key: String,
        #[serde(default)]
        context_note: Option<String>,
    },
}

/// Benachrichtigung für das UI (Toast), sobald ein Achievement neu entdeckt wurde.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnlockedAchievementNotice {
    pub id: String,
    pub number: u16,
    pub title: String,
    pub description: String,
    pub category: AchievementCategory,
    pub rarity: CardRarity,
    pub unlocked_at_iso: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_note: Option<String>,
    pub card: CollectibleCardMeta,
}

/// Spoiler-sichere Kartenansicht für das UI-Sammelalbum.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AchievementCardView {
    pub card_id: String,
    pub card_number: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub artwork_path: Option<String>,
    #[serde(default)]
    pub reveal_video_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_freeze_at_sec: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_zoom_origin: Option<[f64; 2]>,
    pub flavor_text: String,
}

/// Ein einzelner Slot in der UI-Übersicht (versteckte, gesperrte Einträge sind spoilerfrei maskiert).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AchievementOverviewEntry {
    pub id: String,
    pub number: u16,
    pub hidden: bool,
    pub unlocked: bool,
    pub category: AchievementCategory,
    pub category_label: String,
    pub rarity: CardRarity,
    pub rarity_label: String,
    pub title: String,
    pub description: Option<String>,
    pub hint: Option<String>,
    pub unlocked_at_iso: Option<String>,
    pub context_note: Option<String>,
    pub card: AchievementCardView,
}

/// Gesamtübersicht für das Sammelkarten-Album & Header-Zähler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AchievementsOverview {
    pub schema_version: u32,
    pub unlocked_count: usize,
    pub total_count: usize,
    pub stats: AchievementStats,
    pub entries: Vec<AchievementOverviewEntry>,
}

/// Liefert den eingebetteten 39er-Achievement-Katalog (einmalig geparst).
pub fn catalog() -> &'static [AchievementDefinition] {
    static CATALOG: OnceLock<Vec<AchievementDefinition>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(CATALOG_JSON)
            .expect("Eingebetteter Achievement-Katalog (catalog.json) ist ungültig")
    })
}

fn event_context_note(event: &AchievementEvent) -> Option<String> {
    match event {
        AchievementEvent::SeasonStarted { context_note }
        | AchievementEvent::MatchesSimulated { context_note, .. }
        | AchievementEvent::MatchSubmitted { context_note, .. }
        | AchievementEvent::TransferCompleted { context_note, .. }
        | AchievementEvent::CustomFlag { context_note, .. } => context_note.clone(),
        AchievementEvent::SeasonCompleted { season_label } => season_label.clone(),
        AchievementEvent::TournamentMatchPlayed {
            tournament_name, ..
        } => tournament_name.clone(),
        AchievementEvent::StatsTabVisited { tab } => Some(tab.clone()),
        AchievementEvent::EditorAction { action } => Some(action.clone()),
    }
}

fn apply_event_to_stats(stats: &mut AchievementStats, event: &AchievementEvent) {
    match event {
        AchievementEvent::SeasonStarted { .. } => {
            stats.seasons_started = stats.seasons_started.saturating_add(1);
        }
        AchievementEvent::MatchesSimulated {
            count,
            max_goals_in_match,
            max_goal_diff_in_match,
            ..
        } => {
            stats.matches_simulated = stats.matches_simulated.saturating_add(*count);
            stats.max_goals_in_match = stats.max_goals_in_match.max(*max_goals_in_match);
            stats.max_goal_diff_in_match =
                stats.max_goal_diff_in_match.max(*max_goal_diff_in_match);
        }
        AchievementEvent::MatchSubmitted {
            total_goals,
            goal_diff,
            ..
        } => {
            stats.matches_simulated = stats.matches_simulated.saturating_add(1);
            stats.manual_matches_played = stats.manual_matches_played.saturating_add(1);
            stats.max_goals_in_match = stats.max_goals_in_match.max(*total_goals);
            stats.max_goal_diff_in_match = stats.max_goal_diff_in_match.max(*goal_diff);
        }
        AchievementEvent::TransferCompleted {
            fee_eur,
            player_overall,
            ..
        } => {
            stats.transfers_completed = stats.transfers_completed.saturating_add(1);
            stats.total_transfer_volume_eur =
                stats.total_transfer_volume_eur.saturating_add(*fee_eur);
            stats.max_transfer_fee_eur = stats.max_transfer_fee_eur.max(*fee_eur);
            stats.max_transfer_player_overall =
                stats.max_transfer_player_overall.max(*player_overall);
        }
        AchievementEvent::SeasonCompleted { .. } => {
            stats.seasons_completed = stats.seasons_completed.saturating_add(1);
        }
        AchievementEvent::TournamentMatchPlayed {
            total_goals,
            tournament_finished,
            tournament_id,
            tournament_kind,
            ..
        } => {
            stats.matches_simulated = stats.matches_simulated.saturating_add(1);
            stats.max_goals_in_match = stats.max_goals_in_match.max(*total_goals);
            if *tournament_finished {
                stats.tournaments_completed = stats.tournaments_completed.saturating_add(1);
                if let Some(tid) = tournament_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    stats.historical_tournaments_played.insert(tid.to_string());
                    if tid.starts_with("wc_") || tid.starts_with("wm") {
                        stats.historical_wc_completed = true;
                    } else if tid.starts_with("euro_") || tid.starts_with("em") {
                        stats.historical_euro_completed = true;
                    }
                }
                if let Some(kind) = tournament_kind.as_deref() {
                    match kind.trim().to_ascii_lowercase().as_str() {
                        "world_cup" | "wm" => stats.historical_wc_completed = true,
                        "euro" | "em" => stats.historical_euro_completed = true,
                        _ => {}
                    }
                }
            }
        }
        AchievementEvent::StatsTabVisited { tab } => {
            let trimmed = tab.trim();
            if !trimmed.is_empty() {
                stats.stats_tabs_visited.insert(trimmed.to_string());
            }
        }
        AchievementEvent::EditorAction { .. } => {
            stats.editor_actions = stats.editor_actions.saturating_add(1);
        }
        AchievementEvent::CustomFlag { key, .. } => {
            let trimmed = key.trim();
            if !trimmed.is_empty() {
                stats.custom_flags.insert(trimmed.to_string());
            }
        }
    }
}

fn condition_met(condition: &AchievementCondition, stats: &AchievementStats) -> bool {
    match condition {
        AchievementCondition::Unconfigured => false,
        AchievementCondition::SeasonsStarted { min } => stats.seasons_started >= *min,
        AchievementCondition::MatchesSimulated { min } => stats.matches_simulated >= *min,
        AchievementCondition::ManualMatchesPlayed { min } => stats.manual_matches_played >= *min,
        AchievementCondition::GoalsInSingleMatch { min } => stats.max_goals_in_match >= *min,
        AchievementCondition::GoalDiffInSingleMatch { min_diff } => {
            stats.max_goal_diff_in_match >= *min_diff
        }
        AchievementCondition::TransfersCompleted { min } => stats.transfers_completed >= *min,
        AchievementCondition::SingleTransferFeeAtLeast { min_eur } => {
            stats.max_transfer_fee_eur >= *min_eur
        }
        AchievementCondition::TopTransferOrFee {
            min_overall,
            min_fee_eur,
        } => {
            stats.max_transfer_player_overall >= *min_overall
                || stats.max_transfer_fee_eur >= *min_fee_eur
        }
        AchievementCondition::TransfersOrVolume {
            min_transfers,
            min_volume_eur,
        } => {
            stats.transfers_completed >= *min_transfers
                || stats.total_transfer_volume_eur >= *min_volume_eur
        }
        AchievementCondition::SeasonsCompleted { min } => stats.seasons_completed >= *min,
        AchievementCondition::TournamentCompleted { min } => stats.tournaments_completed >= *min,
        AchievementCondition::HistoricalTournamentsCompleted {
            min,
            require_both_kinds,
        } => {
            stats.historical_tournaments_played.len() >= *min as usize
                && (!*require_both_kinds
                    || (stats.historical_wc_completed && stats.historical_euro_completed))
        }
        AchievementCondition::StatsTabsVisited { required } => {
            !required.is_empty()
                && required
                    .iter()
                    .all(|tab| stats.stats_tabs_visited.contains(tab))
        }
        AchievementCondition::EditorActions { min } => stats.editor_actions >= *min,
        AchievementCondition::CustomFlag { key } => stats.custom_flags.contains(key),
        AchievementCondition::AllOtherUnlocked => false,
    }
}

fn unlock_def(
    profile: &mut AchievementProfile,
    def: &AchievementDefinition,
    ts: &str,
    context_note: Option<String>,
) -> UnlockedAchievementNotice {
    profile.unlocked.insert(
        def.id.clone(),
        UnlockedAchievement {
            id: def.id.clone(),
            unlocked_at_iso: ts.to_string(),
            context_note: context_note.clone(),
        },
    );
    let notice = UnlockedAchievementNotice {
        id: def.id.clone(),
        number: def.number,
        title: def.title.clone(),
        description: def.description.clone(),
        category: def.category,
        rarity: def.rarity,
        unlocked_at_iso: ts.to_string(),
        context_note,
        card: def.card.clone(),
    };
    profile.pending_notices.push(notice.clone());
    notice
}

/// Reine Evaluierungs-Engine: schreibt Event in `profile.stats` fort, prüft alle noch
/// gesperrten Katalog-Einträge (inkl. Platin-Karte `AllOtherUnlocked`) und liefert
/// neu freigeschaltete Achievements zurück.
pub fn record_event_and_evaluate(
    profile: &mut AchievementProfile,
    event: AchievementEvent,
    catalog: &[AchievementDefinition],
    now_iso: &str,
) -> Vec<UnlockedAchievementNotice> {
    let context_note = event_context_note(&event);
    apply_event_to_stats(&mut profile.stats, &event);

    let ts = if now_iso.trim().is_empty() {
        "1970-01-01T00:00:00Z".to_string()
    } else {
        now_iso.trim().to_string()
    };

    let mut newly_unlocked = Vec::new();
    for def in catalog {
        if profile.unlocked.contains_key(&def.id) {
            continue;
        }
        if matches!(def.condition, AchievementCondition::AllOtherUnlocked) {
            continue;
        }
        if condition_met(&def.condition, &profile.stats) {
            let notice = unlock_def(profile, def, &ts, context_note.clone());
            newly_unlocked.push(notice);
        }
    }

    // Zweiter Durchlauf: Platin-Karte(n) (`AllOtherUnlocked`) automatisch prüfen.
    for def in catalog {
        if profile.unlocked.contains_key(&def.id) {
            continue;
        }
        if !matches!(def.condition, AchievementCondition::AllOtherUnlocked) {
            continue;
        }
        let all_others_done = catalog
            .iter()
            .filter(|other| other.id != def.id)
            .all(|other| profile.unlocked.contains_key(&other.id));
        if all_others_done && catalog.len() > 1 {
            let notice = unlock_def(
                profile,
                def,
                &ts,
                Some("Alle anderen Sammelkarten freigeschaltet".to_string()),
            );
            newly_unlocked.push(notice);
        }
    }
    newly_unlocked
}

/// Erstellt die spoilerfreie UI-Übersicht über alle 39 Achievements & Sammelkarten.
pub fn overview(
    profile: &AchievementProfile,
    catalog: &[AchievementDefinition],
) -> AchievementsOverview {
    let mut unlocked_count = 0usize;
    let entries = catalog
        .iter()
        .map(|def| {
            let unlocked_entry = profile.unlocked.get(&def.id);
            let is_unlocked = unlocked_entry.is_some();
            if is_unlocked {
                unlocked_count += 1;
            }
            let masked = !is_unlocked && def.hidden;
            let card = if masked {
                AchievementCardView {
                    card_id: def.card.card_id.clone(),
                    card_number: def.card.card_number.clone(),
                    title: "???".to_string(),
                    subtitle: "Versteckte Sammelkarte".to_string(),
                    artwork_path: None,
                    reveal_video_path: None,
                    reveal_freeze_at_sec: None,
                    reveal_zoom_origin: None,
                    flavor_text: String::new(),
                }
            } else {
                AchievementCardView {
                    card_id: def.card.card_id.clone(),
                    card_number: def.card.card_number.clone(),
                    title: def.card.title.clone(),
                    subtitle: def.card.subtitle.clone(),
                    artwork_path: def.card.artwork_path.clone(),
                    reveal_video_path: def.card.reveal_video_path.clone(),
                    reveal_freeze_at_sec: def.card.reveal_freeze_at_sec,
                    reveal_zoom_origin: def.card.reveal_zoom_origin,
                    flavor_text: def.card.flavor_text.clone(),
                }
            };
            AchievementOverviewEntry {
                id: def.id.clone(),
                number: def.number,
                hidden: def.hidden,
                unlocked: is_unlocked,
                category: def.category,
                category_label: def.category.label().to_string(),
                rarity: def.rarity,
                rarity_label: def.rarity.label().to_string(),
                title: if masked {
                    "Verstecktes Achievement".to_string()
                } else {
                    def.title.clone()
                },
                description: if masked {
                    None
                } else {
                    Some(def.description.clone())
                },
                hint: def.hint.clone(),
                unlocked_at_iso: unlocked_entry.map(|u| u.unlocked_at_iso.clone()),
                context_note: unlocked_entry.and_then(|u| u.context_note.clone()),
                card,
            }
        })
        .collect();

    AchievementsOverview {
        schema_version: profile.schema_version,
        unlocked_count,
        total_count: catalog.len(),
        stats: profile.stats.clone(),
        entries,
    }
}
