package com.victoryatsea.net

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject
import uniffi.uniffi_bridge.bincodeServerPayloadToJson
import uniffi.uniffi_bridge.encodeClientHelloJson
import uniffi.uniffi_bridge.jsonToBincodeClientFrame
import java.io.DataInputStream
import java.io.OutputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetSocketAddress
import java.net.Socket

data class DiscoveredLanRoom(
    val hostName: String,
    val hostIp: String,
    val tcpPort: Int,
    val hostColor: String,
    val appVersion: String,
)

/**
 * Zero-configuration Wi-Fi LAN discovery (`NsdManager` `_victoryatsea._tcp.` + UDP 47878 beacon)
 * and direct length-prefixed Bincode TCP peer transport compatible with `crates/pc-client`.
 */
class LanDiscovery(
    context: Context,
    private val scope: CoroutineScope,
    private val onServerJson: (String) -> Unit,
    private val onStatus: (String) -> Unit,
) {
    companion object {
        const val UDP_DISCOVERY_PORT = 47878
        const val NSD_SERVICE_TYPE = "_victoryatsea._tcp."
        private const val MAX_FRAME_BYTES = 64 * 1024
    }

    private val nsdManager = context.getSystemService(Context.NSD_SERVICE) as? NsdManager
    private val _hosts = MutableStateFlow<List<DiscoveredLanRoom>>(emptyList())
    val hosts: StateFlow<List<DiscoveredLanRoom>> = _hosts

    private var scanJob: Job? = null
    private var tcpJob: Job? = null
    private var activeSocket: Socket? = null
    private var outputStream: OutputStream? = null
    private var nsdListener: NsdManager.DiscoveryListener? = null

    fun startDiscovery() {
        stopDiscovery()
        _hosts.value = emptyList()
        onStatus("Scanning local Wi-Fi for Victory at Sea lobbies...")

        // 1. UDP broadcast beacon listener (port 47878)
        scanJob = scope.launch(Dispatchers.IO) {
            runCatching {
                DatagramSocket(UDP_DISCOVERY_PORT).use { socket ->
                    socket.soTimeout = 1500
                    val buf = ByteArray(2048)
                    val deadline = System.currentTimeMillis() + 8_000L
                    while (isActive && System.currentTimeMillis() < deadline) {
                        val packet = DatagramPacket(buf, buf.size)
                        runCatching { socket.receive(packet) }.onSuccess {
                            val raw = String(packet.data, 0, packet.length, Charsets.UTF_8)
                            val json = JSONObject(raw)
                            if (json.optString("magic") == "VAS1") {
                                val room = DiscoveredLanRoom(
                                    hostName = json.optString("host_name", "LAN Host"),
                                    hostIp = packet.address.hostAddress ?: return@onSuccess,
                                    tcpPort = json.optInt("tcp_port", 47879),
                                    hostColor = json.optString("host_color", "Blue"),
                                    appVersion = json.optString("app_version", "1.0.0-beta"),
                                )
                                addHost(room)
                            }
                        }
                    }
                }
            }.onFailure { err ->
                onStatus("LAN UDP scan error: ${err.message}")
            }
        }

        // 2. Android NsdManager mDNS fallback discovery
        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(regType: String) = Unit
            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                @Suppress("DEPRECATION")
                nsdManager?.resolveService(serviceInfo, object : NsdManager.ResolveListener {
                    override fun onResolveFailed(si: NsdServiceInfo, errorCode: Int) = Unit
                    override fun onServiceResolved(si: NsdServiceInfo) {
                        @Suppress("DEPRECATION")
                        val ip = si.host?.hostAddress ?: return
                        addHost(
                            DiscoveredLanRoom(
                                hostName = si.serviceName.removePrefix("VictoryAtSea-"),
                                hostIp = ip,
                                tcpPort = si.port,
                                hostColor = "Blue",
                                appVersion = "1.0.0-beta",
                            )
                        )
                    }
                })
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) = Unit
            override fun onDiscoveryStopped(serviceType: String) = Unit
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
        }
        nsdListener = listener
        runCatching {
            nsdManager?.discoverServices(NSD_SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
        }
    }

    fun stopDiscovery() {
        scanJob?.cancel()
        scanJob = null
        nsdListener?.let { listener ->
            runCatching { nsdManager?.stopServiceDiscovery(listener) }
        }
        nsdListener = null
    }

    /** Connects directly to a LAN TCP host using 4-byte Big-Endian Bincode frames. */
    fun connectToHost(hostIp: String, tcpPort: Int, playerName: String) {
        disconnect()
        onStatus("Connecting to LAN host $hostIp:$tcpPort...")

        tcpJob = scope.launch(Dispatchers.IO) {
            runCatching {
                val socket = Socket()
                socket.connect(InetSocketAddress(hostIp, tcpPort), 5_000)
                activeSocket = socket
                outputStream = socket.getOutputStream()
                onStatus("Connected to LAN host $hostIp:$tcpPort")

                // Send Hello handshake frame via UniFFI Bincode encoder
                val helloJson = encodeClientHelloJson(playerName)
                sendClientJson(helloJson)

                val input = DataInputStream(socket.getInputStream())
                while (isActive && !socket.isClosed) {
                    val frameLen = input.readInt()
                    if (frameLen <= 0 || frameLen > MAX_FRAME_BYTES) break
                    val payload = ByteArray(frameLen)
                    input.readFully(payload)
                    val serverJson = bincodeServerPayloadToJson(payload)
                    onServerJson(serverJson)
                }
            }.onFailure { err ->
                onStatus("LAN connection closed: ${err.message}")
            }
        }
    }

    fun sendClientJson(clientMsgJson: String) {
        scope.launch(Dispatchers.IO) {
            runCatching {
                val frame = jsonToBincodeClientFrame(clientMsgJson)
                synchronized(this@LanDiscovery) {
                    outputStream?.write(frame)
                    outputStream?.flush()
                }
            }.onFailure { err ->
                onStatus("LAN send error: ${err.message}")
            }
        }
    }

    fun disconnect() {
        stopDiscovery()
        tcpJob?.cancel()
        tcpJob = null
        runCatching { activeSocket?.close() }
        activeSocket = null
        outputStream = null
    }

    private fun addHost(room: DiscoveredLanRoom) {
        val current = _hosts.value
        if (current.none { it.hostIp == room.hostIp && it.tcpPort == room.tcpPort }) {
            _hosts.value = current + room
            onStatus("Found ${_hosts.value.size} LAN lobby(s)")
        }
    }
}
