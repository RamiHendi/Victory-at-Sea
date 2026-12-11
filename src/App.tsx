import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  ChevronDown,
  ChevronUp,
  Crosshair,
  HelpCircle,
  Home,
  Monitor,
  Moon,
  Settings,
  Shield,
  Smartphone,
  Sun,
  Sunset,
  Swords,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import {
  APP_VERSION,
  Coord,
  Difficulty,
  GameMode,
  GRID_SIZE,
  MatchState,
  Orientation,
  PlayerColor,
  ShipType,
  ShotResult,
  TurnResolution,
  confirmPlayerTurn,
  createInitialMatch,
  formatCoord,
  generateRandomFleet,
  getRemainingShips,
  getRequiredShotsForTurn,
  getShipCells,
  isFleetReady,
  removeShipPlacement,
  resolveVolley,
  selectAiVolley,
  togglePendingPeg,
  upsertShipPlacement,
} from './game/engine';
import { navalAudio } from './game/audio';
import {
  BattleshipScene3D,
  CameraPreset,
  LightingPreset,
  ViewportAspectMode,
} from './components/BattleshipScene3D';
import { ShipHitOverlay } from './components/ShipHitOverlay';
import { ShipPieceTray } from './components/ShipPieceTray';
import { MultiplayerModal } from './components/MultiplayerModal';

type AppScreen = 'title' | 'battle';

export default function App() {
  const [screen, setScreen] = useState<AppScreen>('title');
  const [difficulty, setDifficulty] = useState<Difficulty>('medium');
  const [gameMode, setGameMode] = useState<GameMode>('quick');
  const [playerColor, setPlayerColor] = useState<PlayerColor>('Blue');
  const [match, setMatch] = useState<MatchState>(() => createInitialMatch('medium', 'Blue', 'quick'));

  // Setup controls (starts with Carrier selected while player grid begins empty)
  const [selectedShip, setSelectedShip] = useState<ShipType | null>('Carrier');
  const [setupOrientation, setSetupOrientation] = useState<Orientation>('horizontal');

  // Camera, Framing & Studio Lighting
  const [cameraPreset, setCameraPreset] = useState<CameraPreset>('battle');
  const [lightingPreset, setLightingPreset] = useState<LightingPreset>('studio');
  const [aspectMode, setAspectMode] = useState<ViewportAspectMode>(() =>
    typeof window !== 'undefined' && window.innerHeight > window.innerWidth
      ? 'mobile_9_16'
      : 'pc_16_9'
  );
  const [dockCollapsed, setDockCollapsed] = useState(false);

  // Audio controls
  const [muted, setMuted] = useState(false);
  const [volume, setVolume] = useState(0.65);

  // Overlays & Modals
  const [showDifficultyPicker, setShowDifficultyPicker] = useState(false);
  const [showMultiplayer, setShowMultiplayer] = useState(false);
  const [showHowToPlay, setShowHowToPlay] = useState(false);
  const [showSettings, setShowSettings] = useState(false);

  // Hover readout & Turn-end animation / 3s hit declaration state
  const [hoverInfo, setHoverInfo] = useState<{ coord: Coord; grid: 'upright' | 'lower' } | null>(
    null
  );
  const [lastBurstEvent, setLastBurstEvent] = useState<{
    id: number;
    resolution: TurnResolution;
  } | null>(null);
  const [hitBanner, setHitBanner] = useState<{
    hits: Extract<ShotResult, { kind: 'Hit' }>[];
    shooter: 'player1' | 'player2';
    visible: boolean;
  }>({ hits: [], shooter: 'player1', visible: false });

  const hitTimerRef = useRef<number | null>(null);
  const aiTimerRefs = useRef<number[]>([]);
  const burstCounterRef = useRef(0);

  const clearScheduledTimers = useCallback(() => {
    if (hitTimerRef.current !== null) {
      window.clearTimeout(hitTimerRef.current);
      hitTimerRef.current = null;
    }
    for (const id of aiTimerRefs.current) {
      window.clearTimeout(id);
    }
    aiTimerRefs.current = [];
  }, []);

  useEffect(() => {
    return () => {
      clearScheduledTimers();
      navalAudio.stopOceanAmbience(0.4);
    };
  }, [clearScheduledTimers]);

  // Trigger 3-second auto-fading Ship Hit Declaration overlay strictly after turn confirmation
  const triggerHitDeclaration = useCallback((resolution: TurnResolution) => {
    const hits = resolution.results.filter(
      (r): r is Extract<ShotResult, { kind: 'Hit' }> => r.kind === 'Hit'
    );
    if (hits.length === 0) return;

    if (hitTimerRef.current !== null) {
      window.clearTimeout(hitTimerRef.current);
    }
    setHitBanner({ hits, shooter: resolution.shooter, visible: true });
    hitTimerRef.current = window.setTimeout(() => {
      setHitBanner((prev) => ({ ...prev, visible: false }));
      hitTimerRef.current = null;
    }, 3000);
  }, []);

  const playResolutionEffects = useCallback(
    (resolution: TurnResolution) => {
      burstCounterRef.current += 1;
      setLastBurstEvent({ id: burstCounterRef.current, resolution });

      resolution.results.forEach((shot, idx) => {
        const stagger = idx * 0.22;
        if (shot.kind === 'Hit') {
          navalAudio.playExplosion(stagger, shot.isSunk);
        } else {
          navalAudio.playSplash(stagger);
        }
      });

      triggerHitDeclaration(resolution);

      if (resolution.winner) {
        navalAudio.stopOceanAmbience(1.8);
        if (resolution.winner === 'player1') {
          window.setTimeout(() => navalAudio.playVictoryFanfare(), 450);
        }
      }
    },
    [triggerHitDeclaration]
  );

  // Start a new match (enters 3D fleet setup)
  const launchSinglePlayer = useCallback(
    (
      selectedDiff: Difficulty,
      selectedColor: PlayerColor = playerColor,
      selectedMode: GameMode = gameMode
    ) => {
      clearScheduledTimers();
      navalAudio.unlock();
      setDifficulty(selectedDiff);
      setPlayerColor(selectedColor);
      setGameMode(selectedMode);
      setMatch(createInitialMatch(selectedDiff, selectedColor, selectedMode));
      setSelectedShip('Carrier');
      setSetupOrientation('horizontal');
      setCameraPreset('fleet');
      setHitBanner({ hits: [], shooter: 'player1', visible: false });
      setShowDifficultyPicker(false);
      setScreen('battle');
    },
    [clearScheduledTimers, playerColor, gameMode]
  );

  // Lock fleet & begin combat round (only enabled once all 5 player ships are placed)
  const handleStartBattle = useCallback(() => {
    if (!isFleetReady(match.playerBoard)) return;
    navalAudio.unlock();
    navalAudio.startOceanAmbience();
    navalAudio.playPegPlace();
    setSelectedShip(null);
    setMatch((prev) => ({ ...prev, phase: 'player_turn' }));
    setCameraPreset('target');
  }, [match.playerBoard]);

  // Fleet setup: place/reposition selected ship on lower grid, or click a placed ship to pick it up
  const handleSetupCellClick = useCallback(
    (coord: Coord) => {
      if (match.phase !== 'setup') return;

      // If no piece is currently selected in hand, clicking an already-placed ship selects it to move
      if (!selectedShip) {
        const clickedShip = match.playerBoard.ships.find((ship) =>
          getShipCells(ship.origin, ship.length, ship.orientation).some(
            (c) => c.row === coord.row && c.col === coord.col
          )
        );
        if (clickedShip) {
          navalAudio.playPegUndo();
          setSelectedShip(clickedShip.type);
          setSetupOrientation(clickedShip.orientation);
        }
        return;
      }

      const updatedShips = upsertShipPlacement(
        match.playerBoard.ships,
        selectedShip,
        coord,
        setupOrientation
      );
      if (!updatedShips) return;

      navalAudio.playPegPlace();
      setMatch((prev) => ({
        ...prev,
        playerBoard: {
          ...prev.playerBoard,
          ships: updatedShips,
        },
      }));
      // Keep the placed ship active so the player can reposition or rotate it live;
      // selecting the next ship piece from the control panel confirms this placement.
    },
    [match.phase, match.playerBoard.ships, selectedShip, setupOrientation]
  );

  const handleRemoveShip = useCallback((shipType: ShipType) => {
    navalAudio.playPegUndo();
    setMatch((prev) => ({
      ...prev,
      playerBoard: {
        ...prev.playerBoard,
        ships: removeShipPlacement(prev.playerBoard.ships, shipType),
      },
    }));
    setSelectedShip(shipType);
  }, []);

  const handleClearFleet = useCallback(() => {
    navalAudio.playPegUndo();
    setMatch((prev) => ({
      ...prev,
      playerBoard: {
        ...prev.playerBoard,
        ships: [],
      },
    }));
    setSelectedShip('Carrier');
  }, []);

  const handleRandomizeFleet = useCallback(() => {
    navalAudio.unlock();
    navalAudio.playPegPlace();
    setMatch((prev) => ({
      ...prev,
      playerBoard: {
        ...prev.playerBoard,
        ships: generateRandomFleet(),
      },
    }));
    setSelectedShip(null);
  }, []);

  // Rotate selected ship live: spins unplaced ghost AND rotates an already-placed selected ship in place
  const handleToggleSetupOrientation = useCallback(() => {
    if (match.phase !== 'setup') return;
    const nextOrient: Orientation = setupOrientation === 'horizontal' ? 'vertical' : 'horizontal';
    setSetupOrientation(nextOrient);
    navalAudio.playPegPlace();

    if (!selectedShip) return;
    const existing = match.playerBoard.ships.find((s) => s.type === selectedShip);
    if (!existing) return;

    // Clamp origin inside the 10x10 grid if rotating near the bottom/right boundary
    const clampedOrigin: Coord = {
      row:
        nextOrient === 'vertical'
          ? Math.min(existing.origin.row, GRID_SIZE - existing.length)
          : existing.origin.row,
      col:
        nextOrient === 'horizontal'
          ? Math.min(existing.origin.col, GRID_SIZE - existing.length)
          : existing.origin.col,
    };

    const rotatedShips = upsertShipPlacement(
      match.playerBoard.ships,
      selectedShip,
      clampedOrigin,
      nextOrient
    );
    if (rotatedShips) {
      setMatch((prev) => ({
        ...prev,
        playerBoard: {
          ...prev.playerBoard,
          ships: rotatedShips,
        },
      }));
    }
  }, [match.phase, match.playerBoard.ships, selectedShip, setupOrientation]);

  // Core 2-shot interactive peg placement & undo (ZERO mid-turn spoilers!)
  const handleTargetCellClick = useCallback((coord: Coord) => {
    setMatch((prev) => {
      const { nextState, action } = togglePendingPeg(prev, coord);
      if (action === 'placed') {
        navalAudio.playPegPlace();
      } else if (action === 'removed') {
        navalAudio.playPegUndo();
      }
      return nextState;
    });
  }, []);

  // Confirm / End Turn -> Resolves player's 2-shot volley; phase-driven useEffect handles AI turn & Turn 2+ transition
  const handleConfirmEndTurn = useCallback(() => {
    const confirmed = confirmPlayerTurn(match);
    if (!confirmed) return;

    const { nextState, resolution } = confirmed;
    setMatch(nextState);
    playResolutionEffects(resolution);
  }, [match, playResolutionEffects]);

  // Automatically drive camera angle from the active game situation
  useEffect(() => {
    if (screen !== 'battle') return;
    if (match.phase === 'setup' || match.phase === 'ai_turn' || match.phase === 'resolving_ai') {
      setCameraPreset('fleet');
    } else if (match.phase === 'player_turn' || match.phase === 'resolving_player') {
      setCameraPreset('target');
    } else if (match.phase === 'game_over') {
      setCameraPreset('battle');
    }
  }, [screen, match.phase]);

  // Deterministic turn-phase state machine (guarantees reliable progression to Turn 2, 3, ... without stale closures)
  useEffect(() => {
    if (screen !== 'battle') return;

    if (match.phase === 'resolving_player') {
      const timer = window.setTimeout(() => {
        setMatch((curr) => {
          if (curr.phase !== 'resolving_player') return curr;
          const aiTargets = selectAiVolley(curr.playerBoard, curr.difficulty, curr.gameMode);
          return {
            ...curr,
            phase: 'ai_turn',
            aiPendingPegs: aiTargets,
          };
        });
      }, 2200);
      return () => window.clearTimeout(timer);
    }

    if (match.phase === 'ai_turn') {
      const timer = window.setTimeout(() => {
        const { updatedBoard, resolution: aiRes } = resolveVolley(
          match.playerBoard,
          match.aiPendingPegs,
          'player2',
          match.turnNumber
        );
        setMatch((curr) => {
          if (curr.phase !== 'ai_turn') return curr;
          return {
            ...curr,
            phase: aiRes.winner ? 'game_over' : 'resolving_ai',
            playerBoard: updatedBoard,
            aiPendingPegs: [],
            winner: aiRes.winner,
            lastResolution: aiRes,
            history: [...curr.history, aiRes],
          };
        });
        playResolutionEffects(aiRes);
      }, 950);
      return () => window.clearTimeout(timer);
    }

    if (match.phase === 'resolving_ai') {
      const timer = window.setTimeout(() => {
        setMatch((curr) =>
          curr.phase === 'resolving_ai'
            ? {
                ...curr,
                phase: 'player_turn',
                turnNumber: curr.turnNumber + 1,
                pendingPegs: [],
              }
            : curr
        );
      }, 2200);
      return () => window.clearTimeout(timer);
    }
  }, [screen, match.phase, match.turnNumber, match.playerBoard, match.aiPendingPegs, playResolutionEffects]);

  // Keyboard shortcuts: R (rotate ship), Enter (confirm turn), H (toggle HUD dock)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        document.activeElement?.tagName === 'INPUT' ||
        document.activeElement?.tagName === 'TEXTAREA'
      ) {
        return;
      }
      if (screen !== 'battle') return;
      if (e.key === 'r' || e.key === 'R') {
        if (match.phase === 'setup') {
          handleToggleSetupOrientation();
        }
      } else if (e.key === 'h' || e.key === 'H') {
        setDockCollapsed((c) => !c);
      } else if (e.key === 'Enter' && match.phase === 'player_turn') {
        const required = getRequiredShotsForTurn(match.aiBoard, match.gameMode);
        if (match.pendingPegs.length === required && required > 0) {
          handleConfirmEndTurn();
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [screen, match, handleConfirmEndTurn, handleToggleSetupOrientation]);

  const toggleMute = () => {
    const next = !muted;
    setMuted(next);
    navalAudio.setMuted(next);
  };

  const cycleLightingPreset = () => {
    setLightingPreset((curr) =>
      curr === 'studio' ? 'dusk' : curr === 'dusk' ? 'golden' : 'studio'
    );
  };

  const handleVolumeChange = (val: number) => {
    setVolume(val);
    navalAudio.setVolume(val);
    if (val > 0 && muted) {
      setMuted(false);
      navalAudio.setMuted(false);
    }
  };

  const handleReturnToMenu = () => {
    clearScheduledTimers();
    navalAudio.stopOceanAmbience(0.9);
    setHitBanner({ hits: [], shooter: 'player1', visible: false });
    setScreen('title');
  };

  const requiredShots = getRequiredShotsForTurn(match.aiBoard, match.gameMode);
  const canConfirmTurn =
    match.phase === 'player_turn' &&
    requiredShots > 0 &&
    match.pendingPegs.length === requiredShots;

  const playerFleetAlive = getRemainingShips(match.playerBoard).length;
  const enemyFleetAlive = getRemainingShips(match.aiBoard).length;

  // Accuracy stats for Game Over modal
  const totalPlayerShots = Object.keys(match.aiBoard.incomingShots).length;
  const totalPlayerHits = Object.values(match.aiBoard.incomingShots).filter((v) => v === 'hit').length;
  const accuracyPct = totalPlayerShots > 0 ? Math.round((totalPlayerHits / totalPlayerShots) * 100) : 0;

  return (
    <div className="w-full h-full relative bg-[#07101c] text-slate-100 overflow-hidden">
      {/* =====================================================================
          TITLE SCREEN
         ===================================================================== */}
      {screen === 'title' && (
        <div className="w-full h-full relative flex items-end md:items-center justify-center md:justify-start overflow-hidden">
          {/* Desktop 16:9 Artwork Backdrop */}
          <img
            src="/assets/artwork/backdrop-desktop.jpg"
            alt="Battleship: Victory at Sea naval fleet backdrop"
            referrerPolicy="no-referrer"
            className="hidden md:block absolute inset-0 w-full h-full object-cover object-[center_38%] select-none pointer-events-none"
          />
          {/* Mobile 9:16 Artwork Backdrop (shifted higher so metallic title sits cleanly above the Command Deck) */}
          <img
            src="/assets/artwork/backdrop-mobile.jpg"
            alt="Battleship: Victory at Sea portrait naval backdrop"
            referrerPolicy="no-referrer"
            className="block md:hidden absolute inset-x-0 -top-[11%] w-full h-[112%] object-cover object-[center_18%] select-none pointer-events-none"
          />

          {/* Subtle contrast vignette keeping battleship, warships & metallic title sharp */}
          <div
            className="absolute inset-0 pointer-events-none hidden md:block"
            style={{
              background:
                'linear-gradient(90deg, rgba(6,13,24,0.58) 0%, rgba(7,15,28,0.34) 30%, rgba(7,15,28,0.08) 48%, rgba(7,15,28,0.12) 100%)',
            }}
          />
          <div
            className="absolute inset-0 pointer-events-none md:hidden"
            style={{
              background:
                'linear-gradient(180deg, rgba(6,13,24,0.04) 0%, rgba(6,13,24,0.06) 34%, rgba(6,13,24,0.42) 56%, rgba(6,13,24,0.62) 100%)',
            }}
          />

          {/* Interactive Riveted Steel Command Dock */}
          <div className="relative z-10 w-[min(350px,86vw)] md:ml-[3.5%] md:w-[min(365px,30vw)] mb-[18vh] sm:mb-[10vh] md:mb-0 naval-panel rounded-xl p-4 md:p-5 flex flex-col gap-2.5 md:gap-3">
            {/* Emblem + Edition Header */}
            <div className="flex items-center gap-3.5 pb-2 border-b border-slate-700/70">
              <img
                src="/assets/artwork/emblem.jpg"
                alt="Battleship Victory at Sea crest"
                referrerPolicy="no-referrer"
                className="w-14 h-14 rounded-full border-2 border-slate-500/80 object-cover shadow-lg shrink-0"
              />
              <div className="min-w-0">
                <h1 className="font-display text-2xl font-extrabold tracking-wider text-white leading-tight truncate">
                  COMMAND DECK
                </h1>
                <p className="text-xs text-slate-300 mt-0.5 font-mono-tabular">
                  {APP_VERSION}
                </p>
              </div>
            </div>

            <button
              type="button"
              onClick={() => setShowDifficultyPicker(true)}
              className="w-full py-3.5 px-4 rounded-lg naval-btn-primary text-amber-200 font-display text-2xl font-extrabold tracking-wider flex items-center justify-between"
            >
              <span>SINGLE PLAYER</span>
              <Swords className="w-5 h-5 text-amber-400" />
            </button>

            <button
              type="button"
              onClick={() => setShowMultiplayer(true)}
              className="w-full py-3 px-4 rounded-lg naval-btn text-slate-100 flex flex-col items-center"
            >
              <span className="font-display text-2xl font-bold tracking-wider leading-none">
                MULTIPLAYER
              </span>
              <span className="text-[11px] tracking-widest text-slate-300 mt-1">
                LAN · WAN · BLUETOOTH
              </span>
            </button>

            <button
              type="button"
              onClick={() => setShowHowToPlay(true)}
              className="w-full py-2.5 px-4 rounded-lg naval-btn text-slate-100 font-display text-xl font-bold tracking-wider flex items-center justify-center gap-2"
            >
              <HelpCircle className="w-4 h-4 text-slate-300" />
              <span>HOW TO PLAY</span>
            </button>

            <button
              type="button"
              onClick={() => setShowSettings(true)}
              className="w-full py-2.5 px-4 rounded-lg naval-btn text-slate-200 font-display text-xl font-bold tracking-wider flex items-center justify-center gap-2"
            >
              <Settings className="w-4 h-4 text-slate-300" />
              <span>SETTINGS</span>
            </button>
          </div>

          {/* Subtle bottom-right version stamp */}
          <div className="hidden md:flex items-center gap-3 absolute bottom-5 right-6 z-10 text-xs text-slate-300 bg-[#07101c]/80 px-3.5 py-2 rounded-lg border border-slate-700/60">
            <span className="font-mono-tabular text-amber-300">v{APP_VERSION}</span>
            <span aria-hidden="true">·</span>
            <span>PC 16:9 & Android 9:16 Ready</span>
          </div>
        </div>
      )}

      {/* =====================================================================
          3D TABLETOP BATTLE ARENA
         ===================================================================== */}
      {screen === 'battle' && (
        <div className="w-full h-full relative flex items-center justify-center bg-[#050c16]">
          {/* Viewport Container: Full edge-to-edge on phones, or centered 9:16 preview on desktop */}
          <div
            className={
              aspectMode === 'mobile_9_16'
                ? 'relative w-full h-full md:w-auto md:h-[min(94vh,860px)] md:aspect-[9/16] md:max-w-[96vw] md:rounded-2xl md:border-2 md:border-slate-600/80 md:shadow-2xl overflow-hidden bg-[#071322]'
                : 'relative w-full h-full overflow-hidden bg-[#071322]'
            }
          >
            <BattleshipScene3D
              key={match.playerBoard.color}
              match={match}
              cameraPreset={cameraPreset}
              aspectMode={aspectMode}
              lightingPreset={lightingPreset}
              selectedShipForSetup={match.phase === 'setup' ? selectedShip : null}
              setupOrientation={setupOrientation}
              lastBurstEvent={lastBurstEvent}
              onClickTargetCell={handleTargetCellClick}
              onClickSetupCell={handleSetupCellClick}
              onRotateSetupShip={handleToggleSetupOrientation}
              onHoverCoordChange={(coord, grid) =>
                setHoverInfo(coord && grid ? { coord, grid } : null)
              }
            />

            {/* Minimal Top HUD Bar (solid rgba, zero backdrop-blur over WebGL) */}
            <header className="absolute top-[max(0.75rem,env(safe-area-inset-top))] inset-x-3 z-20 flex items-center justify-between gap-2 sm:gap-3 px-3 sm:px-4 py-2 sm:py-2.5 rounded-xl bg-[#091423]/92 border border-slate-700/70">
              {/* Left: Crest & Turn Phase */}
              <div className="flex items-center gap-3 min-w-0">
                <img
                  src="/assets/artwork/emblem.jpg"
                  alt="Logo"
                  referrerPolicy="no-referrer"
                  className="w-8 h-8 rounded-full border border-slate-500/80 object-cover shrink-0"
                />
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-display text-lg font-bold tracking-wide text-white whitespace-nowrap">
                      {match.phase === 'setup' && `Deploy ${match.playerBoard.color} Fleet`}
                      {match.phase === 'player_turn' &&
                        `Your Turn · Place ${requiredShots} ${requiredShots === 1 ? 'Peg' : 'Pegs'}`}
                      {match.phase === 'resolving_player' && 'Volley Resolved'}
                      {(match.phase === 'ai_turn' || match.phase === 'resolving_ai') &&
                        `${match.aiBoard.color} Console Firing...`}
                      {match.phase === 'game_over' &&
                        (match.winner === 'player1' ? 'Victory at Sea' : 'Fleet Defeated')}
                    </span>
                    {hoverInfo && (
                      <span className="font-mono-tabular text-xs text-amber-300 whitespace-nowrap">
                        · {formatCoord(hoverInfo.coord)}
                      </span>
                    )}
                  </div>
                  <div className="text-xs text-slate-400 font-mono-tabular flex items-center gap-2 whitespace-nowrap">
                    <span>Turn {match.turnNumber}</span>
                    <span aria-hidden="true">·</span>
                    <span className="text-amber-300">
                      {match.gameMode === 'long' ? 'Long (1/rd)' : 'Quick (2/rd)'}
                    </span>
                    <span aria-hidden="true">·</span>
                    <span className={match.playerBoard.color === 'Blue' ? 'text-blue-300' : 'text-red-300'}>
                      You ({match.playerBoard.color}) {playerFleetAlive}/5
                    </span>
                    <span aria-hidden="true">·</span>
                    <span className={match.aiBoard.color === 'Red' ? 'text-red-300' : 'text-blue-300'}>
                      Enemy ({match.aiBoard.color}) {enemyFleetAlive}/5
                    </span>
                    <span className="hidden sm:inline" aria-hidden="true">
                      ·
                    </span>
                    <span className="hidden sm:inline capitalize">{match.difficulty} AI</span>
                  </div>
                </div>
              </div>

              {/* Right: Essential Utility Controls */}
              <div className="flex items-center gap-1.5 shrink-0">
                <button
                  type="button"
                  onClick={cycleLightingPreset}
                  className="px-2.5 py-2 rounded-lg bg-slate-900/90 hover:bg-slate-800 border border-slate-700/80 text-slate-200 text-xs font-semibold flex items-center gap-1.5 transition-colors whitespace-nowrap"
                  title="Switch 3D studio lighting (Studio Daylight / Naval Dusk / Golden Sunset)"
                  aria-label="Switch 3D lighting preset"
                >
                  {lightingPreset === 'studio' && <Sun className="w-4 h-4 text-amber-300" />}
                  {lightingPreset === 'dusk' && <Moon className="w-4 h-4 text-sky-300" />}
                  {lightingPreset === 'golden' && <Sunset className="w-4 h-4 text-orange-300" />}
                  <span className="hidden sm:inline">
                    {lightingPreset === 'studio'
                      ? 'Studio'
                      : lightingPreset === 'dusk'
                        ? 'Dusk'
                        : 'Sunset'}
                  </span>
                </button>
                <button
                  type="button"
                  onClick={toggleMute}
                  className="p-2 rounded-lg bg-slate-900/90 hover:bg-slate-800 border border-slate-700/80 text-slate-200 transition-colors"
                  title={muted ? 'Unmute Ocean & SFX' : 'Mute Ocean & SFX'}
                  aria-label={muted ? 'Unmute audio' : 'Mute audio'}
                >
                  {muted ? <VolumeX className="w-4 h-4 text-red-400" /> : <Volume2 className="w-4 h-4 text-amber-300" />}
                </button>
                <button
                  type="button"
                  onClick={handleReturnToMenu}
                  className="p-2 rounded-lg bg-slate-900/90 hover:bg-slate-800 border border-slate-700/80 text-slate-300 hover:text-white transition-colors"
                  title="Return to Main Menu"
                  aria-label="Return to Main Menu"
                >
                  <Home className="w-4 h-4" />
                </button>
              </div>
            </header>

            {/* 3-Second Auto-Fading Ship Hit Declaration Overlay */}
            <ShipHitOverlay
              hits={hitBanner.hits}
              shooter={hitBanner.shooter}
              visible={hitBanner.visible}
            />

            {/* Collapsible Unified Bottom Control Dock (Ultra-slim single row leaving rows I–J completely clear) */}
            <div className="absolute bottom-[max(0.5rem,env(safe-area-inset-bottom))] left-1/2 -translate-x-1/2 z-20 w-[min(980px,calc(100%-1rem))] flex flex-col items-center pointer-events-none">
              {/* Collapse / Expand Handle */}
              <button
                type="button"
                onClick={() => setDockCollapsed((c) => !c)}
                className="pointer-events-auto mb-1 px-2.5 py-0.5 rounded-md bg-[#091423]/95 border border-slate-700/80 text-[10px] font-medium text-slate-300 hover:text-white flex items-center gap-1 transition-colors"
              >
                {dockCollapsed ? (
                  <>
                    <ChevronUp className="w-3 h-3" />
                    <span>Show Controls (H)</span>
                  </>
                ) : (
                  <>
                    <ChevronDown className="w-3 h-3" />
                    <span>Hide (H)</span>
                  </>
                )}
              </button>

              {!dockCollapsed && (
                <div className="pointer-events-auto w-full rounded-xl bg-[#091423]/95 border border-slate-700/80 px-2.5 py-1.5 shadow-2xl">
                  {match.phase === 'setup' ? (
                    /* Visual Warship Piece Picker & Fleet Deployment Tray */
                    <ShipPieceTray
                      placedShips={match.playerBoard.ships}
                      playerColor={match.playerBoard.color}
                      selectedShip={selectedShip}
                      orientation={setupOrientation}
                      onSelectShip={(shipType) => {
                        if (shipType !== selectedShip) {
                          navalAudio.playPegPlace();
                        }
                        setSelectedShip(shipType);
                        const existing = match.playerBoard.ships.find((s) => s.type === shipType);
                        if (existing) {
                          setSetupOrientation(existing.orientation);
                        }
                      }}
                      onRemoveShip={handleRemoveShip}
                      onToggleOrientation={handleToggleSetupOrientation}
                      onClearFleet={handleClearFleet}
                      onRandomizeFleet={handleRandomizeFleet}
                      onStartBattle={handleStartBattle}
                    />
                  ) : (
                    /* Combat 2-Shot Peg Placement, Undo & Confirm / End Turn Dock */
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      {/* Left: Pending Ghosty-Grey Peg Counter & Undo Chips */}
                      <div className="flex items-center gap-3 flex-wrap">
                        <div className="flex flex-col">
                          <span className="text-xs text-slate-400">
                            Click upright grid to place or undo ghosty-grey pegs
                          </span>
                          <div className="flex items-center gap-2 mt-0.5">
                            <span className="font-mono-tabular text-sm font-bold text-white">
                              Pegs Placed: {match.pendingPegs.length}/{requiredShots}
                            </span>
                            {match.pendingPegs.map((coord) => (
                              <button
                                key={formatCoord(coord)}
                                type="button"
                                onClick={() => handleTargetCellClick(coord)}
                                title="Click to undo this pending peg"
                                className="px-2 py-0.5 rounded bg-slate-700/80 hover:bg-slate-600 border border-slate-400/60 font-mono-tabular text-xs text-slate-100 flex items-center gap-1"
                              >
                                <span>{formatCoord(coord)}</span>
                                <X className="w-3 h-3 text-slate-300" />
                              </button>
                            ))}
                          </div>
                        </div>
                      </div>

                      {/* Center/Right: Camera Framing + Confirm / End Turn */}
                      <div className="flex items-center gap-2 ml-auto flex-wrap">
                        <div className="flex items-center gap-1 p-1 rounded-lg bg-slate-950 border border-slate-800">
                          <button
                            type="button"
                            onClick={() => setCameraPreset('battle')}
                            className={`px-2.5 py-1 rounded text-xs font-medium transition-colors whitespace-nowrap ${
                              cameraPreset === 'battle'
                                ? 'bg-slate-800 text-white'
                                : 'text-slate-400 hover:text-white'
                            }`}
                          >
                            Both Grids
                          </button>
                          <button
                            type="button"
                            onClick={() => setCameraPreset('target')}
                            className={`px-2.5 py-1 rounded text-xs font-medium flex items-center gap-1 transition-colors whitespace-nowrap ${
                              cameraPreset === 'target'
                                ? 'bg-slate-800 text-white'
                                : 'text-slate-400 hover:text-white'
                            }`}
                          >
                            <Crosshair className="w-3 h-3" />
                            <span>Radar</span>
                          </button>
                          <button
                            type="button"
                            onClick={() => setCameraPreset('fleet')}
                            className={`px-2.5 py-1 rounded text-xs font-medium flex items-center gap-1 transition-colors whitespace-nowrap ${
                              cameraPreset === 'fleet'
                                ? 'bg-slate-800 text-white'
                                : 'text-slate-400 hover:text-white'
                            }`}
                          >
                            <Shield className="w-3 h-3" />
                            <span>Fleet</span>
                          </button>
                        </div>

                        {/* 16:9 PC vs 9:16 Android Portrait Camera Framing Switcher (desktop preview only) */}
                        <button
                          type="button"
                          onClick={() =>
                            setAspectMode((m) =>
                              m === 'pc_16_9' ? 'mobile_9_16' : 'pc_16_9'
                            )
                          }
                          className="hidden md:flex px-2.5 py-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-700 text-xs font-medium text-slate-200 items-center gap-1.5 whitespace-nowrap"
                          title="Switch between 16:9 PC Landscape and 9:16 Android Portrait camera framing"
                        >
                          {aspectMode === 'pc_16_9' ? (
                            <>
                              <Monitor className="w-3.5 h-3.5 text-blue-300" />
                              <span>16:9 PC</span>
                            </>
                          ) : (
                            <>
                              <Smartphone className="w-3.5 h-3.5 text-amber-300" />
                              <span>9:16 Mobile</span>
                            </>
                          )}
                        </button>

                        {/* Prominent Confirm / End Turn CTA */}
                        <button
                          type="button"
                          disabled={!canConfirmTurn}
                          onClick={handleConfirmEndTurn}
                          className={`px-5 py-2 rounded-lg font-display text-xl font-extrabold tracking-wider whitespace-nowrap transition-all ${
                            canConfirmTurn
                              ? 'naval-btn-primary text-amber-200 cursor-pointer'
                              : 'bg-slate-900 border-2 border-slate-700 text-slate-500 cursor-not-allowed'
                          }`}
                        >
                          CONFIRM / END TURN
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* Game Over Summary Modal */}
            {match.phase === 'game_over' && (
              <div className="absolute inset-0 z-30 bg-black/70 flex items-center justify-center p-4">
                <div className="naval-panel rounded-xl max-w-md w-full p-6 text-center space-y-4">
                  <img
                    src="/assets/artwork/emblem.jpg"
                    alt="Victory at Sea Emblem"
                    referrerPolicy="no-referrer"
                    className="w-16 h-16 rounded-full mx-auto border-2 border-amber-400/80 object-cover"
                  />
                  <div>
                    <h2
                      className={`font-display text-4xl font-extrabold tracking-wider ${
                        match.winner === 'player1' ? 'text-amber-300' : 'text-red-400'
                      }`}
                    >
                      {match.winner === 'player1' ? 'VICTORY AT SEA' : 'FLEET DEFEATED'}
                    </h2>
                    <p className="text-sm text-slate-300 mt-1">
                      {match.winner === 'player1'
                        ? `All 5 enemy ${match.aiBoard.color} warships have been sunk.`
                        : `The ${match.aiBoard.color} fleet overwhelmed your ${match.playerBoard.color} console.`}
                    </p>
                  </div>

                  <div className="grid grid-cols-3 gap-2 py-3 border-y border-slate-800 font-mono-tabular">
                    <div>
                      <p className="text-xs text-slate-400">Turns</p>
                      <p className="text-xl font-bold text-white">{match.turnNumber}</p>
                    </div>
                    <div>
                      <p className="text-xs text-slate-400">Accuracy</p>
                      <p className="text-xl font-bold text-amber-300">{accuracyPct}%</p>
                    </div>
                    <div>
                      <p className="text-xs text-slate-400">{match.playerBoard.color} Left</p>
                      <p
                        className={`text-xl font-bold ${
                          match.playerBoard.color === 'Blue' ? 'text-blue-300' : 'text-red-300'
                        }`}
                      >
                        {playerFleetAlive}/5
                      </p>
                    </div>
                  </div>

                  <div className="flex items-center justify-center gap-3 pt-1">
                    <button
                      type="button"
                      onClick={() => launchSinglePlayer(difficulty, playerColor, gameMode)}
                      className="px-5 py-2.5 rounded-lg naval-btn-primary font-display text-xl font-bold tracking-wider text-amber-200"
                    >
                      PLAY AGAIN
                    </button>
                    <button
                      type="button"
                      onClick={handleReturnToMenu}
                      className="px-5 py-2.5 rounded-lg naval-btn font-display text-xl font-bold tracking-wider text-slate-100"
                    >
                      MAIN MENU
                    </button>
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* =====================================================================
          MODALS & DRAWERS
         ===================================================================== */}

      {/* Single-Player Battle Setup & AI Difficulty Modal */}
      {showDifficultyPicker && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="naval-panel rounded-xl max-w-md w-full p-5 space-y-4">
            <div className="flex items-center justify-between border-b border-slate-700/70 pb-3">
              <div>
                <h2 className="font-display text-2xl font-bold tracking-wide text-white leading-none">
                  Battle Setup &amp; Difficulty
                </h2>
                <p className="text-xs text-slate-400 mt-1">
                  {gameMode === 'long'
                    ? 'Long Battle: 1 shot per round, resolved at turn end'
                    : 'Quick Battle: 2 shots per round, resolved at turn end'}
                </p>
              </div>
              <button
                onClick={() => setShowDifficultyPicker(false)}
                className="p-1.5 text-slate-400 hover:text-white rounded-lg hover:bg-slate-800"
                aria-label="Close difficulty selector"
              >
                <X className="w-5 h-5" />
              </button>
            </div>

            {/* Game Mode Selector: Long Battle (1 shot/round) vs Quick Battle (2 shots/round) */}
            <div className="space-y-1.5">
              <span className="text-xs font-medium text-slate-300 block">
                Battle Mode
              </span>
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => setGameMode('long')}
                  className={`py-2 px-3 rounded-lg text-left border transition-colors ${
                    gameMode === 'long'
                      ? 'bg-amber-500/25 border-amber-400 text-amber-100'
                      : 'bg-slate-900 border-slate-700 text-slate-300 hover:text-white'
                  }`}
                >
                  <p className="text-xs font-bold leading-tight">1. Long Battle</p>
                  <p className="text-[11px] text-slate-300 mt-0.5">1 shot per round</p>
                </button>
                <button
                  type="button"
                  onClick={() => setGameMode('quick')}
                  className={`py-2 px-3 rounded-lg text-left border transition-colors ${
                    gameMode === 'quick'
                      ? 'bg-amber-500/25 border-amber-400 text-amber-100'
                      : 'bg-slate-900 border-slate-700 text-slate-300 hover:text-white'
                  }`}
                >
                  <p className="text-xs font-bold leading-tight">2. Quick Battle</p>
                  <p className="text-[11px] text-slate-300 mt-0.5">2 shots per round</p>
                </button>
              </div>
            </div>

            {/* Choose Console Color (Blue sees only Blue console; Red sees only Red console) */}
            <div className="space-y-1.5">
              <span className="text-xs font-medium text-slate-300 block">
                Your Tabletop Console
              </span>
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => setPlayerColor('Blue')}
                  className={`py-2 px-3 rounded-lg text-xs font-semibold border transition-colors ${
                    playerColor === 'Blue'
                      ? 'bg-blue-600/35 border-blue-400 text-blue-100'
                      : 'bg-slate-900 border-slate-700 text-slate-300 hover:text-white'
                  }`}
                >
                  Blue Console (Player 1)
                </button>
                <button
                  type="button"
                  onClick={() => setPlayerColor('Red')}
                  className={`py-2 px-3 rounded-lg text-xs font-semibold border transition-colors ${
                    playerColor === 'Red'
                      ? 'bg-red-600/35 border-red-400 text-red-100'
                      : 'bg-slate-900 border-slate-700 text-slate-300 hover:text-white'
                  }`}
                >
                  Red Console (Player 2)
                </button>
              </div>
            </div>

            <div className="space-y-2.5">
              {(
                [
                  {
                    id: 'easy',
                    title: 'Easy · Cadet',
                    desc:
                      gameMode === 'long'
                        ? 'Uniform random single shots across unshot ocean squares.'
                        : 'Uniform random 2-shot volleys across unshot ocean squares.',
                  },
                  {
                    id: 'medium',
                    title: 'Medium · Commander',
                    desc: 'Hunt & Target strategy: parity grid sweeps + orthogonal hit lock-on.',
                  },
                  {
                    id: 'hard',
                    title: 'Hard · Fleet Admiral',
                    desc: 'Probability Density Heatmap weighted across all remaining ship hulls.',
                  },
                ] as const
              ).map((tier) => (
                <button
                  key={tier.id}
                  type="button"
                  onClick={() => launchSinglePlayer(tier.id, playerColor, gameMode)}
                  className="w-full text-left p-3.5 rounded-lg bg-[#0d1b2f] hover:bg-[#142742] border border-slate-700 hover:border-amber-400/80 transition-colors"
                >
                  <p className="font-display text-xl font-bold tracking-wide text-amber-200">
                    {tier.title}
                  </p>
                  <p className="text-xs text-slate-300 mt-0.5">{tier.desc}</p>
                </button>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* How To Play Modal */}
      {showHowToPlay && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="naval-panel rounded-xl max-w-lg w-full p-5 space-y-4">
            <div className="flex items-center justify-between border-b border-slate-700/70 pb-3">
              <h2 className="font-display text-2xl font-bold tracking-wide text-white">
                How to Play · Tabletop Rules
              </h2>
              <button
                onClick={() => setShowHowToPlay(false)}
                className="p-1.5 text-slate-400 hover:text-white rounded-lg hover:bg-slate-800"
                aria-label="Close How to Play"
              >
                <X className="w-5 h-5" />
              </button>
            </div>
            <div className="space-y-3 text-sm text-slate-200 leading-relaxed">
              <p>
                <strong className="text-blue-300">1. Deploy Your Fleet:</strong> Select each of your
                5 classic plastic warships (Carrier 5, Battleship 4, Cruiser 3, Submarine 3,
                Destroyer 2) from the tray and place them on your lower 10×10 ocean grid. Rotate
                live with <kbd className="px-1.5 py-0.5 bg-slate-800 rounded text-xs font-mono-tabular">R</kbd> or right-click, and pick the next ship to confirm.
              </p>
              <p>
                <strong className="text-slate-100">2. Place &amp; Undo Ghosty-Grey Pegs:</strong>{' '}
                Click empty cells on your upright tracking grid to insert translucent ghosty-grey
                pending pegs (<span className="font-mono-tabular text-amber-300">1/1</span> in{' '}
                <strong>Long Battle</strong> or{' '}
                <span className="font-mono-tabular text-amber-300">0/2 → 2/2</span> in{' '}
                <strong>Quick Battle</strong>). Click a pending peg again to undo and move it—no
                results are revealed yet.
              </p>
              <p>
                <strong className="text-amber-300">3. Confirm / End Turn:</strong> Press{' '}
                <strong>Confirm / End Turn</strong> to fire your round. Pending pegs resolve into
                solid <strong className="text-red-400">Red (Hit)</strong> or solid{' '}
                <strong className="text-white">White (Miss)</strong> pegs with bomb water splash or
                naval explosion effects and a 3-second Ship Hit Declaration banner.
              </p>
            </div>
            <div className="flex justify-end pt-2">
              <button
                type="button"
                onClick={() => setShowHowToPlay(false)}
                className="px-5 py-2 rounded-lg naval-btn-primary text-sm font-semibold text-amber-100"
              >
                Understood
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Settings Modal */}
      {showSettings && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="naval-panel rounded-xl max-w-md w-full p-5 space-y-5">
            <div className="flex items-center justify-between border-b border-slate-700/70 pb-3">
              <h2 className="font-display text-2xl font-bold tracking-wide text-white">
                Audio & Framing Settings
              </h2>
              <button
                onClick={() => setShowSettings(false)}
                className="p-1.5 text-slate-400 hover:text-white rounded-lg hover:bg-slate-800"
                aria-label="Close Settings"
              >
                <X className="w-5 h-5" />
              </button>
            </div>

            <div className="space-y-4">
              <div className="space-y-1.5">
                <div className="flex items-center justify-between text-sm">
                  <span className="text-slate-200">Master Volume (Ocean & SFX)</span>
                  <span className="font-mono-tabular text-amber-300">
                    {muted ? 'Muted' : `${Math.round(volume * 100)}%`}
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={muted ? 0 : volume}
                  onChange={(e) => handleVolumeChange(Number(e.target.value))}
                  className="w-full accent-amber-400"
                />
              </div>

              <div className="flex items-center justify-between">
                <span className="text-sm text-slate-200">Mute All Audio</span>
                <button
                  type="button"
                  onClick={toggleMute}
                  className={`px-3 py-1.5 rounded-md text-xs font-semibold border ${
                    muted
                      ? 'bg-red-950/70 border-red-500 text-red-200'
                      : 'bg-slate-800 border-slate-600 text-slate-200'
                  }`}
                >
                  {muted ? 'Muted' : 'Active'}
                </button>
              </div>

              <div className="space-y-2 pt-2 border-t border-slate-800">
                <span className="text-sm text-slate-200 block">
                  3D Studio Lighting &amp; Atmosphere
                </span>
                <div className="grid grid-cols-3 gap-2">
                  {(
                    [
                      { id: 'studio', label: 'Studio Day', icon: Sun },
                      { id: 'dusk', label: 'Naval Dusk', icon: Moon },
                      { id: 'golden', label: 'Golden Hour', icon: Sunset },
                    ] as const
                  ).map(({ id, label, icon: Icon }) => (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setLightingPreset(id)}
                      className={`py-2 px-2 rounded-lg text-xs font-semibold border flex items-center justify-center gap-1.5 ${
                        lightingPreset === id
                          ? 'bg-amber-500/20 border-amber-400 text-amber-200'
                          : 'bg-slate-900 border-slate-700 text-slate-300'
                      }`}
                    >
                      <Icon className="w-3.5 h-3.5" />
                      <span>{label}</span>
                    </button>
                  ))}
                </div>
              </div>

              <div className="space-y-2 pt-2 border-t border-slate-800">
                <span className="text-sm text-slate-200 block">
                  3D Camera Framing Target
                </span>
                <div className="grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    onClick={() => setAspectMode('pc_16_9')}
                    className={`py-2 px-3 rounded-lg text-xs font-semibold border flex items-center justify-center gap-1.5 ${
                      aspectMode === 'pc_16_9'
                        ? 'bg-amber-500/20 border-amber-400 text-amber-200'
                        : 'bg-slate-900 border-slate-700 text-slate-300'
                    }`}
                  >
                    <Monitor className="w-4 h-4" />
                    <span>16:9 PC Landscape</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => setAspectMode('mobile_9_16')}
                    className={`py-2 px-3 rounded-lg text-xs font-semibold border flex items-center justify-center gap-1.5 ${
                      aspectMode === 'mobile_9_16'
                        ? 'bg-amber-500/20 border-amber-400 text-amber-200'
                        : 'bg-slate-900 border-slate-700 text-slate-300'
                    }`}
                  >
                    <Smartphone className="w-4 h-4" />
                    <span>9:16 Android Portrait</span>
                  </button>
                </div>
              </div>
            </div>

            <div className="flex justify-end pt-2">
              <button
                type="button"
                onClick={() => setShowSettings(false)}
                className="px-5 py-2 rounded-lg naval-btn-primary text-sm font-semibold text-amber-100"
              >
                Done
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Multiplayer Lobby Preview Modal */}
      <MultiplayerModal
        open={showMultiplayer}
        onClose={() => setShowMultiplayer(false)}
        onStartLocalPractice={() => launchSinglePlayer('medium', playerColor, gameMode)}
      />
    </div>
  );
}
