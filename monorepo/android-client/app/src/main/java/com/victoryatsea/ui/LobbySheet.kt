package com.victoryatsea.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.victoryatsea.net.DiscoveredLanRoom
import com.victoryatsea.net.PairedBluetoothPeer

private enum class LobbyTab { LAN, WAN, BLUETOOTH }

/**
 * 9:16 Portrait Multiplayer Lobby Bottom Sheet supporting:
 * - LAN 1-click Wi-Fi auto-discovery + manual IP:Port fallback
 * - WAN 6-character room code creation & joining (`crates/relay-server`)
 * - Offline Bluetooth Classic RFCOMM peer picker
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LobbySheet(
    statusText: String,
    lanHosts: List<DiscoveredLanRoom>,
    btPeers: List<PairedBluetoothPeer>,
    onDismiss: () -> Unit,
    onScanLan: () -> Unit,
    onJoinLan: (String, Int) -> Unit,
    onCreateWanRoom: (String) -> Unit,
    onJoinWanRoom: (String, String) -> Unit,
    onHostBluetooth: () -> Unit,
    onJoinBluetooth: (String) -> Unit,
) {
    var activeTab by remember { mutableStateOf(LobbyTab.LAN) }
    var relayUrl by remember { mutableStateOf("ws://192.168.1.10:7878/ws") }
    var roomCode by remember { mutableStateOf("") }
    var manualIp by remember { mutableStateOf("192.168.1.10:47879") }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF0A1628),
        contentColor = Color.White,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("MULTIPLAYER LOBBY", fontSize = 20.sp, fontWeight = FontWeight.Black, color = Color.White)
            Text(statusText, fontSize = 12.sp, color = Color(0xFF9AC2EA))

            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (tab in LobbyTab.entries) {
                    Button(
                        onClick = { activeTab = tab },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(8.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = if (activeTab == tab) Color(0xFFE08716) else Color(0xFF152742)
                        ),
                    ) {
                        Text(tab.name, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }

            when (activeTab) {
                LobbyTab.LAN -> {
                    Button(
                        onClick = onScanLan,
                        modifier = Modifier.fillMaxWidth(),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF1C5A9E)),
                    ) {
                        Text("SCAN LOCAL WI-FI LOBBIES", fontWeight = FontWeight.Bold)
                    }

                    if (lanHosts.isEmpty()) {
                        Text("No LAN hosts discovered yet. Tap Scan or enter Host IP:Port below.", fontSize = 12.sp, color = Color(0xFF8AA4C2))
                    } else {
                        lanHosts.forEach { host ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .background(Color(0xFF11223B), RoundedCornerShape(10.dp))
                                    .border(1.dp, Color(0x55476B96), RoundedCornerShape(10.dp))
                                    .padding(10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column {
                                    Text(host.hostName, fontWeight = FontWeight.Bold, fontSize = 13.sp)
                                    Text("${host.hostIp}:${host.tcpPort} · ${host.hostColor}", fontSize = 11.sp, color = Color(0xFF8CB4DE))
                                }
                                Button(onClick = { onJoinLan(host.hostIp, host.tcpPort) }) {
                                    Text("JOIN", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                }
                            }
                        }
                    }

                    OutlinedTextField(
                        value = manualIp,
                        onValueChange = { manualIp = it },
                        label = { Text("Manual LAN IP:Port") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        onClick = {
                            val parts = manualIp.trim().split(":")
                            val ip = parts.firstOrNull().orEmpty()
                            val port = parts.getOrNull(1)?.toIntOrNull() ?: 47879
                            if (ip.isNotBlank()) onJoinLan(ip, port)
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("CONNECT DIRECT IP")
                    }
                }

                LobbyTab.WAN -> {
                    OutlinedTextField(
                        value = relayUrl,
                        onValueChange = { relayUrl = it },
                        label = { Text("WAN Relay WebSocket URL") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        onClick = { onCreateWanRoom(relayUrl.trim()) },
                        modifier = Modifier.fillMaxWidth(),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF1E7A4E)),
                    ) {
                        Text("CREATE 6-CHAR ROOM CODE", fontWeight = FontWeight.Bold)
                    }
                    OutlinedTextField(
                        value = roomCode,
                        onValueChange = { roomCode = it.uppercase() },
                        label = { Text("Enter Room Code (e.g. NAVY-42)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        onClick = { if (roomCode.isNotBlank()) onJoinWanRoom(relayUrl.trim(), roomCode) },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("JOIN WAN ROOM", fontWeight = FontWeight.Bold)
                    }
                }

                LobbyTab.BLUETOOTH -> {
                    Button(
                        onClick = onHostBluetooth,
                        modifier = Modifier.fillMaxWidth(),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF28559A)),
                    ) {
                        Text("HOST BLUETOOTH RFCOMM MATCH", fontWeight = FontWeight.Bold)
                    }
                    if (btPeers.isEmpty()) {
                        Text("Pair with an opponent's PC or Android device in System Bluetooth settings first.", fontSize = 12.sp, color = Color(0xFF8AA4C2))
                    } else {
                        btPeers.forEach { peer ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .background(Color(0xFF11223B), RoundedCornerShape(10.dp))
                                    .padding(10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column {
                                    Text(peer.name, fontWeight = FontWeight.Bold, fontSize = 13.sp)
                                    Text(peer.address, fontSize = 11.sp, color = Color(0xFF8CB4DE))
                                }
                                Button(onClick = { onJoinBluetooth(peer.address) }) {
                                    Text("CONNECT", fontSize = 11.sp)
                                }
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(16.dp))
        }
    }
}
