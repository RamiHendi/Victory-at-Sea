package com.victoryatsea.net

import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import uniffi.uniffi_bridge.FfiPlayerColor
import uniffi.uniffi_bridge.bincodeServerPayloadToJson
import uniffi.uniffi_bridge.encodeClientHelloJson
import uniffi.uniffi_bridge.encodeCreateRoomJson
import uniffi.uniffi_bridge.encodeJoinRoomJson
import java.util.concurrent.TimeUnit

/**
 * OkHttp WebSocket client connecting to the zero-database `crates/relay-server` WAN relay
 * using 6-character room codes (e.g., `NAVY-42`).
 */
class WanClient(
    private val onServerJson: (String) -> Unit,
    private val onStatus: (String) -> Unit,
) {
    private val httpClient = OkHttpClient.Builder()
        .pingInterval(20, TimeUnit.SECONDS)
        .connectTimeout(8, TimeUnit.SECONDS)
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .build()

    private var socket: WebSocket? = null

    fun createRoom(relayUrl: String, playerName: String, preferredColor: FfiPlayerColor) {
        connectInternal(relayUrl, playerName) { ws ->
            ws.send(encodeCreateRoomJson(preferredColor))
        }
    }

    fun joinRoom(relayUrl: String, playerName: String, rawCode: String) {
        val normalized = normalizeRoomCode(rawCode)
        connectInternal(relayUrl, playerName) { ws ->
            ws.send(encodeJoinRoomJson(normalized))
        }
    }

    fun sendClientJson(clientMsgJson: String): Boolean {
        return socket?.send(clientMsgJson) ?: false
    }

    fun disconnect() {
        socket?.close(1000, "Client left room")
        socket = null
    }

    private fun connectInternal(
        relayUrl: String,
        playerName: String,
        onReady: (WebSocket) -> Unit,
    ) {
        disconnect()
        onStatus("Connecting to WAN relay...")
        val request = Request.Builder().url(relayUrl).build()
        socket = httpClient.newWebSocket(request, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                onStatus("Connected to WAN relay")
                webSocket.send(encodeClientHelloJson(playerName))
                onReady(webSocket)
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                onServerJson(text)
            }

            override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                runCatching { bincodeServerPayloadToJson(bytes.toByteArray()) }
                    .onSuccess(onServerJson)
                    .onFailure { onStatus("WAN frame decode error: ${it.message}") }
            }

            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                onStatus("WAN relay closing: $reason")
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                onStatus("WAN connection failed: ${t.message}")
            }
        })
    }

    companion object {
        fun normalizeRoomCode(input: String): String {
            val clean = input.filter { it.isLetterOrDigit() }.uppercase()
            return if (clean.length == 6) "${clean.substring(0, 4)}-${clean.substring(4, 6)}" else input.trim().uppercase()
        }
    }
}
