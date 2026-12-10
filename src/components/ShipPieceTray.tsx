import React, { useEffect, useRef } from 'react';
import { Check, ChevronLeft, ChevronRight, RotateCw, Shuffle, Trash2, X } from 'lucide-react';
import {
  FLEET_SPECS,
  Orientation,
  PlacedShip,
  PlayerColor,
  ShipType,
  formatCoord,
} from '../game/engine';

interface ShipPiecePreviewProps {
  shipType: ShipType;
  playerColor: PlayerColor;
  placed: boolean;
}

/**
 * Detailed top-down miniature render of each classic tabletop Battleship plastic piece,
 * matching the sculpted 3D meshes (angled Carrier flight deck, triple-turret Battleship
 * with teak deck, twin-turret Cruiser, hydrodynamic Submarine with sail, and Destroyer).
 */
export const ShipPiecePreviewSvg: React.FC<ShipPiecePreviewProps> = ({
  shipType,
  playerColor,
  placed,
}) => {
  const hullLight = playerColor === 'Blue' ? '#cbd5e1' : '#d6d3d1';
  const hullMid = playerColor === 'Blue' ? '#94a3b8' : '#a8a29e';
  const hullDark = '#475569';
  const keelRed = '#b91c1c';
  const socketRing = '#e2e8f0';
  const socketHole = '#0f172a';
  const opacity = placed ? 0.55 : 1;

  switch (shipType) {
    case 'Carrier':
      return (
        <svg viewBox="0 0 180 46" className="w-full h-7" fill="none" style={{ opacity }} aria-hidden="true">
          <path d="M12 13 L166 13 L175 23 L166 33 L12 33 Z" fill={keelRed} opacity="0.65" />
          <path
            d="M8 10 L166 10 L176 19 L176 27 L154 37 L56 39 L8 35 Z"
            fill="#334155"
            stroke={hullLight}
            strokeWidth="1.2"
          />
          <line x1="16" y1="15" x2="164" y2="15" stroke="#facc15" strokeWidth="1" strokeDasharray="5 4" />
          <line x1="16" y1="31" x2="148" y2="31" stroke="#facc15" strokeWidth="1" strokeDasharray="5 4" />
          <line x1="48" y1="35" x2="148" y2="21" stroke="#f8fafc" strokeWidth="1.2" strokeDasharray="6 4" opacity="0.85" />
          {[28, 56, 84, 112, 140].map((cx) => (
            <g key={cx}>
              <circle cx={cx} cy={23} r="4.3" fill={socketRing} />
              <circle cx={cx} cy={23} r="2.7" fill={socketHole} />
            </g>
          ))}
          <rect x="96" y="7" width="30" height="8" rx="1.5" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
          <rect x="106" y="9" width="11" height="4" rx="0.8" fill="#1e293b" />
          <path d="M150 18 L158 15 L156 18 L158 21 Z" fill="#e2e8f0" />
          <path d="M154 27 L162 24 L160 27 L162 30 Z" fill="#e2e8f0" />
        </svg>
      );

    case 'Battleship':
      return (
        <svg viewBox="0 0 180 46" className="w-full h-7" fill="none" style={{ opacity }} aria-hidden="true">
          <path d="M16 23 Q34 10 86 11 L152 13 Q166 17 170 23 Q166 29 152 33 L86 35 Q34 36 16 23 Z" fill={keelRed} opacity="0.6" />
          <path
            d="M19 23 Q36 12 86 13 L150 15 Q163 18 166 23 Q163 28 150 31 L86 33 Q36 34 19 23 Z"
            fill={hullMid}
            stroke={hullLight}
            strokeWidth="1.1"
          />
          <path
            d="M27 23 Q42 15 86 16 L146 17.5 Q156 20 159 23 Q156 26 146 28.5 L86 30 Q42 31 27 23 Z"
            fill="#8b6f4e"
            opacity="0.8"
          />
          <rect x="74" y="16" width="38" height="14" rx="2" fill={hullLight} stroke={hullDark} strokeWidth="0.9" />
          <ellipse cx="86" cy="23" rx="4.5" ry="3.2" fill="#1e293b" />
          <ellipse cx="101" cy="23" rx="4.5" ry="3.2" fill="#1e293b" />
          <g>
            <rect x="44" y="18.5" width="11" height="9" rx="1.5" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
            <line x1="34" y1="20.5" x2="44" y2="20.5" stroke="#e2e8f0" strokeWidth="1.2" />
            <line x1="34" y1="23" x2="44" y2="23" stroke="#e2e8f0" strokeWidth="1.2" />
            <line x1="34" y1="25.5" x2="44" y2="25.5" stroke="#e2e8f0" strokeWidth="1.2" />
          </g>
          <g>
            <rect x="126" y="18.5" width="11" height="9" rx="1.5" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
            <line x1="137" y1="20.5" x2="147" y2="20.5" stroke="#e2e8f0" strokeWidth="1.2" />
            <line x1="137" y1="23" x2="147" y2="23" stroke="#e2e8f0" strokeWidth="1.2" />
            <line x1="137" y1="25.5" x2="147" y2="25.5" stroke="#e2e8f0" strokeWidth="1.2" />
          </g>
          {[38, 66, 118, 146].map((cx) => (
            <g key={cx}>
              <circle cx={cx} cy={23} r="3.9" fill={socketRing} />
              <circle cx={cx} cy={23} r="2.4" fill={socketHole} />
            </g>
          ))}
        </svg>
      );

    case 'Cruiser':
      return (
        <svg viewBox="0 0 180 46" className="w-full h-7" fill="none" style={{ opacity }} aria-hidden="true">
          <path d="M26 23 Q44 12 90 13 L144 15 Q156 18 158 23 Q156 28 144 31 L90 33 Q44 34 26 23 Z" fill={keelRed} opacity="0.55" />
          <path
            d="M29 23 Q46 14 90 15 L142 16.5 Q152 19 154 23 Q152 27 142 29.5 L90 31 Q46 32 29 23 Z"
            fill={hullMid}
            stroke={hullLight}
            strokeWidth="1.1"
          />
          <rect x="76" y="17.5" width="32" height="11" rx="2" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
          <ellipse cx="95" cy="23" rx="4" ry="2.8" fill="#1e293b" />
          <rect x="52" y="19.5" width="9" height="7" rx="1.2" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
          <line x1="43" y1="21.5" x2="52" y2="21.5" stroke="#e2e8f0" strokeWidth="1.2" />
          <line x1="43" y1="24.5" x2="52" y2="24.5" stroke="#e2e8f0" strokeWidth="1.2" />
          <rect x="119" y="19.5" width="9" height="7" rx="1.2" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
          <line x1="128" y1="21.5" x2="137" y2="21.5" stroke="#e2e8f0" strokeWidth="1.2" />
          <line x1="128" y1="24.5" x2="137" y2="24.5" stroke="#e2e8f0" strokeWidth="1.2" />
          {[56, 90, 124].map((cx) => (
            <g key={cx}>
              <circle cx={cx} cy={23} r="3.9" fill={socketRing} />
              <circle cx={cx} cy={23} r="2.4" fill={socketHole} />
            </g>
          ))}
        </svg>
      );

    case 'Submarine':
      return (
        <svg viewBox="0 0 180 46" className="w-full h-7" fill="none" style={{ opacity }} aria-hidden="true">
          <rect x="77" y="9" width="12" height="28" rx="2" fill={hullDark} stroke={hullLight} strokeWidth="0.8" />
          <path d="M142 13 L152 17 V29 L142 33 Z" fill={hullDark} />
          <path
            d="M28 23 C28 15 44 13 84 13 C120 13 148 17 154 23 C148 29 120 33 84 33 C44 33 28 31 28 23 Z"
            fill="#334155"
            stroke={hullLight}
            strokeWidth="1.2"
          />
          <rect x="44" y="19.5" width="92" height="7" rx="3.5" fill="#475569" />
          <rect x="73" y="17.5" width="22" height="11" rx="5.5" fill={hullLight} stroke="#1e293b" strokeWidth="0.9" />
          <circle cx="81" cy="23" r="1.8" fill="#0f172a" />
          {[54, 90, 122].map((cx) => (
            <g key={cx}>
              <circle cx={cx} cy={23} r="3.9" fill={socketRing} />
              <circle cx={cx} cy={23} r="2.4" fill={socketHole} />
            </g>
          ))}
        </svg>
      );

    case 'Destroyer':
      return (
        <svg viewBox="0 0 180 46" className="w-full h-7" fill="none" style={{ opacity }} aria-hidden="true">
          <path d="M40 23 Q56 13 92 14 L132 16 Q142 19 144 23 Q142 27 132 30 L92 32 Q56 33 40 23 Z" fill={keelRed} opacity="0.55" />
          <path
            d="M43 23 Q58 15 92 16 L130 17.5 Q138 20 140 23 Q138 26 130 28.5 L92 30 Q58 31 43 23 Z"
            fill={hullMid}
            stroke={hullLight}
            strokeWidth="1.1"
          />
          <rect x="80" y="18" width="24" height="10" rx="1.8" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
          <ellipse cx="98" cy="23" rx="3.5" ry="2.4" fill="#1e293b" />
          <rect x="61" y="20" width="8" height="6" rx="1" fill={hullLight} stroke={hullDark} strokeWidth="0.8" />
          <line x1="52" y1="23" x2="61" y2="23" stroke="#e2e8f0" strokeWidth="1.4" />
          {[72, 114].map((cx) => (
            <g key={cx}>
              <circle cx={cx} cy={23} r="4.1" fill={socketRing} />
              <circle cx={cx} cy={23} r="2.5" fill={socketHole} />
            </g>
          ))}
        </svg>
      );
  }
};

interface ShipPieceTrayProps {
  placedShips: PlacedShip[];
  playerColor: PlayerColor;
  selectedShip: ShipType | null;
  orientation: Orientation;
  onSelectShip: (ship: ShipType) => void;
  onRemoveShip: (ship: ShipType) => void;
  onToggleOrientation: () => void;
  onClearFleet: () => void;
  onRandomizeFleet: () => void;
  onStartBattle: () => void;
}

export const ShipPieceTray: React.FC<ShipPieceTrayProps> = ({
  placedShips,
  playerColor,
  selectedShip,
  orientation,
  onSelectShip,
  onRemoveShip,
  onToggleOrientation,
  onClearFleet,
  onRandomizeFleet,
  onStartBattle,
}) => {
  const scrollContainerRef = useRef<HTMLDivElement | null>(null);
  const cardRefs = useRef<Partial<Record<ShipType, HTMLDivElement | null>>>({});

  const placedMap = new Map<ShipType, PlacedShip>();
  for (const s of placedShips) {
    placedMap.set(s.type, s);
  }

  const placedCount = placedShips.length;
  const totalCount = FLEET_SPECS.length;
  const fleetReady = placedCount === totalCount;

  // Smoothly scroll the active ship piece into view when selected or auto-advanced
  useEffect(() => {
    if (!selectedShip) return;
    const cardEl = cardRefs.current[selectedShip];
    cardEl?.scrollIntoView({ behavior: 'smooth', inline: 'nearest', block: 'nearest' });
  }, [selectedShip]);

  const scrollStrip = (delta: number) => {
    scrollContainerRef.current?.scrollBy({ left: delta, behavior: 'smooth' });
  };

  // Allow vertical mouse wheel over the tray to scroll the ships horizontally
  const handleWheel: React.WheelEventHandler<HTMLDivElement> = (e) => {
    if (!scrollContainerRef.current) return;
    if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
      scrollContainerRef.current.scrollLeft += e.deltaY;
    }
  };

  return (
    <div className="flex flex-col gap-1.5">
      {/* Top Row: Compact Single-Row Horizontal Scrollable Ship Piece Strip */}
      <div className="flex items-center gap-1 min-w-0 w-full">
        <button
          type="button"
          onClick={() => scrollStrip(-130)}
          className="p-1 rounded-md bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-300 hover:text-white shrink-0 transition-colors"
          title="Scroll ships left"
          aria-label="Scroll ships left"
        >
          <ChevronLeft className="w-3.5 h-3.5" />
        </button>

        <div
          ref={scrollContainerRef}
          onWheel={handleWheel}
          className="flex flex-nowrap items-center gap-1.5 overflow-x-auto py-0.5 px-0.5 min-w-0 flex-1 scroll-smooth"
        >
          {FLEET_SPECS.map((spec) => {
            const placed = placedMap.get(spec.type);
            const isSelected = selectedShip === spec.type;

            return (
              <div
                key={spec.type}
                ref={(el) => {
                  cardRefs.current[spec.type] = el;
                }}
                className={`relative shrink-0 w-[124px] rounded-md border transition-all ${
                  isSelected
                    ? playerColor === 'Blue'
                      ? 'bg-blue-950/90 border-amber-400 shadow-[0_0_0_1px_rgba(251,191,36,0.45)]'
                      : 'bg-red-950/90 border-amber-400 shadow-[0_0_0_1px_rgba(251,191,36,0.45)]'
                    : placed
                      ? 'bg-slate-900/75 border-emerald-500/45 hover:border-slate-500'
                      : 'bg-slate-900/95 border-slate-700/90 hover:border-slate-500'
                }`}
              >
                <button
                  type="button"
                  onClick={() => onSelectShip(spec.type)}
                  className="w-full text-left px-1.5 py-1 flex flex-col gap-0 cursor-pointer"
                  title={
                    placed
                      ? `${spec.type} placed at ${formatCoord(placed.origin)} — click to reposition`
                      : `Select ${spec.type} (${spec.length} squares) and click the lower ocean grid to place`
                  }
                >
                  <div className="flex items-center justify-between gap-1 leading-tight">
                    <span
                      className={`text-[10px] font-bold tracking-wide truncate ${
                        isSelected
                          ? 'text-amber-200'
                          : placed
                            ? 'text-slate-300'
                            : 'text-white'
                      }`}
                    >
                      {spec.type}
                    </span>
                    {placed ? (
                      <span className="inline-flex items-center gap-0.5 text-[9px] font-mono-tabular text-emerald-300 shrink-0">
                        <Check className="w-2.5 h-2.5" />
                        {formatCoord(placed.origin)}
                      </span>
                    ) : (
                      <span className="text-[9px] font-mono-tabular text-slate-400 shrink-0">
                        {spec.length}×
                      </span>
                    )}
                  </div>

                  {/* Miniature visual ship piece preview */}
                  <div className="h-5 flex items-center">
                    <ShipPiecePreviewSvg
                      shipType={spec.type}
                      playerColor={playerColor}
                      placed={Boolean(placed) && !isSelected}
                    />
                  </div>
                </button>

                {/* Quick remove button to lift a placed ship back into the tray */}
                {placed && (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemoveShip(spec.type);
                    }}
                    title={`Remove ${spec.type} from grid`}
                    aria-label={`Remove ${spec.type} from grid`}
                    className="absolute -top-1 -right-1 w-4 h-4 rounded-full bg-slate-800 hover:bg-red-700 border border-slate-500 hover:border-red-300 text-slate-200 flex items-center justify-center shadow transition-colors"
                  >
                    <X className="w-2.5 h-2.5" />
                  </button>
                )}
              </div>
            );
          })}
        </div>

        <button
          type="button"
          onClick={() => scrollStrip(130)}
          className="p-1 rounded-md bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-300 hover:text-white shrink-0 transition-colors"
          title="Scroll ships right"
          aria-label="Scroll ships right"
        >
          <ChevronRight className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Bottom Row: All 4 action buttons neatly arranged in ONE single compact horizontal row */}
      <div className="flex flex-nowrap items-center justify-between gap-1.5 w-full">
        <div className="flex flex-nowrap items-center gap-1.5">
          <button
            type="button"
            onClick={onToggleOrientation}
            className="px-2.5 py-1 rounded-lg naval-btn text-[11px] font-semibold text-slate-100 flex items-center gap-1 whitespace-nowrap shrink-0"
            title="Rotate ship live (Shortcut: R or Right-Click on board)"
          >
            <RotateCw
              className={`w-3.5 h-3.5 transition-transform duration-300 ${
                orientation === 'vertical' ? 'rotate-90 text-amber-300' : 'rotate-0'
              }`}
            />
            <span>{orientation === 'horizontal' ? 'Horiz' : 'Vert'} (R)</span>
          </button>

          <button
            type="button"
            disabled={placedCount === 0}
            onClick={onClearFleet}
            className={`px-2 py-1 rounded-lg border text-[11px] font-semibold flex items-center gap-1 whitespace-nowrap shrink-0 transition-colors ${
              placedCount > 0
                ? 'bg-slate-900 hover:bg-slate-800 border-slate-700 text-slate-200 hover:text-white cursor-pointer'
                : 'bg-slate-950/70 border-slate-800 text-slate-600 cursor-not-allowed'
            }`}
            title="Delete all placed ships from grid"
            aria-label="Delete all placed ships"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span className="hidden sm:inline">Delete</span>
          </button>

          <button
            type="button"
            onClick={onRandomizeFleet}
            className="px-2.5 py-1 rounded-lg naval-btn text-[11px] font-semibold text-slate-100 flex items-center gap-1 whitespace-nowrap shrink-0"
            title="Automatically deploy all 5 warships"
          >
            <Shuffle className="w-3.5 h-3.5" />
            <span>Auto</span>
          </button>
        </div>

        <button
          type="button"
          disabled={!fleetReady}
          onClick={onStartBattle}
          className={`px-3.5 py-1 rounded-lg font-display text-base font-extrabold tracking-wider whitespace-nowrap shrink-0 transition-all ${
            fleetReady
              ? 'naval-btn-primary text-amber-200 cursor-pointer'
              : 'bg-slate-900 border-2 border-slate-700 text-slate-500 cursor-not-allowed'
          }`}
        >
          {fleetReady ? 'START BATTLE' : `${placedCount}/${totalCount} PLACED`}
        </button>
      </div>
    </div>
  );
};

