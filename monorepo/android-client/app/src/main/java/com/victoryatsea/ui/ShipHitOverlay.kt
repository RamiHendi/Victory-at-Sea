package com.victoryatsea.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.uniffi_bridge.FfiShipType

data class ShipHitBannerData(
    val title: String,
    val subtitle: String,
    val shipType: FfiShipType,
    val isSunk: Boolean,
)

/**
 * 3-second auto-fading Ship Hit Declaration overlay displayed strictly after Confirm / End Turn.
 * Shows the struck warship's tactical silhouette alongside its class name and sunk/impact status.
 */
@Composable
fun ShipHitOverlay(
    banner: ShipHitBannerData?,
    modifier: Modifier = Modifier,
) {
    AnimatedVisibility(
        visible = banner != null,
        enter = fadeIn(),
        exit = fadeOut(),
        modifier = modifier,
    ) {
        val data = banner ?: return@AnimatedVisibility
        val accent = if (data.isSunk) Color(0xFFFF453A) else Color(0xFFFF9F1C)
        val panelBg = if (data.isSunk) Color(0xEC380709) else Color(0xE81C0E10)

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp)
                .background(panelBg, RoundedCornerShape(14.dp))
                .border(2.dp, accent, RoundedCornerShape(14.dp))
                .padding(horizontal = 20.dp, vertical = 14.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                text = if (data.isSunk) "VESSEL DESTROYED" else "CONFIRMED ORDNANCE HIT",
                color = accent,
                fontSize = 11.sp,
                fontWeight = FontWeight.ExtraBold,
                letterSpacing = 1.6.sp,
            )
            Spacer(Modifier.height(6.dp))

            // Stylized warship silhouette matching the exact hit ship class
            Canvas(
                modifier = Modifier
                    .fillMaxWidth(0.75f)
                    .height(34.dp)
            ) {
                val w = size.width
                val h = size.height
                val hullPath = Path().apply {
                    moveTo(w * 0.08f, h * 0.62f)
                    lineTo(w * 0.94f, h * 0.62f)
                    lineTo(w * 0.86f, h * 0.88f)
                    lineTo(w * 0.14f, h * 0.88f)
                    close()
                }
                drawPath(hullPath, color = Color(0xFFE7EFF8))

                // Superstructure tailored per ship class
                when (data.shipType) {
                    FfiShipType.CARRIER -> {
                        drawRect(Color(0xFFC5D4E6), Offset(w * 0.05f, h * 0.48f), Size(w * 0.90f, h * 0.14f))
                        drawRect(Color(0xFFFFFFFF), Offset(w * 0.62f, h * 0.16f), Size(w * 0.14f, h * 0.32f))
                    }
                    FfiShipType.SUBMARINE -> {
                        drawRect(Color(0xFFD6E2F0), Offset(w * 0.42f, h * 0.24f), Size(w * 0.16f, h * 0.38f))
                        drawLine(Color(0xFFFFFFFF), Offset(w * 0.50f, h * 0.06f), Offset(w * 0.50f, h * 0.24f), strokeWidth = 4f)
                    }
                    else -> {
                        drawRect(Color(0xFFDCE6F2), Offset(w * 0.36f, h * 0.24f), Size(w * 0.26f, h * 0.38f))
                        drawRect(Color(0xFFFFFFFF), Offset(w * 0.44f, h * 0.10f), Size(w * 0.10f, h * 0.14f))
                    }
                }
            }

            Spacer(Modifier.height(6.dp))
            Text(
                text = data.title,
                color = Color.White,
                fontSize = 22.sp,
                fontWeight = FontWeight.Black,
            )
            Text(
                text = data.subtitle,
                color = Color(0xFFFCC8B8),
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}
