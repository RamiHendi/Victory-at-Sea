import React from 'react';
import { ShipType, ShotResult, formatCoord } from '../game/engine';

interface ShipHitOverlayProps {
  hits: Extract<ShotResult, { kind: 'Hit' }>[];
  shooter: 'player1' | 'player2';
  visible: boolean;
}

export const ShipSilhouetteSvg: React.FC<{ shipType: ShipType; className?: string }> = ({
  shipType,
  className = 'w-44 h-12',
}) => {
  switch (shipType) {
    case 'Carrier':
      return (
        <svg viewBox="0 0 220 54" className={className} fill="none" aria-hidden="true">
          <path
            d="M12 32 L26 44 H194 L208 32 L198 26 H16 Z"
            fill="currentColor"
            opacity="0.95"
          />
          <rect x="18" y="21" width="184" height="6" rx="1.5" fill="currentColor" />
          <rect x="132" y="8" width="24" height="14" rx="1" fill="currentColor" />
          <rect x="140" y="3" width="4" height="7" fill="currentColor" />
          <line x1="28" y1="24" x2="124" y2="24" stroke="#0f172a" strokeWidth="2" strokeDasharray="8 6" />
        </svg>
      );
    case 'Battleship':
      return (
        <svg viewBox="0 0 220 54" className={className} fill="none" aria-hidden="true">
          <path
            d="M16 33 L30 44 H190 L206 31 L188 28 H24 Z"
            fill="currentColor"
            opacity="0.95"
          />
          <rect x="78" y="16" width="56" height="13" rx="1" fill="currentColor" />
          <rect x="94" y="7" width="22" height="10" rx="1" fill="currentColor" />
          <rect x="103" y="2" width="3" height="7" fill="currentColor" />
          {/* Forward & aft naval turrets */}
          <rect x="46" y="21" width="18" height="7" rx="1" fill="currentColor" />
          <line x1="46" y1="23" x2="29" y2="20" stroke="currentColor" strokeWidth="2.5" />
          <rect x="148" y="21" width="18" height="7" rx="1" fill="currentColor" />
          <line x1="166" y1="23" x2="183" y2="20" stroke="currentColor" strokeWidth="2.5" />
        </svg>
      );
    case 'Cruiser':
      return (
        <svg viewBox="0 0 220 54" className={className} fill="none" aria-hidden="true">
          <path d="M26 34 L38 43 H182 L196 32 L180 29 H32 Z" fill="currentColor" />
          <rect x="86" y="18" width="46" height="11" rx="1" fill="currentColor" />
          <rect x="99" y="10" width="16" height="9" rx="1" fill="currentColor" />
          <rect x="106" y="4" width="2.5" height="7" fill="currentColor" />
          <rect x="58" y="23" width="14" height="6" rx="1" fill="currentColor" />
          <line x1="58" y1="25" x2="44" y2="23" stroke="currentColor" strokeWidth="2" />
          <rect x="146" y="23" width="14" height="6" rx="1" fill="currentColor" />
          <line x1="160" y1="25" x2="174" y2="23" stroke="currentColor" strokeWidth="2" />
        </svg>
      );
    case 'Submarine':
      return (
        <svg viewBox="0 0 220 54" className={className} fill="none" aria-hidden="true">
          <rect x="30" y="28" width="160" height="15" rx="7.5" fill="currentColor" />
          <path d="M98 15 H122 L126 28 H94 Z" fill="currentColor" />
          <rect x="108" y="6" width="3" height="10" fill="currentColor" />
          <rect x="108" y="6" width="8" height="2.5" fill="currentColor" />
          <path d="M184 23 L194 28 V43 L184 48 Z" fill="currentColor" />
        </svg>
      );
    case 'Destroyer':
      return (
        <svg viewBox="0 0 220 54" className={className} fill="none" aria-hidden="true">
          <path d="M40 34 L52 43 H170 L184 31 L168 29 H44 Z" fill="currentColor" />
          <rect x="94" y="19" width="34" height="10" rx="1" fill="currentColor" />
          <rect x="104" y="11" width="12" height="8" rx="1" fill="currentColor" />
          <rect x="109" y="5" width="2.5" height="7" fill="currentColor" />
          <rect x="68" y="23" width="13" height="6" rx="1" fill="currentColor" />
          <line x1="68" y1="25" x2="55" y2="23" stroke="currentColor" strokeWidth="2" />
        </svg>
      );
  }
};

/**
 * 3-Second Auto-Fading Ship Hit Declaration Overlay.
 * Triggered ONLY when Confirm / End Turn reveals one or more confirmed hits.
 * Cleanly displays 1 or 2 hit ship models & names (e.g., "HIT! BATTLESHIP" / "SUNK! SUBMARINE").
 */
export const ShipHitOverlay: React.FC<ShipHitOverlayProps> = ({ hits, shooter, visible }) => {
  if (!visible || hits.length === 0) return null;

  // Deduplicate if both shots struck the exact same vessel while showing all coords
  const grouped = new Map<
    ShipType,
    { shipType: ShipType; isSunk: boolean; coords: string[] }
  >();
  for (const h of hits) {
    const existing = grouped.get(h.shipType);
    if (existing) {
      existing.isSunk = existing.isSunk || h.isSunk;
      existing.coords.push(formatCoord(h.coord));
    } else {
      grouped.set(h.shipType, {
        shipType: h.shipType,
        isSunk: h.isSunk,
        coords: [formatCoord(h.coord)],
      });
    }
  }

  const entries = Array.from(grouped.values());
  const isPlayerShot = shooter === 'player1';

  return (
    <div
      className="fixed inset-x-0 top-20 z-30 flex justify-center pointer-events-none px-4"
      role="status"
      aria-live="assertive"
    >
      <div
        className={`flex flex-wrap items-center justify-center gap-4 px-6 py-4 rounded-xl border-2 shadow-2xl transition-opacity duration-300 ${
          isPlayerShot
            ? 'bg-[#120c14]/95 border-red-500/80 text-white'
            : 'bg-[#0c1626]/95 border-amber-500/80 text-white'
        }`}
      >
        {entries.map((entry) => (
          <div
            key={entry.shipType}
            className="flex items-center gap-4 px-2"
          >
            <div
              className={`flex items-center justify-center p-2 rounded-lg border ${
                entry.isSunk
                  ? 'bg-red-950/80 border-red-500/60 text-red-300'
                  : 'bg-slate-900/90 border-slate-600/50 text-amber-300'
              }`}
            >
              <ShipSilhouetteSvg shipType={entry.shipType} className="w-36 h-10" />
            </div>
            <div className="flex flex-col">
              <span className="text-xs font-medium text-slate-300">
                {isPlayerShot ? 'Confirmed Strike' : 'Enemy Strike On Your Fleet'} ·{' '}
                <span className="font-mono-tabular text-amber-300">
                  {entry.coords.join(', ')}
                </span>
              </span>
              <span
                className={`font-display text-3xl font-extrabold tracking-wide leading-tight ${
                  entry.isSunk ? 'text-red-400' : 'text-amber-400'
                }`}
              >
                {entry.isSunk ? 'SUNK!' : 'HIT!'} {entry.shipType.toUpperCase()}
              </span>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
};
