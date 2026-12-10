package com.victoryatsea.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.uniffi_bridge.FfiGamePhase
import uniffi.uniffi_bridge.FfiMatchSnapshot
import uniffi.uniffi_bridge.FfiOrientation
import uniffi.uniffi_bridge.FfiPlayerColor
import uniffi.uniffi_bridge.FfiShipType

private data class ShipDockSpec(val type: FfiShipType, val shortLabel: String, val length: Int)

private val ALL_SHIPS = listOf(
    ShipDockSpec(FfiShipType.CARRIER, "CARR", 5),
    ShipDockSpec(FfiShipType.BATTLESHIP, "BATT", 4),
    ShipDockSpec(FfiShipType.CRUISER, "CRUI", 3),
    ShipDockSpec(FfiShipType.SUBMARINE, "SUBM", 3),
    ShipDockSpec(FfiShipType.DESTROYER, "DEST", 2),
)

/**
 * Compact thumb-friendly 9:16 portrait Battle & Setup HUD.
 *
 * Setup Dock Layout (keeps bottom ocean grid rows I-J completely unobstructed):
 * - Top Row: Horizontally scrollable miniature ship piece preview strip
 * - Bottom Row: Single compact row with Horiz/Vert, Delete, Auto, and 0/5 Placed / Start Battle
 */
@Composable
fun BattleHudTopBar(
    snapshot: FfiMatchSnapshot,
    isMuted: Boolean,
    statusMessage: String,
    onToggleMute: () -> Unit,
    onOpenLobby: () -> Unit,
    onExitToTitle: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp, vertical = 8.dp)
            .background(Color(0xDD081324), RoundedCornerShape(12.dp))
            .border(1.dp, Color(0x55476B96), RoundedCornerShape(12.dp))
            .padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            val colorLabel = if (snapshot.localColor == FfiPlayerColor.BLUE) "BLUE" else "RED"
            Text(
                text = "TURN ${snapshot.turnNumber} · $colorLabel CONSOLE",
                color = Color(0xFFF5B841),
                fontSize = 11.sp,
                fontWeight = FontWeight.ExtraBold,
            )
            Text(
                text = statusMessage,
                color = Color(0xFFD6E4F5),
                fontSize = 11.sp,
                maxLines = 1,
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            MiniTopBtn(if (isMuted) "MUTE" else "SFX", onToggleMute)
            MiniTopBtn("NET", onOpenLobby)
            MiniTopBtn("MENU", onExitToTitle)
        }
    }
}

@Composable
fun BattleHudBottomDock(
    snapshot: FfiMatchSnapshot,
    selectedShip: FfiShipType,
    activeOrientation: FfiOrientation,
    resolvingVolley: Boolean,
    onSelectShip: (FfiShipType) -> Unit,
    onToggleOrientation: () -> Unit,
    onDeleteSelected: () -> Unit,
    onAutoPlace: () -> Unit,
    onStartBattle: () -> Unit,
    onConfirmEndTurn: () -> Unit,
    onPlayAgain: () -> Unit,
) {
    when (snapshot.phase) {
        FfiGamePhase.FLEET_PLACEMENT -> {
            val placedTypes = snapshot.ownShips.map { it.shipType }.toSet()
            val allPlaced = placedTypes.size == 5

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 8.dp)
                    .background(Color(0xE6081222), RoundedCornerShape(14.dp))
                    .border(1.dp, Color(0x66496F9C), RoundedCornerShape(14.dp))
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                // Top Row: Horizontally scrollable miniature ship pieces
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                ) {
                    for (spec in ALL_SHIPS) {
                        val shipType = spec.type
                        val len = spec.length
                        val isSelected = shipType == selectedShip
                        val isPlaced = shipType in placedTypes
                        val borderColor = when {
                            isSelected -> Color(0xFFF7C331)
                            isPlaced -> Color(0xFF2CC98F)
                            else -> Color(0x5552739A)
                        }
                        val bgColor = when {
                            isSelected -> Color(0xFF1C2D47)
                            isPlaced -> Color(0xFF0E2C29)
                            else -> Color(0xFF101D32)
                        }

                        Column(
                            modifier = Modifier
                                .background(bgColor, RoundedCornerShape(9.dp))
                                .border(1.5.dp, borderColor, RoundedCornerShape(9.dp))
                                .clickable { onSelectShip(shipType) }
                                .padding(horizontal = 9.dp, vertical = 6.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                                repeat(len) {
                                    Box(
                                        modifier = Modifier
                                            .width(10.dp)
                                            .height(5.dp)
                                            .background(
                                                if (isPlaced) Color(0xFF63E6B4) else Color(0xFFB4C5D9),
                                                RoundedCornerShape(2.dp),
                                            )
                                    )
                                }
                            }
                            Text(
                                text = "${spec.shortLabel} ($len)",
                                color = Color.White,
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }
                }

                // Bottom Row: Single compact row (Horiz/Vert, Delete, Auto, 0/5 Placed / Start)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CompactDockBtn(
                        label = if (activeOrientation == FfiOrientation.HORIZONTAL) "HORIZ" else "VERT",
                        bg = Color(0xFF1E3A5F),
                        onClick = onToggleOrientation,
                        modifier = Modifier.weight(1f),
                    )
                    CompactDockBtn(
                        label = "DEL",
                        bg = Color(0xFF5C2228),
                        onClick = onDeleteSelected,
                        modifier = Modifier.weight(0.8f),
                    )
                    CompactDockBtn(
                        label = "AUTO",
                        bg = Color(0xFF1B4B59),
                        onClick = onAutoPlace,
                        modifier = Modifier.weight(0.9f),
                    )
                    CompactDockBtn(
                        label = if (allPlaced) "START" else "${placedTypes.size}/5",
                        bg = if (allPlaced) Color(0xFF1D7A4C) else Color(0xFF283447),
                        enabled = allPlaced,
                        onClick = onStartBattle,
                        modifier = Modifier.weight(1.25f),
                    )
                }
            }
        }

        FfiGamePhase.IN_PROGRESS -> {
            val isMyTurn = snapshot.activeTurn == snapshot.localPlayer && !resolvingVolley
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 10.dp)
                    .background(Color(0xEB081222), RoundedCornerShape(14.dp))
                    .border(1.dp, Color(0x88E5A230), RoundedCornerShape(14.dp))
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = if (isMyTurn) "PEGS PLACED: ${snapshot.pendingCount} / ${snapshot.requiredShots}" else "INCOMING VOLLEY",
                        color = Color(0xFFF7C331),
                        fontSize = 13.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    Text(
                        text = if (isMyTurn) "Tap radar to place or undo ghosty-grey pegs" else "Watching your fleet deck...",
                        color = Color(0xFFBBD0E8),
                        fontSize = 11.sp,
                    )
                }
                Button(
                    onClick = onConfirmEndTurn,
                    enabled = snapshot.canConfirmTurn && isMyTurn,
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = Color(0xFFE07A14),
                        disabledContainerColor = Color(0xFF263347),
                    ),
                ) {
                    Text("CONFIRM", fontWeight = FontWeight.ExtraBold, fontSize = 12.sp, color = Color.White)
                }
            }
        }

        FfiGamePhase.FINISHED -> {
            val won = snapshot.winner == snapshot.localPlayer
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 12.dp)
                    .background(Color(0xEE0A1526), RoundedCornerShape(14.dp))
                    .border(1.5.dp, if (won) Color(0xFF2CD191) else Color(0xFFE03E3E), RoundedCornerShape(14.dp))
                    .padding(14.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = if (won) "VICTORY AT SEA!" else "FLEET LOST",
                    color = if (won) Color(0xFF5EF0B7) else Color(0xFFFF7B7B),
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Black,
                )
                Button(
                    onClick = onPlayAgain,
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFE08716)),
                ) {
                    Text("PLAY AGAIN", fontWeight = FontWeight.ExtraBold, color = Color.White)
                }
            }
        }
    }
}

@Composable
private fun MiniTopBtn(label: String, onClick: () -> Unit) {
    Button(
        onClick = onClick,
        modifier = Modifier.height(30.dp),
        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
        shape = RoundedCornerShape(7.dp),
        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF172A44)),
    ) {
        Text(label, fontSize = 10.sp, fontWeight = FontWeight.Bold, color = Color.White)
    }
}

@Composable
private fun CompactDockBtn(
    label: String,
    bg: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Button(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.height(36.dp),
        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp),
        shape = RoundedCornerShape(8.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = bg,
            disabledContainerColor = Color(0xFF1F2B3D),
            contentColor = Color.White,
        ),
    ) {
        Text(label, fontSize = 11.sp, fontWeight = FontWeight.ExtraBold, maxLines = 1)
    }
}
