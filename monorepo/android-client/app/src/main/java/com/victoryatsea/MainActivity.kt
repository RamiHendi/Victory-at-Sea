package com.victoryatsea

import android.annotation.SuppressLint
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.lifecycleScope
import androidx.webkit.WebViewAssetLoader
import com.victoryatsea.net.BluetoothTransport
import com.victoryatsea.net.LanDiscovery
import com.victoryatsea.net.WanClient
import org.json.JSONArray
import org.json.JSONObject
import uniffi.uniffi_bridge.FfiPlayerColor

/**
 * Edge-to-edge 9:16 portrait host Activity running the full hardware-accelerated WebGL2
 * Battleship: Victory at Sea 3D Tabletop game offline from bundled APK assets via
 * WebViewAssetLoader, with a native Kotlin bridge to LAN, WAN, and Bluetooth transports.
 */
class MainActivity : ComponentActivity() {

    private lateinit var webView: WebView
    private lateinit var lanDiscovery: LanDiscovery
    private lateinit var wanClient: WanClient
    private lateinit var btTransport: BluetoothTransport

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
        )
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            isAppearanceLightStatusBars = false
            isAppearanceLightNavigationBars = false
        }

        val emitServerJson: (String) -> Unit = { payload ->
            dispatchNativeEvent("serverMessage", payload)
        }
        val emitStatus: (String) -> Unit = { status ->
            dispatchNativeEvent("netStatus", JSONObject.quote(status))
        }

        lanDiscovery = LanDiscovery(this, lifecycleScope, emitServerJson, emitStatus)
        wanClient = WanClient(emitServerJson, emitStatus)
        btTransport = BluetoothTransport(this, lifecycleScope, emitServerJson, emitStatus)

        val assetLoader = WebViewAssetLoader.Builder()
            .addPathHandler("/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()

        webView = WebView(this).apply {
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
            setBackgroundColor(Color.parseColor("#07101C"))
            overScrollMode = View.OVER_SCROLL_NEVER
            isHorizontalScrollBarEnabled = false
            isVerticalScrollBarEnabled = false
            setLayerType(View.LAYER_TYPE_HARDWARE, null)

            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                mediaPlaybackRequiresUserGesture = false
                useWideViewPort = true
                loadWithOverviewMode = true
                setSupportZoom(false)
                builtInZoomControls = false
                displayZoomControls = false
                allowFileAccess = false
                allowContentAccess = false
                mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            }

            addJavascriptInterface(NativeBridge(), "VictoryAtSeaNative")
            webChromeClient = WebChromeClient()
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(
                    view: WebView,
                    request: WebResourceRequest,
                ): WebResourceResponse? {
                    val url = request.url
                    if (url.host == WebViewAssetLoader.DEFAULT_DOMAIN) {
                        val response = assetLoader.shouldInterceptRequest(url)
                        if (response != null) return response
                        if (url.path.isNullOrEmpty() || url.path == "/") {
                            return assetLoader.shouldInterceptRequest(
                                Uri.parse("https://${WebViewAssetLoader.DEFAULT_DOMAIN}/index.html")
                            )
                        }
                    }
                    return null
                }
            }
        }

        setContentView(webView)
        webView.loadUrl("https://${WebViewAssetLoader.DEFAULT_DOMAIN}/index.html")

        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    if (webView.canGoBack()) {
                        webView.goBack()
                    } else {
                        isEnabled = false
                        onBackPressedDispatcher.onBackPressed()
                    }
                }
            },
        )
    }

    override fun onResume() {
        super.onResume()
        if (::webView.isInitialized) {
            webView.onResume()
            webView.resumeTimers()
        }
    }

    override fun onPause() {
        if (::webView.isInitialized) {
            webView.onPause()
            webView.pauseTimers()
        }
        super.onPause()
    }

    override fun onDestroy() {
        if (::lanDiscovery.isInitialized) lanDiscovery.disconnect()
        if (::wanClient.isInitialized) wanClient.disconnect()
        if (::btTransport.isInitialized) btTransport.disconnect()
        if (::webView.isInitialized) {
            webView.stopLoading()
            webView.destroy()
        }
        super.onDestroy()
    }

    private fun dispatchNativeEvent(name: String, jsonLiteral: String) {
        if (!::webView.isInitialized) return
        val script = "window.dispatchEvent(new CustomEvent('victoryatsea:$name',{detail:$jsonLiteral}));"
        runOnUiThread {
            webView.evaluateJavascript(script, null)
        }
    }

    inner class NativeBridge {
        @JavascriptInterface
        fun scanLan() = lanDiscovery.startDiscovery()

        @JavascriptInterface
        fun joinLan(ip: String, port: Int, playerName: String) =
            lanDiscovery.connectToHost(ip, port, playerName)

        @JavascriptInterface
        fun createWanRoom(relayUrl: String, playerName: String, color: String) {
            val ffiColor = if (color.equals("Red", ignoreCase = true)) {
                FfiPlayerColor.RED
            } else {
                FfiPlayerColor.BLUE
            }
            wanClient.createRoom(relayUrl, playerName, ffiColor)
        }

        @JavascriptInterface
        fun joinWanRoom(relayUrl: String, playerName: String, code: String) =
            wanClient.joinRoom(relayUrl, playerName, code)

        @JavascriptInterface
        fun hostBluetooth(playerName: String) = btTransport.hostRfcomm(playerName)

        @JavascriptInterface
        fun joinBluetooth(address: String, playerName: String) =
            btTransport.connectToPeer(address, playerName)

        @JavascriptInterface
        fun getPairedBluetoothPeersJson(): String {
            val arr = JSONArray()
            for (peer in btTransport.pairedPeers()) {
                arr.put(JSONObject().put("name", peer.name).put("address", peer.address))
            }
            return arr.toString()
        }

        @JavascriptInterface
        fun disconnectAll() {
            lanDiscovery.disconnect()
            wanClient.disconnect()
            btTransport.disconnect()
        }
    }
}
