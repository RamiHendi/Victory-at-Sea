package com.victoryatsea.net

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothServerSocket
import android.bluetooth.BluetoothSocket
import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.uniffi_bridge.bincodeServerPayloadToJson
import uniffi.uniffi_bridge.encodeClientHelloJson
import uniffi.uniffi_bridge.jsonToBincodeClientFrame
import java.io.DataInputStream
import java.io.OutputStream
import java.util.UUID

data class PairedBluetoothPeer(
    val name: String,
    val address: String,
)

/**
 * Offline peer-to-peer Bluetooth Classic RFCOMM transport for Android <-> Android and
 * PC <-> Android matches using the documented Victory at Sea SPP Service UUID and
 * 4-byte Big-Endian length-prefixed Bincode envelopes.
 */
class BluetoothTransport(
    context: Context,
    private val scope: CoroutineScope,
    private val onServerJson: (String) -> Unit,
    private val onStatus: (String) -> Unit,
) {
    companion object {
        val SERVICE_UUID: UUID = UUID.fromString("6e400001-b5a3-f393-e0a9-e50e24dcca9e")
        const val SERVICE_NAME = "VictoryAtSea"
        private const val MAX_FRAME_BYTES = 64 * 1024
    }

    private val adapter: BluetoothAdapter? =
        (context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter

    private var ioJob: Job? = null
    private var serverSocket: BluetoothServerSocket? = null
    private var activeSocket: BluetoothSocket? = null
    private var outputStream: OutputStream? = null

    @SuppressLint("MissingPermission")
    fun pairedPeers(): List<PairedBluetoothPeer> {
        val bonded = adapter?.bondedDevices ?: return emptyList()
        return bonded.map { dev: BluetoothDevice ->
            PairedBluetoothPeer(
                name = dev.name ?: "Bluetooth Device",
                address = dev.address,
            )
        }
    }

    @SuppressLint("MissingPermission")
    fun hostRfcomm(playerName: String) {
        disconnect()
        val bt = adapter ?: run {
            onStatus("Bluetooth adapter unavailable")
            return
        }
        onStatus("Advertising Victory at Sea over Bluetooth RFCOMM...")
        ioJob = scope.launch(Dispatchers.IO) {
            runCatching {
                val srv = bt.listenUsingRfcommWithServiceRecord(SERVICE_NAME, SERVICE_UUID)
                serverSocket = srv
                val client = srv.accept()
                srv.close()
                serverSocket = null
                attachSocket(client, playerName)
            }.onFailure { err ->
                onStatus("Bluetooth host error: ${err.message}")
            }
        }
    }

    @SuppressLint("MissingPermission")
    fun connectToPeer(address: String, playerName: String) {
        disconnect()
        val bt = adapter ?: run {
            onStatus("Bluetooth adapter unavailable")
            return
        }
        onStatus("Connecting to Bluetooth peer $address...")
        ioJob = scope.launch(Dispatchers.IO) {
            runCatching {
                val device = bt.getRemoteDevice(address)
                val sock = device.createRfcommSocketToServiceRecord(SERVICE_UUID)
                bt.cancelDiscovery()
                sock.connect()
                attachSocket(sock, playerName)
            }.onFailure { err ->
                onStatus("Bluetooth connect failed: ${err.message}")
            }
        }
    }

    fun sendClientJson(clientMsgJson: String) {
        scope.launch(Dispatchers.IO) {
            runCatching {
                val frame = jsonToBincodeClientFrame(clientMsgJson)
                synchronized(this@BluetoothTransport) {
                    outputStream?.write(frame)
                    outputStream?.flush()
                }
            }.onFailure { err ->
                onStatus("Bluetooth send error: ${err.message}")
            }
        }
    }

    fun disconnect() {
        ioJob?.cancel()
        ioJob = null
        runCatching { serverSocket?.close() }
        runCatching { activeSocket?.close() }
        serverSocket = null
        activeSocket = null
        outputStream = null
    }

    private suspend fun attachSocket(socket: BluetoothSocket, playerName: String) {
        activeSocket = socket
        outputStream = socket.outputStream
        onStatus("Bluetooth RFCOMM link established")
        sendClientJson(encodeClientHelloJson(playerName))

        val input = DataInputStream(socket.inputStream)
        while (scope.isActive && socket.isConnected) {
            val frameLen = input.readInt()
            if (frameLen <= 0 || frameLen > MAX_FRAME_BYTES) break
            val payload = ByteArray(frameLen)
            input.readFully(payload)
            onServerJson(bincodeServerPayloadToJson(payload))
        }
    }
}
