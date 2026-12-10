import React, { useState } from 'react';
import { Bluetooth, Check, Copy, Globe, Wifi, X } from 'lucide-react';
import { generateWanRoomCode } from '../game/engine';

interface MultiplayerModalProps {
  open: boolean;
  onClose: () => void;
  onStartLocalPractice: () => void;
}

type LobbyTab = 'lan' | 'wan' | 'bluetooth';

export const MultiplayerModal: React.FC<MultiplayerModalProps> = ({
  open,
  onClose,
  onStartLocalPractice,
}) => {
  const [tab, setTab] = useState<LobbyTab>('wan');
  const [hostedCode, setHostedCode] = useState<string>(() => generateWanRoomCode());
  const [joinCode, setJoinCode] = useState('');
  const [manualIp, setManualIp] = useState('192.168.1.42:47879');
  const [statusNotice, setStatusNotice] = useState<string | null>(null);
  const [copiedCode, setCopiedCode] = useState(false);

  if (!open) return null;

  const handleCopyCode = async () => {
    try {
      await navigator.clipboard.writeText(hostedCode);
      setCopiedCode(true);
      window.setTimeout(() => setCopiedCode(false), 1600);
    } catch {
      // Ignore clipboard errors in sandboxed iframes
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
      <div className="naval-panel rounded-xl w-full max-w-2xl overflow-hidden">
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-700/70 bg-[#0d192b]">
          <div>
            <h2 className="font-display text-2xl font-bold tracking-wide text-white leading-none">
              Multiplayer Lobby
            </h2>
            <p className="text-xs text-slate-400 mt-1">
              Zero-friction LAN, WAN Room Code, and Bluetooth P2P protocol preview
            </p>
          </div>
          <button
            onClick={onClose}
            className="p-2 text-slate-400 hover:text-white rounded-lg hover:bg-slate-800 transition-colors"
            aria-label="Close Multiplayer Lobby"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Transport Selector Tabs */}
        <div className="grid grid-cols-3 gap-2 p-4 bg-[#091220] border-b border-slate-800">
          <button
            type="button"
            onClick={() => {
              setTab('wan');
              setStatusNotice(null);
            }}
            className={`py-2.5 px-3 rounded-lg text-sm font-semibold flex items-center justify-center gap-2 border transition-colors whitespace-nowrap ${
              tab === 'wan'
                ? 'bg-amber-500/20 border-amber-400 text-amber-200'
                : 'bg-slate-900 border-slate-700 text-slate-300 hover:text-white'
            }`}
          >
            <Globe className="w-4 h-4" />
            <span>WAN Code</span>
          </button>
          <button
            type="button"
            onClick={() => {
              setTab('lan');
              setStatusNotice(null);
            }}
            className={`py-2.5 px-3 rounded-lg text-sm font-semibold flex items-center justify-center gap-2 border transition-colors whitespace-nowrap ${
              tab === 'lan'
                ? 'bg-amber-500/20 border-amber-400 text-amber-200'
                : 'bg-slate-900 border-slate-700 text-slate-300 hover:text-white'
            }`}
          >
            <Wifi className="w-4 h-4" />
            <span>LAN Wi-Fi</span>
          </button>
          <button
            type="button"
            onClick={() => {
              setTab('bluetooth');
              setStatusNotice(null);
            }}
            className={`py-2.5 px-3 rounded-lg text-sm font-semibold flex items-center justify-center gap-2 border transition-colors whitespace-nowrap ${
              tab === 'bluetooth'
                ? 'bg-amber-500/20 border-amber-400 text-amber-200'
                : 'bg-slate-900 border-slate-700 text-slate-300 hover:text-white'
            }`}
          >
            <Bluetooth className="w-4 h-4" />
            <span>Bluetooth</span>
          </button>
        </div>

        <div className="p-5 space-y-5 bg-[#08101c]">
          {tab === 'wan' && (
            <div className="space-y-4">
              <div className="p-4 rounded-lg bg-[#0e1b2e] border border-slate-700/70">
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <p className="text-xs text-slate-400">Host a WAN Room (6-Character Code)</p>
                    <p className="font-mono-tabular text-3xl font-bold tracking-widest text-amber-300 mt-1">
                      {hostedCode}
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void handleCopyCode()}
                      className="px-3 py-2 rounded-lg naval-btn text-xs font-semibold text-slate-100 flex items-center gap-1.5 whitespace-nowrap"
                    >
                      {copiedCode ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
                      <span>{copiedCode ? 'Copied' : 'Copy'}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setHostedCode(generateWanRoomCode());
                        setStatusNotice('Generated fresh WAN room code ready for crates/relay-server (Phase 3).');
                      }}
                      className="px-3 py-2 rounded-lg naval-btn text-xs font-semibold text-slate-100 whitespace-nowrap"
                    >
                      New Code
                    </button>
                  </div>
                </div>
                <p className="text-xs text-slate-400 mt-3">
                  Share this code with a friend on PC or Android. No port forwarding required via the self-hostable Rust WebSocket relay (`wss://relay:7878/ws`).
                </p>
              </div>

              <div className="flex gap-2">
                <input
                  type="text"
                  value={joinCode}
                  onChange={(e) => setJoinCode(e.target.value.toUpperCase().slice(0, 7))}
                  placeholder="Enter Room Code (e.g. NAVY-42)"
                  className="flex-1 bg-[#0b1526] border border-slate-700 rounded-lg px-3.5 py-2.5 text-sm font-mono-tabular uppercase text-white placeholder:text-slate-500 focus:outline-none focus:border-amber-400"
                />
                <button
                  type="button"
                  onClick={() =>
                    setStatusNotice(
                      joinCode.trim()
                        ? `Room ${joinCode.trim()} handshake queued — live Rust WebSocket relay activates in Phase 3 (crates/relay-server).`
                        : 'Enter a 6-character room code like NAVY-42 first.'
                    )
                  }
                  className="px-5 py-2.5 rounded-lg naval-btn-primary text-sm font-semibold text-amber-100 whitespace-nowrap"
                >
                  Join Room
                </button>
              </div>
            </div>
          )}

          {tab === 'lan' && (
            <div className="space-y-4">
              <div className="p-4 rounded-lg bg-[#0e1b2e] border border-slate-700/70 space-y-2">
                <p className="text-sm font-semibold text-slate-100">
                  Local Wi-Fi Auto-Discovery (UDP :47878 / mDNS)
                </p>
                <p className="text-xs text-slate-400 leading-relaxed">
                  Native PC (Bevy) and Android (NsdManager) clients automatically broadcast `_victoryatsea._tcp.local.` beacons every 1.5 seconds so nearby players join with one click. Browser sandboxes restrict raw UDP sockets, so native builds handle direct LAN transport.
                </p>
              </div>

              <div className="flex gap-2">
                <input
                  type="text"
                  value={manualIp}
                  onChange={(e) => setManualIp(e.target.value)}
                  placeholder="Manual Host IP:Port"
                  className="flex-1 bg-[#0b1526] border border-slate-700 rounded-lg px-3.5 py-2.5 text-sm font-mono-tabular text-white focus:outline-none focus:border-amber-400"
                />
                <button
                  type="button"
                  onClick={() =>
                    setStatusNotice(
                      `Direct TCP target ${manualIp} saved for Phase 4/5 native LAN transport.`
                    )
                  }
                  className="px-5 py-2.5 rounded-lg naval-btn text-sm font-semibold text-slate-100 whitespace-nowrap"
                >
                  Connect IP
                </button>
              </div>
            </div>
          )}

          {tab === 'bluetooth' && (
            <div className="space-y-4">
              <div className="p-4 rounded-lg bg-[#0e1b2e] border border-slate-700/70 space-y-2">
                <p className="text-sm font-semibold text-slate-100">
                  Offline Peer-to-Peer Bluetooth (RFCOMM / BLE)
                </p>
                <p className="text-xs text-slate-400 leading-relaxed">
                  Uses service UUID{' '}
                  <span className="font-mono-tabular text-amber-300">
                    6e400001-b5a3-f393-e0a9-e50e24dcca9e
                  </span>{' '}
                  with length-prefixed Bincode `ClientMessage` / `ServerMessage` frames for offline PC–Android and Android–Android tabletop play.
                </p>
              </div>
              <button
                type="button"
                onClick={() =>
                  setStatusNotice(
                    'Native Bluetooth device picker (btleplug on PC, BluetoothSocket on Android) is scheduled in Phases 4 & 5.'
                  )
                }
                className="w-full py-2.5 rounded-lg naval-btn text-sm font-semibold text-slate-100"
              >
                Scan Nearby Naval Consoles
              </button>
            </div>
          )}

          {statusNotice && (
            <div className="p-3 rounded-lg bg-slate-900 border border-amber-500/40 text-xs text-amber-200">
              {statusNotice}
            </div>
          )}

          <div className="flex items-center justify-between pt-2 border-t border-slate-800">
            <span className="text-xs text-slate-400">
              Want to test the full 2-shot 3D tabletop rules right now?
            </span>
            <button
              type="button"
              onClick={() => {
                onClose();
                onStartLocalPractice();
              }}
              className="px-4 py-2 rounded-lg naval-btn-primary text-xs font-semibold text-amber-100 whitespace-nowrap"
            >
              Play 3D vs AI Now
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
