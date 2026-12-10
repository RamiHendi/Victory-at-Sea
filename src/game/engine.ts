/**
 * Core Battleship: Victory at Sea game engine (TypeScript mirror of crates/game-core).
 * Enforces:
 * - Red/Blue console assignment (Player 1 = Blue, Opponent/AI = Red)
 * - 10x10 fleet placement validation for 5 classic warships
 * - Interactive 2-shot pending peg placement & undo (togglePendingPeg) with ZERO mid-turn spoilers
 * - Delayed TurnResolution emitted ONLY upon confirmTurn()
 * - 3-Tier AI: Easy (Random), Medium (Hunt & Target), Hard (Probability Density Heatmap)
 */

export const APP_VERSION = '1.0.0-beta';
export const GRID_SIZE = 10;
export const SHOTS_PER_TURN = 2;

export type PlayerId = 'player1' | 'player2';
export type PlayerColor = 'Blue' | 'Red';
export type Orientation = 'horizontal' | 'vertical';
export type Difficulty = 'easy' | 'medium' | 'hard';
export type GameMode = 'long' | 'quick';
export type GamePhase = 'setup' | 'player_turn' | 'resolving_player' | 'ai_turn' | 'resolving_ai' | 'game_over';

export function getShotsPerTurnForMode(mode: GameMode): number {
  return mode === 'long' ? 1 : 2;
}

export type ShipType = 'Carrier' | 'Battleship' | 'Cruiser' | 'Submarine' | 'Destroyer';

export interface ShipSpec {
  type: ShipType;
  length: number;
  code: string;
}

export const FLEET_SPECS: readonly ShipSpec[] = [
  { type: 'Carrier', length: 5, code: 'CVN-5' },
  { type: 'Battleship', length: 4, code: 'BB-4' },
  { type: 'Cruiser', length: 3, code: 'CA-3' },
  { type: 'Submarine', length: 3, code: 'SSN-3' },
  { type: 'Destroyer', length: 2, code: 'DDG-2' },
] as const;

export interface Coord {
  row: number; // 0..9 (A..J)
  col: number; // 0..9 (1..10)
}

export interface PlacedShip {
  type: ShipType;
  length: number;
  origin: Coord;
  orientation: Orientation;
  hits: number;
}

export type PegState = 'empty' | 'pending' | 'miss' | 'hit';

export type ShotResult =
  | { kind: 'Hit'; coord: Coord; shipType: ShipType; isSunk: boolean }
  | { kind: 'Miss'; coord: Coord };

export interface TurnResolution {
  shooter: PlayerId;
  turnNumber: number;
  results: ShotResult[];
  winner: PlayerId | null;
}

export interface BoardState {
  owner: PlayerId;
  color: PlayerColor;
  ships: PlacedShip[];
  /** Shots received on this board (indexed by coordKey) */
  incomingShots: Record<string, 'hit' | 'miss'>;
}

export interface MatchState {
  phase: GamePhase;
  turnNumber: number;
  difficulty: Difficulty;
  gameMode: GameMode;
  playerBoard: BoardState;
  aiBoard: BoardState;
  /** Up to 1 (Long Battle) or 2 (Quick Battle) translucent ghosty-grey pegs on upright tracking grid */
  pendingPegs: Coord[];
  /** Pending AI ghost targets shown briefly before AI volley resolves */
  aiPendingPegs: Coord[];
  winner: PlayerId | null;
  lastResolution: TurnResolution | null;
  history: TurnResolution[];
}

export const ROW_LABELS = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'] as const;

export function coordKey(c: Coord): string {
  return `${c.row},${c.col}`;
}

export function formatCoord(c: Coord): string {
  return `${ROW_LABELS[c.row]}${c.col + 1}`;
}

export function isValidCoord(c: Coord): boolean {
  return c.row >= 0 && c.row < GRID_SIZE && c.col >= 0 && c.col < GRID_SIZE;
}

export function getShipCells(origin: Coord, length: number, orientation: Orientation): Coord[] {
  const cells: Coord[] = [];
  for (let i = 0; i < length; i++) {
    cells.push({
      row: orientation === 'vertical' ? origin.row + i : origin.row,
      col: orientation === 'horizontal' ? origin.col + i : origin.col,
    });
  }
  return cells;
}

export function canPlaceShip(
  existingShips: PlacedShip[],
  shipType: ShipType,
  origin: Coord,
  orientation: Orientation
): boolean {
  const spec = FLEET_SPECS.find((s) => s.type === shipType);
  if (!spec) return false;

  const cells = getShipCells(origin, spec.length, orientation);
  if (!cells.every(isValidCoord)) return false;

  const occupied = new Set<string>();
  for (const ship of existingShips) {
    if (ship.type === shipType) continue;
    for (const c of getShipCells(ship.origin, ship.length, ship.orientation)) {
      occupied.add(coordKey(c));
    }
  }

  return cells.every((c) => !occupied.has(coordKey(c)));
}

export function isFleetReady(board: BoardState): boolean {
  return board.ships.length === FLEET_SPECS.length;
}

export function upsertShipPlacement(
  existingShips: PlacedShip[],
  shipType: ShipType,
  origin: Coord,
  orientation: Orientation
): PlacedShip[] | null {
  const spec = FLEET_SPECS.find((s) => s.type === shipType);
  if (!spec || !canPlaceShip(existingShips, shipType, origin, orientation)) {
    return null;
  }
  const nextShip: PlacedShip = {
    type: shipType,
    length: spec.length,
    origin,
    orientation,
    hits: 0,
  };
  const alreadyPlaced = existingShips.some((s) => s.type === shipType);
  if (alreadyPlaced) {
    return existingShips.map((s) => (s.type === shipType ? nextShip : s));
  }
  return [...existingShips, nextShip];
}

export function removeShipPlacement(
  existingShips: PlacedShip[],
  shipType: ShipType
): PlacedShip[] {
  return existingShips.filter((s) => s.type !== shipType);
}

export function generateRandomFleet(): PlacedShip[] {
  const ships: PlacedShip[] = [];
  for (const spec of FLEET_SPECS) {
    let placed = false;
    for (let attempt = 0; attempt < 300; attempt++) {
      const orientation: Orientation = Math.random() < 0.5 ? 'horizontal' : 'vertical';
      const maxRow = orientation === 'vertical' ? GRID_SIZE - spec.length : GRID_SIZE - 1;
      const maxCol = orientation === 'horizontal' ? GRID_SIZE - spec.length : GRID_SIZE - 1;
      const origin: Coord = {
        row: Math.floor(Math.random() * (maxRow + 1)),
        col: Math.floor(Math.random() * (maxCol + 1)),
      };
      if (canPlaceShip(ships, spec.type, origin, orientation)) {
        ships.push({
          type: spec.type,
          length: spec.length,
          origin,
          orientation,
          hits: 0,
        });
        placed = true;
        break;
      }
    }
    if (!placed) {
      return generateRandomFleet();
    }
  }
  return ships;
}

export function createInitialMatch(
  difficulty: Difficulty = 'medium',
  playerColor: PlayerColor = 'Blue',
  gameMode: GameMode = 'quick'
): MatchState {
  const aiColor: PlayerColor = playerColor === 'Blue' ? 'Red' : 'Blue';
  return {
    phase: 'setup',
    turnNumber: 1,
    difficulty,
    gameMode,
    playerBoard: {
      owner: 'player1',
      color: playerColor,
      ships: [],
      incomingShots: {},
    },
    aiBoard: {
      owner: 'player2',
      color: aiColor,
      ships: generateRandomFleet(),
      incomingShots: {},
    },
    pendingPegs: [],
    aiPendingPegs: [],
    winner: null,
    lastResolution: null,
    history: [],
  };
}

export function getRequiredShotsForTurn(
  targetBoard: BoardState,
  gameMode: GameMode = 'quick'
): number {
  let remainingCells = 0;
  for (let r = 0; r < GRID_SIZE; r++) {
    for (let c = 0; c < GRID_SIZE; c++) {
      if (!targetBoard.incomingShots[coordKey({ row: r, col: c })]) {
        remainingCells++;
      }
    }
  }
  return Math.min(getShotsPerTurnForMode(gameMode), remainingCells);
}

/**
 * Interactive peg toggle / undo (mirrors crates/game-core::toggle_pending_peg):
 * - Clicking an existing ghosty-grey peg removes it (undo).
 * - Clicking an empty unshot cell places a ghosty-grey peg up to max shots (2).
 * - Emits NO hit/miss information.
 */
export function togglePendingPeg(
  state: MatchState,
  coord: Coord
): { nextState: MatchState; action: 'placed' | 'removed' | 'ignored' } {
  if (state.phase !== 'player_turn' || !isValidCoord(coord)) {
    return { nextState: state, action: 'ignored' };
  }

  const key = coordKey(coord);
  // Cannot target an already confirmed cell
  if (state.aiBoard.incomingShots[key]) {
    return { nextState: state, action: 'ignored' };
  }

  const existingIdx = state.pendingPegs.findIndex(
    (p) => p.row === coord.row && p.col === coord.col
  );

  if (existingIdx >= 0) {
    const updated = state.pendingPegs.filter((_, i) => i !== existingIdx);
    return {
      nextState: { ...state, pendingPegs: updated },
      action: 'removed',
    };
  }

  const required = getRequiredShotsForTurn(state.aiBoard, state.gameMode);
  if (state.pendingPegs.length >= required) {
    return { nextState: state, action: 'ignored' };
  }

  return {
    nextState: {
      ...state,
      pendingPegs: [...state.pendingPegs, coord],
    },
    action: 'placed',
  };
}

function findShipAt(board: BoardState, coord: Coord): PlacedShip | undefined {
  return board.ships.find((ship) =>
    getShipCells(ship.origin, ship.length, ship.orientation).some(
      (c) => c.row === coord.row && c.col === coord.col
    )
  );
}

function allShipsSunk(board: BoardState): boolean {
  return board.ships.length === FLEET_SPECS.length && board.ships.every((s) => s.hits >= s.length);
}

export function resolveVolley(
  targetBoard: BoardState,
  targets: Coord[],
  shooter: PlayerId,
  turnNumber: number
): { updatedBoard: BoardState; resolution: TurnResolution } {
  const shipsCopy: PlacedShip[] = targetBoard.ships.map((s) => ({ ...s }));
  const incomingCopy: Record<string, 'hit' | 'miss'> = { ...targetBoard.incomingShots };
  const tempBoard: BoardState = {
    ...targetBoard,
    ships: shipsCopy,
    incomingShots: incomingCopy,
  };

  const results: ShotResult[] = [];

  for (const coord of targets) {
    const key = coordKey(coord);
    if (incomingCopy[key]) continue;

    const hitShip = findShipAt(tempBoard, coord);
    if (hitShip) {
      incomingCopy[key] = 'hit';
      hitShip.hits += 1;
      results.push({
        kind: 'Hit',
        coord,
        shipType: hitShip.type,
        isSunk: hitShip.hits >= hitShip.length,
      });
    } else {
      incomingCopy[key] = 'miss';
      results.push({
        kind: 'Miss',
        coord,
      });
    }
  }

  const winner: PlayerId | null = allShipsSunk(tempBoard) ? shooter : null;

  return {
    updatedBoard: tempBoard,
    resolution: {
      shooter,
      turnNumber,
      results,
      winner,
    },
  };
}

/**
 * Authoritative turn confirmation (mirrors crates/game-core::confirm_turn).
 * Only called when player clicks "Confirm / End Turn" with full pending pegs placed.
 */
export function confirmPlayerTurn(
  state: MatchState
): { nextState: MatchState; resolution: TurnResolution } | null {
  if (state.phase !== 'player_turn') return null;
  const required = getRequiredShotsForTurn(state.aiBoard, state.gameMode);
  if (state.pendingPegs.length < required || required === 0) return null;

  const { updatedBoard, resolution } = resolveVolley(
    state.aiBoard,
    state.pendingPegs,
    'player1',
    state.turnNumber
  );

  const nextPhase: GamePhase = resolution.winner ? 'game_over' : 'resolving_player';

  const nextState: MatchState = {
    ...state,
    phase: nextPhase,
    aiBoard: updatedBoard,
    pendingPegs: [],
    winner: resolution.winner,
    lastResolution: resolution,
    history: [...state.history, resolution],
  };

  return { nextState, resolution };
}

/**
 * 3-Tier AI Engine selecting 2 target coordinates per turn:
 * - Easy: Uniform random unshot cells
 * - Medium: Hunt & Target (checkerboard hunt + orthogonal neighbors around unsunk hits)
 * - Hard: Probability Density Heatmap across all remaining unsunk ship lengths
 */
export function selectAiVolley(
  playerBoard: BoardState,
  difficulty: Difficulty,
  gameMode: GameMode = 'quick'
): Coord[] {
  const count = getRequiredShotsForTurn(playerBoard, gameMode);
  if (count === 0) return [];

  const available: Coord[] = [];
  for (let r = 0; r < GRID_SIZE; r++) {
    for (let c = 0; c < GRID_SIZE; c++) {
      if (!playerBoard.incomingShots[coordKey({ row: r, col: c })]) {
        available.push({ row: r, col: c });
      }
    }
  }

  if (difficulty === 'easy') {
    const shuffled = [...available].sort(() => Math.random() - 0.5);
    return shuffled.slice(0, count);
  }

  // Gather active (unsunk) hit cells for Medium/Hard targeting
  const sunkKeys = new Set<string>();
  const unsunkShipLengths: number[] = [];
  for (const ship of playerBoard.ships) {
    if (ship.hits >= ship.length) {
      for (const cell of getShipCells(ship.origin, ship.length, ship.orientation)) {
        sunkKeys.add(coordKey(cell));
      }
    } else {
      unsunkShipLengths.push(ship.length);
    }
  }

  const activeHits: Coord[] = [];
  for (let r = 0; r < GRID_SIZE; r++) {
    for (let c = 0; c < GRID_SIZE; c++) {
      const k = coordKey({ row: r, col: c });
      if (playerBoard.incomingShots[k] === 'hit' && !sunkKeys.has(k)) {
        activeHits.push({ row: r, col: c });
      }
    }
  }

  if (difficulty === 'medium') {
    const chosen: Coord[] = [];
    const chosenKeys = new Set<string>();
    const dirs = [
      { row: -1, col: 0 },
      { row: 1, col: 0 },
      { row: 0, col: -1 },
      { row: 0, col: 1 },
    ];

    // Target mode: prioritize orthogonal neighbors of active hits
    const targetCandidates: Coord[] = [];
    for (const hit of activeHits) {
      for (const d of dirs) {
        const next = { row: hit.row + d.row, col: hit.col + d.col };
        const nk = coordKey(next);
        if (isValidCoord(next) && !playerBoard.incomingShots[nk]) {
          targetCandidates.push(next);
        }
      }
    }

    const shuffledTargets = targetCandidates.sort(() => Math.random() - 0.5);
    for (const cand of shuffledTargets) {
      const k = coordKey(cand);
      if (!chosenKeys.has(k)) {
        chosen.push(cand);
        chosenKeys.add(k);
        if (chosen.length === count) return chosen;
      }
    }

    // Hunt mode: parity checkerboard preference
    const parityCells = available
      .filter((c) => (c.row + c.col) % 2 === 0 && !chosenKeys.has(coordKey(c)))
      .sort(() => Math.random() - 0.5);
    for (const cand of parityCells) {
      chosen.push(cand);
      chosenKeys.add(coordKey(cand));
      if (chosen.length === count) return chosen;
    }

    const fallback = available
      .filter((c) => !chosenKeys.has(coordKey(c)))
      .sort(() => Math.random() - 0.5);
    for (const cand of fallback) {
      chosen.push(cand);
      if (chosen.length === count) break;
    }
    return chosen;
  }

  // HARD: Probability Density Heatmap
  const scores: number[][] = Array.from({ length: GRID_SIZE }, () =>
    Array(GRID_SIZE).fill(0)
  );

  for (const len of unsunkShipLengths) {
    for (const orient of ['horizontal', 'vertical'] as Orientation[]) {
      const maxR = orient === 'vertical' ? GRID_SIZE - len : GRID_SIZE - 1;
      const maxC = orient === 'horizontal' ? GRID_SIZE - len : GRID_SIZE - 1;
      for (let r = 0; r <= maxR; r++) {
        for (let c = 0; c <= maxC; c++) {
          const cells = getShipCells({ row: r, col: c }, len, orient);
          let blocked = false;
          let activeHitOverlap = 0;

          for (const cell of cells) {
            const k = coordKey(cell);
            const shot = playerBoard.incomingShots[k];
            if (shot === 'miss' || sunkKeys.has(k)) {
              blocked = true;
              break;
            }
            if (shot === 'hit' && !sunkKeys.has(k)) {
              activeHitOverlap++;
            }
          }

          if (!blocked) {
            const weight = activeHitOverlap > 0 ? 1 + activeHitOverlap * 18 : 1;
            for (const cell of cells) {
              if (!playerBoard.incomingShots[coordKey(cell)]) {
                scores[cell.row][cell.col] += weight;
              }
            }
          }
        }
      }
    }
  }

  // Pick top 2 highest-probability cells (slight noise tie-breaker + slight spread if no active hits)
  const ranked = available
    .map((coord) => ({
      coord,
      score: scores[coord.row][coord.col] + Math.random() * 0.35,
    }))
    .sort((a, b) => b.score - a.score);

  if (ranked.length <= count) return ranked.map((r) => r.coord);

  const first = ranked[0].coord;
  if (count === 1) return [first];

  // If hunting (no active hits), gently discourage picking immediately adjacent duplicate cell if another cell is near-optimal
  if (activeHits.length === 0 && ranked.length > 2) {
    const second =
      ranked.slice(1).find((item) => {
        const dist =
          Math.abs(item.coord.row - first.row) + Math.abs(item.coord.col - first.col);
        return dist >= 2 && item.score >= ranked[1].score * 0.85;
      })?.coord ?? ranked[1].coord;
    return [first, second];
  }

  return [first, ranked[1].coord];
}

export function getRemainingShips(board: BoardState): PlacedShip[] {
  return board.ships.filter((s) => s.hits < s.length);
}

export function generateWanRoomCode(): string {
  const words = ['NAVY', 'HULL', 'KEEL', 'PORT', 'HELM', 'DECK', 'BOWS', 'REEF', 'TIDE', 'GALE'];
  const word = words[Math.floor(Math.random() * words.length)];
  const num = String(Math.floor(10 + Math.random() * 89));
  return `${word}-${num}`;
}
