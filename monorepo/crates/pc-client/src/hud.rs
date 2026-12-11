use crate::audio::NavalAudioBank;
use crate::camera::TabletopCameraRig;
use crate::net::NetworkBridge;
use bevy::picking::prelude::{PointerButton, PointerClick};
use bevy::prelude::*;
use bevy::text::FontSize;
use game_core::{
    AiDifficulty, GameMode, GamePhase, Orientation, PlayerColor, PlayerId, ShipPlacement, ShipType,
    ShotResult, TOTAL_FLEET_SHIPS,
};

/// 3-second auto-fading Ship Hit Declaration banner displayed strictly after Confirm / End Turn.
#[derive(Resource, Debug, Default)]
pub struct ShipHitBannerState {
    pub active: Option<ShipHitAnnouncement>,
}

#[derive(Debug, Clone)]
pub struct ShipHitAnnouncement {
    pub title: String,
    pub subtitle: String,
    #[allow(dead_code)]
    pub ship_type: ShipType,
    pub is_sunk: bool,
    pub remaining_secs: f32,
}

impl ShipHitBannerState {
    pub fn show_from_results(&mut self, shooter_is_local: bool, results: &[ShotResult]) {
        // Prioritize announcing a sunk ship; otherwise announce the first confirmed hit in the volley
        let featured = results
            .iter()
            .filter_map(|r| match *r {
                ShotResult::Hit {
                    ship_type,
                    is_sunk,
                    coord,
                } => Some((ship_type, is_sunk, coord)),
                ShotResult::Miss { .. } => None,
            })
            .max_by_key(|&(_, is_sunk, _)| is_sunk);

        if let Some((ship_type, is_sunk, coord)) = featured {
            let title = match (shooter_is_local, is_sunk) {
                (true, true) => format!("ENEMY {} SUNK!", ship_type.display_name()),
                (true, false) => format!("ENEMY {} HIT!", ship_type.display_name()),
                (false, true) => format!("YOUR {} SUNK!", ship_type.display_name()),
                (false, false) => format!("YOUR {} HIT!", ship_type.display_name()),
            };
            let subtitle = format!(
                "{} · {} HULL SEGMENTS · {}",
                coord.to_label(),
                ship_type.length(),
                if is_sunk { "VESSEL DESTROYED" } else { "DIRECT ORDNANCE IMPACT" }
            );
            self.active = Some(ShipHitAnnouncement {
                title,
                subtitle,
                ship_type,
                is_sunk,
                remaining_secs: 3.0,
            });
        }
    }
}

/// High-level UI actions emitted by HUD buttons and handled by the main session controller.
#[derive(Message, Debug, Clone, Copy)]
pub enum HudActionEvent {
    SelectShip(ShipType),
    ToggleOrientation,
    DeleteSelectedShip,
    AutoPlaceFleet,
    StartBattle,
    ConfirmEndTurn,
    CycleConsoleColor,
    CycleGameMode,
    CycleAiDifficulty,
    CycleLighting,
    ToggleMute,
    NewMatch,
    HostLan,
    ScanLan,
    CreateWanRoom,
    ScanBluetooth,
}

/// Snapshot of match session state shared between `main.rs` and `hud.rs`.
#[derive(Resource, Debug)]
pub struct HudViewModel {
    pub phase: GamePhase,
    pub local_player: PlayerId,
    pub local_color: PlayerColor,
    pub active_turn: PlayerId,
    pub turn_number: u32,
    pub game_mode: GameMode,
    pub ai_difficulty: AiDifficulty,
    pub is_multiplayer: bool,
    pub pending_pegs: usize,
    pub required_pegs: usize,
    pub can_confirm_turn: bool,
    pub selected_ship: ShipType,
    pub active_orientation: Orientation,
    pub staged_ships: Vec<ShipPlacement>,
    pub winner: Option<PlayerId>,
    pub status_banner: String,
    pub resolving_volley: bool,
}

impl Default for HudViewModel {
    fn default() -> Self {
        Self {
            phase: GamePhase::FleetPlacement,
            local_player: PlayerId::PlayerOne,
            local_color: PlayerColor::Blue,
            active_turn: PlayerId::PlayerOne,
            turn_number: 1,
            game_mode: GameMode::QuickBattle,
            ai_difficulty: AiDifficulty::Medium,
            is_multiplayer: false,
            pending_pegs: 0,
            required_pegs: 2,
            can_confirm_turn: false,
            selected_ship: ShipType::Carrier,
            active_orientation: Orientation::Horizontal,
            staged_ships: Vec::new(),
            winner: None,
            status_banner: "Select a ship piece below and click your lower ocean grid to deploy."
                .to_string(),
            resolving_volley: false,
        }
    }
}

#[derive(Component)]
struct HeaderStatusText;

#[derive(Component)]
struct ConsoleColorBtnText;

#[derive(Component)]
struct GameModeBtnText;

#[derive(Component)]
struct AiDiffBtnText;

#[derive(Component)]
struct LightingBtnText;

#[derive(Component)]
struct MuteBtnText;

#[derive(Component)]
struct NetStatusText;

#[derive(Component)]
struct SetupDockRoot;

#[derive(Component)]
struct BattleDockRoot;

#[derive(Component)]
struct ShipCardVisual(ShipType);

#[derive(Component)]
struct OrientationBtnText;

#[derive(Component)]
struct StartBattleBtnText;

#[derive(Component)]
struct PegCounterText;

#[derive(Component)]
struct ConfirmTurnBtn;

#[derive(Component)]
struct HitOverlayRoot;

#[derive(Component)]
struct HitOverlayTitle;

#[derive(Component)]
struct HitOverlaySubtitle;

pub struct TabletopHudPlugin;

impl Plugin for TabletopHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<HudActionEvent>()
            .init_resource::<ShipHitBannerState>()
            .init_resource::<HudViewModel>()
            .add_systems(Startup, spawn_hud_layout)
            .add_systems(
                Update,
                (
                    sync_hud_top_bar,
                    sync_hud_bottom_dock,
                    tick_ship_hit_banner,
                ),
            );
    }
}

fn spawn_hud_layout(mut commands: Commands) {
    // Full-screen transparent UI overlay root
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::all(Val::Px(14.0)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            // === TOP TACTICAL BAR (16:9 widescreen) ===
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.08, 0.14, 0.88)),
                BorderColor::all(Color::srgba(0.32, 0.48, 0.68, 0.45)),
            ))
            .with_children(|bar| {
                // Brand + Match Status
                bar.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|left| {
                    left.spawn((
                        Text::new("BATTLESHIP: VICTORY AT SEA  v1.0.0-beta"),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.98, 0.82, 0.36)),
                    ));
                    left.spawn((
                        HeaderStatusText,
                        Text::new("FLEET DEPLOYMENT · PLACE ALL 5 WARSHIPS"),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.80, 0.88, 0.96)),
                    ));
                });

                // Quick controls (Console Color, AI Tier, Lighting, Audio, LAN/WAN/BT, New Match)
                bar.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|controls| {
                    spawn_small_btn(
                        controls,
                        "Console: BLUE",
                        HudActionEvent::CycleConsoleColor,
                        Some(ConsoleColorBtnText),
                    );
                    spawn_small_btn(
                        controls,
                        "Mode: Quick (2/rd)",
                        HudActionEvent::CycleGameMode,
                        Some(GameModeBtnText),
                    );
                    spawn_small_btn(
                        controls,
                        "AI: MEDIUM",
                        HudActionEvent::CycleAiDifficulty,
                        Some(AiDiffBtnText),
                    );
                    spawn_small_btn(
                        controls,
                        "Light: Studio Day",
                        HudActionEvent::CycleLighting,
                        Some(LightingBtnText),
                    );
                    spawn_small_btn(
                        controls,
                        "SFX: ON",
                        HudActionEvent::ToggleMute,
                        Some(MuteBtnText),
                    );
                    spawn_small_btn(controls, "Host LAN", HudActionEvent::HostLan, None::<NetStatusText>);
                    spawn_small_btn(controls, "Scan LAN", HudActionEvent::ScanLan, None::<NetStatusText>);
                    spawn_small_btn(controls, "WAN Room", HudActionEvent::CreateWanRoom, None::<NetStatusText>);
                    spawn_small_btn(controls, "BT Scan", HudActionEvent::ScanBluetooth, None::<NetStatusText>);
                    spawn_small_btn(controls, "New Game", HudActionEvent::NewMatch, None::<NetStatusText>);
                });
            });

            // === CENTER 3-SECOND AUTO-FADING SHIP HIT DECLARATION OVERLAY ===
            root.spawn((
                HitOverlayRoot,
                Node {
                    align_self: AlignSelf::Center,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(14.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.16, 0.03, 0.04, 0.92)),
                BorderColor::all(Color::srgba(0.96, 0.34, 0.22, 0.95)),
                Visibility::Hidden,
            ))
            .with_children(|overlay| {
                overlay.spawn((
                    HitOverlayTitle,
                    Text::new("ENEMY CARRIER HIT!"),
                    TextFont {
                        font_size: FontSize::Px(28.0),
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.92, 0.72)),
                ));
                overlay.spawn((
                    HitOverlaySubtitle,
                    Text::new("A1 · DIRECT ORDNANCE IMPACT"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.98, 0.70, 0.62)),
                ));
            });

            // === BOTTOM COMPACT DOCK CONTAINER ===
            root.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|bottom| {
                // Network live status pill line
                bottom.spawn((
                    NetStatusText,
                    Text::new("Offline · Single Player"),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.62, 0.74, 0.88)),
                ));

                // 1. COMPACT FLEET SETUP DOCK
                // Top row: horizontal ship piece preview strip
                // Bottom row: single compact button row (Horiz/Vert (R), Delete, Auto, 0/5 Placed)
                bottom
                    .spawn((
                        SetupDockRoot,
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(6.0),
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.09, 0.16, 0.90)),
                        BorderColor::all(Color::srgba(0.32, 0.50, 0.72, 0.55)),
                    ))
                    .with_children(|dock| {
                        // Top Row: Horizontal selectable ship piece cards
                        dock.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|strip| {
                            for ship in ShipType::ALL {
                                let action = HudActionEvent::SelectShip(ship);
                                strip
                                    .spawn((
                                        ShipCardVisual(ship),
                                        Node {
                                            flex_direction: FlexDirection::Column,
                                            align_items: AlignItems::Center,
                                            row_gap: Val::Px(4.0),
                                            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                            border: UiRect::all(Val::Px(1.5)),
                                            border_radius: BorderRadius::all(Val::Px(8.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.08, 0.14, 0.24, 0.95)),
                                        BorderColor::all(Color::srgba(0.28, 0.42, 0.62, 0.6)),
                                    ))
                                    .observe(
                                        move |mut click: On<PointerClick>,
                                              mut out: MessageWriter<HudActionEvent>| {
                                            if click.button == PointerButton::Primary {
                                                out.write(action);
                                                click.propagate(false);
                                            }
                                        },
                                    )
                                    .with_children(|card| {
                                        // Miniature segmented hull piece preview
                                        card.spawn(Node {
                                            flex_direction: FlexDirection::Row,
                                            column_gap: Val::Px(2.0),
                                            ..default()
                                        })
                                        .with_children(|pips| {
                                            for _ in 0..ship.length() {
                                                pips.spawn((
                                                    Node {
                                                        width: Val::Px(11.0),
                                                        height: Val::Px(6.0),
                                                        border_radius: BorderRadius::all(Val::Px(2.0)),
                                                        ..default()
                                                    },
                                                    BackgroundColor(Color::srgb(0.68, 0.76, 0.86)),
                                                ));
                                            }
                                        });
                                        card.spawn((
                                            Text::new(format!(
                                                "{} ({})",
                                                ship.display_name(),
                                                ship.length()
                                            )),
                                            TextFont {
                                                font_size: FontSize::Px(11.0),
                                                ..default()
                                            },
                                            TextColor(Color::srgb(0.90, 0.94, 0.98)),
                                        ));
                                    });
                            }
                        });

                        // Bottom Row: Single compact action row leaving bottom grid rows I-J completely clear
                        dock.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            spawn_action_btn(
                                row,
                                "HORIZ (R)",
                                HudActionEvent::ToggleOrientation,
                                Color::srgb(0.14, 0.24, 0.38),
                                Some(OrientationBtnText),
                            );
                            spawn_action_btn(
                                row,
                                "DELETE",
                                HudActionEvent::DeleteSelectedShip,
                                Color::srgb(0.36, 0.14, 0.16),
                                None::<OrientationBtnText>,
                            );
                            spawn_action_btn(
                                row,
                                "AUTO FLEET",
                                HudActionEvent::AutoPlaceFleet,
                                Color::srgb(0.14, 0.30, 0.36),
                                None::<OrientationBtnText>,
                            );
                            spawn_action_btn(
                                row,
                                "0/5 PLACED",
                                HudActionEvent::StartBattle,
                                Color::srgb(0.12, 0.44, 0.28),
                                Some(StartBattleBtnText),
                            );
                        });
                    });

                // 2. BATTLE TURN-RESOLUTION DOCK (Pegs Placed 0/2 -> 2/2 + Confirm / End Turn)
                bottom
                    .spawn((
                        BattleDockRoot,
                        Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(14.0),
                            padding: UiRect::axes(Val::Px(16.0), Val::Px(9.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.09, 0.16, 0.92)),
                        BorderColor::all(Color::srgba(0.86, 0.64, 0.20, 0.65)),
                        Visibility::Hidden,
                    ))
                    .with_children(|battle| {
                        battle.spawn((
                            PegCounterText,
                            Text::new("PEGS PLACED: 0 / 2  ·  CLICK RADAR CELLS TO AIM OR UNDO"),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.92, 0.95, 0.99)),
                        ));
                        battle
                            .spawn((
                                ConfirmTurnBtn,
                                Node {
                                    padding: UiRect::axes(Val::Px(18.0), Val::Px(8.0)),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.84, 0.48, 0.10)),
                                BorderColor::all(Color::srgb(1.0, 0.80, 0.38)),
                            ))
                            .observe(
                                |mut click: On<PointerClick>,
                                 mut out: MessageWriter<HudActionEvent>| {
                                    if click.button == PointerButton::Primary {
                                        out.write(HudActionEvent::ConfirmEndTurn);
                                        click.propagate(false);
                                    }
                                },
                            )
                            .with_children(|btn| {
                                btn.spawn((
                                    Text::new("CONFIRM / END TURN"),
                                    TextFont {
                                        font_size: FontSize::Px(13.0),
                                        ..default()
                                    },
                                    TextColor(Color::WHITE),
                                ));
                            });
                    });
            });
        });
}

fn spawn_small_btn<M: Component>(
    parent: &mut ChildSpawnerCommands<'_>,
    label: &str,
    action: HudActionEvent,
    marker: Option<M>,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(9.0), Val::Px(5.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.18, 0.29, 0.95)),
            BorderColor::all(Color::srgba(0.35, 0.50, 0.70, 0.55)),
        ))
        .observe(
            move |mut click: On<PointerClick>, mut out: MessageWriter<HudActionEvent>| {
                if click.button == PointerButton::Primary {
                    out.write(action);
                    click.propagate(false);
                }
            },
        )
        .with_children(|b| {
            let mut text_cmd = b.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(Color::srgb(0.90, 0.95, 1.0)),
            ));
            if let Some(m) = marker {
                text_cmd.insert(m);
            }
        });
}

fn spawn_action_btn<M: Component>(
    parent: &mut ChildSpawnerCommands<'_>,
    label: &str,
    action: HudActionEvent,
    bg: Color,
    marker: Option<M>,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(Color::srgba(0.75, 0.86, 0.98, 0.45)),
        ))
        .observe(
            move |mut click: On<PointerClick>, mut out: MessageWriter<HudActionEvent>| {
                if click.button == PointerButton::Primary {
                    out.write(action);
                    click.propagate(false);
                }
            },
        )
        .with_children(|b| {
            let mut text_cmd = b.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
            if let Some(m) = marker {
                text_cmd.insert(m);
            }
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_hud_top_bar(
    vm: Res<HudViewModel>,
    rig: Res<TabletopCameraRig>,
    audio: Res<NavalAudioBank>,
    net: Res<NetworkBridge>,
    mut header_q: Query<
        &mut Text,
        (
            With<HeaderStatusText>,
            Without<ConsoleColorBtnText>,
            Without<GameModeBtnText>,
            Without<AiDiffBtnText>,
            Without<LightingBtnText>,
            Without<MuteBtnText>,
            Without<NetStatusText>,
        ),
    >,
    mut color_q: Query<
        &mut Text,
        (
            With<ConsoleColorBtnText>,
            Without<HeaderStatusText>,
            Without<GameModeBtnText>,
            Without<AiDiffBtnText>,
            Without<LightingBtnText>,
            Without<MuteBtnText>,
            Without<NetStatusText>,
        ),
    >,
    mut mode_q: Query<
        &mut Text,
        (
            With<GameModeBtnText>,
            Without<HeaderStatusText>,
            Without<ConsoleColorBtnText>,
            Without<AiDiffBtnText>,
            Without<LightingBtnText>,
            Without<MuteBtnText>,
            Without<NetStatusText>,
        ),
    >,
    mut ai_q: Query<
        &mut Text,
        (
            With<AiDiffBtnText>,
            Without<HeaderStatusText>,
            Without<ConsoleColorBtnText>,
            Without<GameModeBtnText>,
            Without<LightingBtnText>,
            Without<MuteBtnText>,
            Without<NetStatusText>,
        ),
    >,
    mut light_q: Query<
        &mut Text,
        (
            With<LightingBtnText>,
            Without<HeaderStatusText>,
            Without<ConsoleColorBtnText>,
            Without<GameModeBtnText>,
            Without<AiDiffBtnText>,
            Without<MuteBtnText>,
            Without<NetStatusText>,
        ),
    >,
    mut mute_q: Query<
        &mut Text,
        (
            With<MuteBtnText>,
            Without<HeaderStatusText>,
            Without<ConsoleColorBtnText>,
            Without<GameModeBtnText>,
            Without<AiDiffBtnText>,
            Without<LightingBtnText>,
            Without<NetStatusText>,
        ),
    >,
    mut net_q: Query<
        &mut Text,
        (
            With<NetStatusText>,
            Without<HeaderStatusText>,
            Without<ConsoleColorBtnText>,
            Without<GameModeBtnText>,
            Without<AiDiffBtnText>,
            Without<LightingBtnText>,
            Without<MuteBtnText>,
        ),
    >,
) {
    if let Ok(mut t) = header_q.single_mut() {
        t.0 = format!("TURN {} · {}", vm.turn_number, vm.status_banner);
    }
    if let Ok(mut t) = color_q.single_mut() {
        t.0 = match vm.local_color {
            PlayerColor::Blue => "Console: BLUE".to_string(),
            PlayerColor::Red => "Console: RED".to_string(),
        };
    }
    if let Ok(mut t) = mode_q.single_mut() {
        t.0 = match vm.game_mode {
            GameMode::LongBattle => "Mode: Long (1/rd)".to_string(),
            GameMode::QuickBattle => "Mode: Quick (2/rd)".to_string(),
        };
    }
    if let Ok(mut t) = ai_q.single_mut() {
        t.0 = format!("AI: {:?}", vm.ai_difficulty);
    }
    if let Ok(mut t) = light_q.single_mut() {
        t.0 = format!("Light: {}", rig.lighting.label());
    }
    if let Ok(mut t) = mute_q.single_mut() {
        t.0 = if audio.muted {
            "SFX: MUTED".to_string()
        } else {
            "SFX: ON".to_string()
        };
    }
    if let Ok(mut t) = net_q.single_mut() {
        let lan_count = net.discovered_lan.len();
        let bt_count = net.discovered_bt.len();
        t.0 = if lan_count > 0 {
            format!("{} · {} LAN host(s) ready", net.status_text, lan_count)
        } else if bt_count > 0 {
            format!("{} · {} BT peer(s)", net.status_text, bt_count)
        } else {
            net.status_text.clone()
        };
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_hud_bottom_dock(
    vm: Res<HudViewModel>,
    mut orient_q: Query<
        &mut Text,
        (
            With<OrientationBtnText>,
            Without<StartBattleBtnText>,
            Without<PegCounterText>,
        ),
    >,
    mut start_q: Query<
        &mut Text,
        (
            With<StartBattleBtnText>,
            Without<OrientationBtnText>,
            Without<PegCounterText>,
        ),
    >,
    mut peg_q: Query<
        &mut Text,
        (
            With<PegCounterText>,
            Without<OrientationBtnText>,
            Without<StartBattleBtnText>,
        ),
    >,
    mut setup_dock_q: Query<&mut Visibility, (With<SetupDockRoot>, Without<BattleDockRoot>)>,
    mut battle_dock_q: Query<&mut Visibility, (With<BattleDockRoot>, Without<SetupDockRoot>)>,
    mut confirm_btn_q: Query<&mut BackgroundColor, (With<ConfirmTurnBtn>, Without<ShipCardVisual>)>,
    mut ship_cards_q: Query<
        (&ShipCardVisual, &mut BorderColor, &mut BackgroundColor),
        Without<ConfirmTurnBtn>,
    >,
) {
    if let Ok(mut vis) = setup_dock_q.single_mut() {
        *vis = if vm.phase == GamePhase::FleetPlacement {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut vis) = battle_dock_q.single_mut() {
        *vis = if vm.phase == GamePhase::InProgress {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if let Ok(mut t) = orient_q.single_mut() {
        t.0 = match vm.active_orientation {
            Orientation::Horizontal => "HORIZ (R)".to_string(),
            Orientation::Vertical => "VERT (R)".to_string(),
        };
    }
    if let Ok(mut t) = start_q.single_mut() {
        let count = vm.staged_ships.len();
        t.0 = if count == TOTAL_FLEET_SHIPS {
            "START BATTLE".to_string()
        } else {
            format!("{count}/{TOTAL_FLEET_SHIPS} PLACED")
        };
    }
    if let Ok(mut t) = peg_q.single_mut() {
        if vm.active_turn == vm.local_player && !vm.resolving_volley {
            t.0 = format!(
                "PEGS PLACED: {} / {}  ·  CLICK RADAR TO AIM OR UNDO",
                vm.pending_pegs, vm.required_pegs
            );
        } else {
            t.0 = "OPPONENT VOLLEY IN PROGRESS · BRACE FOR IMPACT".to_string();
        }
    }
    if let Ok(mut bg) = confirm_btn_q.single_mut() {
        bg.0 = if vm.can_confirm_turn && !vm.resolving_volley {
            Color::srgb(0.90, 0.50, 0.08)
        } else {
            Color::srgba(0.24, 0.28, 0.34, 0.72)
        };
    }

    for (card, mut border, mut bg) in &mut ship_cards_q {
        let is_selected = card.0 == vm.selected_ship;
        let is_placed = vm.staged_ships.iter().any(|s| s.ship_type == card.0);
        *border = BorderColor::all(if is_selected {
            Color::srgb(0.98, 0.78, 0.22)
        } else if is_placed {
            Color::srgb(0.18, 0.78, 0.56)
        } else {
            Color::srgba(0.30, 0.44, 0.62, 0.55)
        });
        bg.0 = if is_selected {
            Color::srgba(0.18, 0.26, 0.38, 0.98)
        } else if is_placed {
            Color::srgba(0.06, 0.22, 0.20, 0.92)
        } else {
            Color::srgba(0.08, 0.14, 0.24, 0.92)
        };
    }
}

fn tick_ship_hit_banner(
    time: Res<Time>,
    mut banner: ResMut<ShipHitBannerState>,
    mut root_q: Query<(&mut Visibility, &mut BackgroundColor), With<HitOverlayRoot>>,
    mut title_q: Query<&mut Text, (With<HitOverlayTitle>, Without<HitOverlaySubtitle>)>,
    mut sub_q: Query<&mut Text, (With<HitOverlaySubtitle>, Without<HitOverlayTitle>)>,
) {
    let Ok((mut vis, mut bg)) = root_q.single_mut() else {
        return;
    };

    if let Some(active) = banner.active.as_mut() {
        active.remaining_secs -= time.delta_secs();
        if active.remaining_secs <= 0.0 {
            banner.active = None;
            *vis = Visibility::Hidden;
            return;
        }
        *vis = Visibility::Visible;
        let alpha = (active.remaining_secs / 0.55).clamp(0.0, 1.0) * 0.92;
        bg.0 = if active.is_sunk {
            Color::srgba(0.32, 0.04, 0.05, alpha)
        } else {
            Color::srgba(0.18, 0.05, 0.06, alpha)
        };
        if let Ok(mut t) = title_q.single_mut() {
            t.0 = active.title.clone();
        }
        if let Ok(mut s) = sub_q.single_mut() {
            s.0 = active.subtitle.clone();
        }
    } else {
        *vis = Visibility::Hidden;
    }
}
