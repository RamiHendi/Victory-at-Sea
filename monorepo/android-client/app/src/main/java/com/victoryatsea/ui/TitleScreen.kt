package com.victoryatsea.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.uniffi_bridge.FfiAiDifficulty
import uniffi.uniffi_bridge.FfiGameMode
import uniffi.uniffi_bridge.FfiPlayerColor

/**
 * 9:16 Portrait Title & Splash Menu for Battleship: Victory at Sea (v1.0.0-beta).
 */
@Composable
fun TitleScreen(
    selectedColor: FfiPlayerColor,
    selectedDifficulty: FfiAiDifficulty,
    selectedMode: FfiGameMode,
    onSelectColor: (FfiPlayerColor) -> Unit,
    onSelectDifficulty: (FfiAiDifficulty) -> Unit,
    onSelectMode: (FfiGameMode) -> Unit,
    onStartSinglePlayer: () -> Unit,
    onOpenMultiplayer: () -> Unit,
) {
    var showRules by remember { mutableStateOf(false) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    colors = listOf(Color(0xFF07111F), Color(0xFF0E223D), Color(0xFF07101C))
                )
            )
            .padding(horizontal = 24.dp, vertical = 36.dp)
    ) {
        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.SpaceBetween,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = "v1.0.0-beta · 9:16 MOBILE EDITION",
                    color = Color(0xFFF5B841),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 1.6.sp,
                )
                Spacer(Modifier.height(10.dp))
                Text(
                    text = "BATTLESHIP",
                    color = Color.White,
                    fontSize = 40.sp,
                    fontWeight = FontWeight.Black,
                    letterSpacing = 3.sp,
                )
                Text(
                    text = "VICTORY AT SEA",
                    color = Color(0xFF8CC5F2),
                    fontSize = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 4.sp,
                )
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xCC0B182B), RoundedCornerShape(16.dp))
                    .border(1.dp, Color(0x55476B96), RoundedCornerShape(16.dp))
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text("CHOOSE YOUR CONSOLE", color = Color(0xFFA2BBD8), fontSize = 11.sp, fontWeight = FontWeight.Bold)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    ConsoleToggleChip(
                        label = "BLUE CONSOLE",
                        selected = selectedColor == FfiPlayerColor.BLUE,
                        activeColor = Color(0xFF1A56B0),
                        onClick = { onSelectColor(FfiPlayerColor.BLUE) },
                        modifier = Modifier.weight(1f),
                    )
                    ConsoleToggleChip(
                        label = "RED CONSOLE",
                        selected = selectedColor == FfiPlayerColor.RED,
                        activeColor = Color(0xFFB52026),
                        onClick = { onSelectColor(FfiPlayerColor.RED) },
                        modifier = Modifier.weight(1f),
                    )
                }

                Text("BATTLE MODE", color = Color(0xFFA2BBD8), fontSize = 11.sp, fontWeight = FontWeight.Bold)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    ConsoleToggleChip(
                        label = "1. LONG (1/RD)",
                        selected = selectedMode == FfiGameMode.LONG_BATTLE,
                        activeColor = Color(0xFFD98218),
                        onClick = { onSelectMode(FfiGameMode.LONG_BATTLE) },
                        modifier = Modifier.weight(1f),
                    )
                    ConsoleToggleChip(
                        label = "2. QUICK (2/RD)",
                        selected = selectedMode == FfiGameMode.QUICK_BATTLE,
                        activeColor = Color(0xFFD98218),
                        onClick = { onSelectMode(FfiGameMode.QUICK_BATTLE) },
                        modifier = Modifier.weight(1f),
                    )
                }

                Text("AI ADMIRAL DIFFICULTY", color = Color(0xFFA2BBD8), fontSize = 11.sp, fontWeight = FontWeight.Bold)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((diff, diffLabel) in listOf(
                        FfiAiDifficulty.EASY to "EASY",
                        FfiAiDifficulty.MEDIUM to "MEDIUM",
                        FfiAiDifficulty.HARD to "HARD",
                    )) {
                        ConsoleToggleChip(
                            label = diffLabel,
                            selected = selectedDifficulty == diff,
                            activeColor = Color(0xFFD98218),
                            onClick = { onSelectDifficulty(diff) },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }

                Spacer(Modifier.height(4.dp))
                Button(
                    onClick = onStartSinglePlayer,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp),
                    shape = RoundedCornerShape(12.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFE08716)),
                ) {
                    Text("SINGLE PLAYER BATTLE", fontWeight = FontWeight.ExtraBold, fontSize = 15.sp, color = Color.White)
                }

                OutlinedButton(
                    onClick = onOpenMultiplayer,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp),
                    shape = RoundedCornerShape(12.dp),
                ) {
                    Text("MULTIPLAYER · LAN / WAN / BLUETOOTH", fontWeight = FontWeight.Bold, fontSize = 13.sp, color = Color(0xFFCCE2FA))
                }

                OutlinedButton(
                    onClick = { showRules = !showRules },
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text(if (showRules) "HIDE RULES" else "HOW TO PLAY", fontSize = 12.sp, color = Color(0xFF93B3D6))
                }

                if (showRules) {
                    Text(
                        text = "1. Deploy your 5 ships on your empty lower grid (rotate live before picking your next ship).\n" +
                            "2. Each round, tap radar cells to place translucent ghosty-grey pegs (1 in Long Battle, 2 in Quick Battle; tap again to undo).\n" +
                            "3. Press CONFIRM / END TURN to fire and reveal Red Hits or White Misses with ordnance impacts!",
                        color = Color(0xFFC5D7EB),
                        fontSize = 12.sp,
                        lineHeight = 18.sp,
                    )
                }
            }

            Text(
                text = "Cross-Platform Core · Rust UniFFI + Filament 3D",
                color = Color(0xFF6B85A3),
                fontSize = 11.sp,
                textAlign = TextAlign.Center,
            )
        }
    }
}

@Composable
private fun ConsoleToggleChip(
    label: String,
    selected: Boolean,
    activeColor: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Button(
        onClick = onClick,
        modifier = modifier.height(40.dp),
        shape = RoundedCornerShape(9.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = if (selected) activeColor else Color(0xFF14243B),
            contentColor = Color.White,
        ),
    ) {
        Text(label, fontSize = 11.sp, fontWeight = FontWeight.Bold, maxLines = 1)
    }
}
