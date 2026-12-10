package com.victoryatsea

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import com.victoryatsea.audio.NavalAudioEngine
import com.victoryatsea.net.BluetoothTransport
import com.victoryatsea.net.LanDiscovery
import com.victoryatsea.net.WanClient
import com.victoryatsea.render.PendingBurstRequest
import com.victoryatsea.render.PortraitCameraPreset
import com.victoryatsea.render.TabletopScene
import com.victoryatsea.ui.BattleHudBottomDock
import com.victoryatsea.ui.BattleHudTopBar
import com.victoryatsea.ui.LobbySheet
import com.victoryatsea.ui.ShipHitBannerData
import com.victoryatsea.ui.ShipHitOverlay
import com.victoryatsea.ui.TitleScreen
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.uniffi_bridge.FfiAiDifficulty
import uniffi.uniffi_bridge.FfiGameMode
import uniffi.uniffi_bridge.FfiGamePhase
import uniffi.uniffi_bridge.FfiOrientation
import uniffi.uniffi_bridge.FfiPlayerColor
import uniffi.uniffi_bridge.FfiShipPlacement
import uniffi.uniffi_bridge.FfiShipType
import uniffi.uniffi_bridge.FfiTurnResolution
import uniffi.uniffi_bridge.GameSession
import uniffi.uniffi_bridge.encodeCommitVolleyJson

/**
 * Edge-to-edge 9:16 portrait-locked host Activity binding Rust `game-core` via UniFFI
 * (`uniffi.uniffi_bridge.GameSession`) to Jetpack Compose UI, Filament/SceneView 3D rendering,
 * procedural PCM naval audio, and LAN / WAN / Bluetooth multiplayer transports.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                VictoryAtSeaApp()
            }
        }
    }
}

private enum class ActiveTransport { NONE, LAN, WAN, BLUETOOTH }

private fun shipDisplayName(type: FfiShipType): String = when (type) {
    FfiShipType.CARRIER -> "CARRIER"
    FfiShipType.BATTLESHIP -> "BATTLESHIP"
    FfiShipType.CRUISER -> "CRUISER"
    FfiShipType.SUBMARINE -> "SUBMARINE"
    FfiShipType.DESTROYER -> "DESTROYER"
}

@Composable
private fun VictoryAtSeaApp() {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    val audioEngine = remember { NavalAudioEngine() }
    DisposableEffect(Unit) {
        onDispose { audioEngine.release() }
    }

    var inTitleScreen by remember { mutableStateOf(true) }
    var preferredColor by remember { mutableStateOf(FfiPlayerColor.BLUE) }
    var preferredDifficulty by remember { mutableStateOf(FfiAiDifficulty.MEDIUM) }
    var preferredMode by remember { mutableStateOf(FfiGameMode.QUICK_BATTLE) }
    var isMuted by remember { mutableStateOf(false) }

    // UniFFI Rust GameSession handle (starts with empty player deck + pre-placed AI fleet)
    var session by remember {
        mutableStateOf(GameSession.newSinglePlayer(preferredColor, preferredDifficulty, preferredMode))
    }
    var snapshot by remember { mutableStateOf(session.snapshot()) }

    var selectedShip by remember { mutableStateOf(FfiShipType.CARRIER) }
    var activeOrientation by remember { mutableStateOf(FfiOrientation.HORIZONTAL) }
    var resolvingVolley by remember { mutableStateOf(false) }
    var viewingPlayerImpact by remember { mutableStateOf(false) }
    var pendingBursts by remember { mutableStateOf<List<PendingBurstRequest>>(emptyList()) }
    var burstSeq by remember { mutableLongStateOf(1L) }
    var hitBanner by remember { mutableStateOf<ShipHitBannerData?>(null) }

    // Multiplayer Lobby & Transports
    var showLobby by remember { mutableStateOf(false) }
    var netStatus by remember { mutableStateOf("Offline · Single Player") }
    var activeTransport by remember { mutableStateOf(ActiveTransport.NONE) }

    fun triggerTurnFeedback(resolution: FfiTurnResolution) {
        val shooterIsLocal = resolution.shooter == snapshot.localPlayer
        val requests = resolution.results.mapIndexed { idx, shot ->
            val delayMs = idx * 220L
            if (shot.isHit) {
                audioEngine.playNavalExplosion(isSunk = shot.isSunk, delayMs = delayMs)
            } else {
                audioEngine.playBombWaterSplash(delayMs = delayMs)
            }
            PendingBurstRequest(
                id = burstSeq++,
                result = shot,
                onUprightRadar = shooterIsLocal,
                delayMs = delayMs,
            )
        }
        pendingBursts = requests

        // 3-second auto-fading Ship Hit Declaration overlay
        val featuredHit = resolution.results
            .filter { it.isHit && it.shipType != null }
            .maxByOrNull { if (it.isSunk) 1 else 0 }
        if (featuredHit != null && featuredHit.shipType != null) {
            val sType = featuredHit.shipType!!
            val sName = shipDisplayName(sType)
            val title = when {
                shooterIsLocal && featuredHit.isSunk -> "ENEMY $sName SUNK!"
                shooterIsLocal -> "ENEMY $sName HIT!"
                featuredHit.isSunk -> "YOUR $sName SUNK!"
                else -> "YOUR $sName HIT!"
            }
            val rowChar = ('A'.code + featuredHit.coord.row.toInt()).toChar()
            val colNum = featuredHit.coord.col.toInt() + 1
            hitBanner = ShipHitBannerData(
                title = title,
                subtitle = "$rowChar$colNum · ${if (featuredHit.isSunk) "VESSEL DESTROYED" else "DIRECT IMPACT"}",
                shipType = sType,
                isSunk = featuredHit.isSunk,
            )
            scope.launch {
                delay(3_000L)
                hitBanner = null
            }
        }
    }

    val handleServerJson: (String) -> Unit = { json ->
        scope.launch {
            runCatching { session.applyRemoteTurnResolvedJson(json) }.onSuccess { maybeRes ->
                snapshot = session.snapshot()
                maybeRes?.let { triggerTurnFeedback(it) }
            }
        }
    }

    val lanDiscovery = remember {
        LanDiscovery(context, scope, onServerJson = handleServerJson, onStatus = { netStatus = it })
    }
    val wanClient = remember {
        WanClient(onServerJson = handleServerJson, onStatus = { netStatus = it })
    }
    val btTransport = remember {
        BluetoothTransport(context, scope, onServerJson = handleServerJson, onStatus = { netStatus = it })
    }
    DisposableEffect(Unit) {
        onDispose {
            lanDiscovery.disconnect()
            wanClient.disconnect()
            btTransport.disconnect()
        }
    }

    fun startFreshSinglePlayer() {
        lanDiscovery.disconnect()
        wanClient.disconnect()
        btTransport.disconnect()
        activeTransport = ActiveTransport.NONE
        netStatus = "Offline · Single Player"
        session = GameSession.newSinglePlayer(preferredColor, preferredDifficulty, preferredMode)
        snapshot = session.snapshot()
        selectedShip = FfiShipType.CARRIER
        activeOrientation = FfiOrientation.HORIZONTAL
        resolvingVolley = false
        viewingPlayerImpact = false
        hitBanner = null
        inTitleScreen = false
        audioEngine.startOceanLoop()
    }

    if (inTitleScreen) {
        TitleScreen(
            selectedColor = preferredColor,
            selectedDifficulty = preferredDifficulty,
            selectedMode = preferredMode,
            onSelectColor = { preferredColor = it },
            onSelectDifficulty = { preferredDifficulty = it },
            onSelectMode = { preferredMode = it },
            onStartSinglePlayer = { startFreshSinglePlayer() },
            onOpenMultiplayer = {
                inTitleScreen = false
                showLobby = true
                audioEngine.startOceanLoop()
            },
        )
        return
    }

    // Situation-driven locked 9:16 camera preset
    val cameraPreset = when (snapshot.phase) {
        FfiGamePhase.FLEET_PLACEMENT -> PortraitCameraPreset.FLEET
        FfiGamePhase.FINISHED -> PortraitCameraPreset.BATTLE
        FfiGamePhase.IN_PROGRESS -> {
            if (viewingPlayerImpact || (snapshot.activeTurn == snapshot.localPlayer && !resolvingVolley)) {
                PortraitCameraPreset.TARGET
            } else {
                PortraitCameraPreset.FLEET
            }
        }
    }

    val statusMessage = when (snapshot.phase) {
        FfiGamePhase.FLEET_PLACEMENT -> "Deploy ${shipDisplayName(selectedShip)} · Rotate live, pick next ship to confirm"
        FfiGamePhase.IN_PROGRESS -> if (snapshot.activeTurn == snapshot.localPlayer) {
            "Tap radar for ${snapshot.requiredShots} ghosty-grey ${if (snapshot.requiredShots == 1u) "peg" else "pegs"}"
        } else {
            "Incoming enemy volley"
        }
        FfiGamePhase.FINISHED -> if (snapshot.winner == snapshot.localPlayer) "Victory at Sea!" else "Fleet destroyed"
    }

    Box(modifier = Modifier.fillMaxSize()) {
        TabletopScene(
            snapshot = snapshot,
            cameraPreset = cameraPreset,
            pendingBursts = pendingBursts,
            onLowerGridTap = { coord ->
                if (snapshot.phase == FfiGamePhase.FLEET_PLACEMENT) {
                    val placement = FfiShipPlacement(
                        shipType = selectedShip,
                        origin = coord,
                        orientation = activeOrientation,
                    )
                    if (session.upsertStagedShip(placement)) {
                        audioEngine.playPegClick()
                        snapshot = session.snapshot()
                    }
                }
            },
            onRadarGridTap = { coord ->
                if (snapshot.phase == FfiGamePhase.IN_PROGRESS &&
                    snapshot.activeTurn == snapshot.localPlayer &&
                    !resolvingVolley
                ) {
                    runCatching {
                        session.togglePendingPeg(coord.row, coord.col)
                    }.onSuccess {
                        audioEngine.playPegClick()
                        snapshot = session.snapshot()
                    }
                }
            },
            modifier = Modifier.fillMaxSize(),
        )

        Box(
            modifier = Modifier
                .fillMaxSize()
                .safeDrawingPadding()
        ) {
            Box(modifier = Modifier.align(Alignment.TopCenter)) {
                BattleHudTopBar(
                    snapshot = snapshot,
                    isMuted = isMuted,
                    statusMessage = statusMessage,
                    onToggleMute = {
                        isMuted = !isMuted
                        audioEngine.setMuted(isMuted)
                    },
                    onOpenLobby = { showLobby = true },
                    onExitToTitle = { inTitleScreen = true },
                )
            }

            ShipHitOverlay(
                banner = hitBanner,
                modifier = Modifier.align(Alignment.Center),
            )

            Box(modifier = Modifier.align(Alignment.BottomCenter)) {
                BattleHudBottomDock(
                    snapshot = snapshot,
                    selectedShip = selectedShip,
                    activeOrientation = activeOrientation,
                    resolvingVolley = resolvingVolley,
                    onSelectShip = { nextShip ->
                        // Selecting the next piece from the dock confirms the previous ship's placement
                        selectedShip = nextShip
                        snapshot.ownShips.find { it.shipType == nextShip }?.let {
                            activeOrientation = it.orientation
                        }
                    },
                    onToggleOrientation = {
                        activeOrientation = if (activeOrientation == FfiOrientation.HORIZONTAL) {
                            FfiOrientation.VERTICAL
                        } else {
                            FfiOrientation.HORIZONTAL
                        }
                        if (session.rotateStagedShipLive(selectedShip)) {
                            audioEngine.playPegClick()
                            snapshot = session.snapshot()
                        }
                    },
                    onDeleteSelected = {
                        session.removeStagedShip(selectedShip)
                        snapshot = session.snapshot()
                    },
                    onAutoPlace = {
                        session.autoPlacePlayerFleet()
                        audioEngine.playPegClick()
                        snapshot = session.snapshot()
                    },
                    onStartBattle = {
                        runCatching { session.startBattle() }.onSuccess {
                            snapshot = session.snapshot()
                        }
                    },
                    onConfirmEndTurn = {
                        if (resolvingVolley || !snapshot.canConfirmTurn) return@BattleHudBottomDock
                        if (activeTransport != ActiveTransport.NONE) {
                            val targets = session.pendingPegCoords()
                            val json = encodeCommitVolleyJson(targets)
                            when (activeTransport) {
                                ActiveTransport.LAN -> lanDiscovery.sendClientJson(json)
                                ActiveTransport.WAN -> wanClient.sendClientJson(json)
                                ActiveTransport.BLUETOOTH -> btTransport.sendClientJson(json)
                                ActiveTransport.NONE -> Unit
                            }
                            return@BattleHudBottomDock
                        }

                        // Single Player atomic turn resolution followed by paced AI volley
                        resolvingVolley = true
                        viewingPlayerImpact = true
                        scope.launch {
                            runCatching { session.confirmPlayerTurn() }.onSuccess { playerRes ->
                                snapshot = session.snapshot()
                                triggerTurnFeedback(playerRes)
                                if (playerRes.winner == null) {
                                    delay(1_450L)
                                    // Transition camera smoothly to Fleet deck before AI salvo arrives
                                    viewingPlayerImpact = false
                                    delay(750L)
                                    runCatching { session.executeAiTurn() }.onSuccess { aiRes ->
                                        snapshot = session.snapshot()
                                        triggerTurnFeedback(aiRes)
                                        delay(1_350L)
                                    }
                                }
                            }
                            viewingPlayerImpact = false
                            resolvingVolley = false
                        }
                    },
                    onPlayAgain = { startFreshSinglePlayer() },
                )
            }
        }
    }

    if (showLobby) {
        val lanHosts by lanDiscovery.hosts.collectAsState()
        LobbySheet(
            statusText = netStatus,
            lanHosts = lanHosts,
            btPeers = btTransport.pairedPeers(),
            onDismiss = { showLobby = false },
            onScanLan = { lanDiscovery.startDiscovery() },
            onJoinLan = { ip, port ->
                activeTransport = ActiveTransport.LAN
                lanDiscovery.connectToHost(ip, port, "Android-Admiral")
                showLobby = false
            },
            onCreateWanRoom = { url ->
                activeTransport = ActiveTransport.WAN
                wanClient.createRoom(url, "Android-Admiral", preferredColor)
                showLobby = false
            },
            onJoinWanRoom = { url, code ->
                activeTransport = ActiveTransport.WAN
                wanClient.joinRoom(url, "Android-Admiral", code)
                showLobby = false
            },
            onHostBluetooth = {
                activeTransport = ActiveTransport.BLUETOOTH
                btTransport.hostRfcomm("Android-Admiral")
                showLobby = false
            },
            onJoinBluetooth = { addr ->
                activeTransport = ActiveTransport.BLUETOOTH
                btTransport.connectToPeer(addr, "Android-Admiral")
                showLobby = false
            },
        )
    }
}
