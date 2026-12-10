package com.victoryatsea.render

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import io.github.sceneview.Scene
import io.github.sceneview.math.Position
import io.github.sceneview.math.Rotation
import io.github.sceneview.math.Scale
import io.github.sceneview.node.Node
import io.github.sceneview.rememberCameraNode
import io.github.sceneview.rememberEngine
import io.github.sceneview.rememberMaterialLoader
import io.github.sceneview.rememberNodes
import kotlinx.coroutines.delay
import uniffi.uniffi_bridge.FfiCoord
import uniffi.uniffi_bridge.FfiGamePhase
import uniffi.uniffi_bridge.FfiMatchSnapshot
import uniffi.uniffi_bridge.FfiPegState
import uniffi.uniffi_bridge.FfiPlayerColor
import uniffi.uniffi_bridge.FfiShipType
import uniffi.uniffi_bridge.FfiShotResult
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.sin
import kotlin.random.Random

/** Locked situation-driven 9:16 portrait camera framing presets (manual free-orbit disabled). */
enum class PortraitCameraPreset(val eye: Position, val target: Position) {
    /** Stacked wide portrait view framing both upright radar and lower ocean deck. */
    BATTLE(eye = Position(0f, 3.85f, 6.25f), target = Position(0f, 0.85f, 0.55f)),

    /** Focused on lower ocean grid with forward clearance so rows I-J sit above the thumb dock. */
    FLEET(eye = Position(0f, 4.45f, 4.55f), target = Position(0f, 0.12f, 2.05f)),

    /** Framed directly facing the upright 10x10 tracking radar for comfortable portrait aiming. */
    TARGET(eye = Position(0f, 2.35f, 4.95f), target = Position(0f, 1.65f, -0.15f)),
}

data class PendingBurstRequest(
    val id: Long,
    val result: FfiShotResult,
    val onUprightRadar: Boolean,
    val delayMs: Long,
)

private data class ActiveParticle(
    val node: Node,
    var pos: Position,
    var vel: Position,
    val gravity: Position,
    var age: Float,
    val lifetime: Float,
    val startScale: Float,
    val endScale: Float,
)

/**
 * 9:16 Portrait Filament / SceneView 3D Tabletop Canvas.
 *
 * - Renders only the active player's Blue or Red folding battle console.
 * - Automatically transitions the locked portrait camera by game situation (Setup / Target / Fleet / Battle).
 * - Animates placed warships' 90-degree live rotation smoothly on the deck.
 * - Projects tap coordinates directly onto the lower ocean grid (setup) or upright radar (battle).
 * - Spawns surface- & view-oriented explosion/water-geyser bursts with damped impact recoil shake.
 */
@Composable
fun TabletopScene(
    snapshot: FfiMatchSnapshot,
    cameraPreset: PortraitCameraPreset,
    pendingBursts: List<PendingBurstRequest>,
    onLowerGridTap: (FfiCoord) -> Unit,
    onRadarGridTap: (FfiCoord) -> Unit,
    modifier: Modifier = Modifier,
) {
    val engine = rememberEngine()
    val materialLoader = rememberMaterialLoader(engine)
    val factory = remember(engine, materialLoader) { MeshFactory(engine, materialLoader) }
    val childNodes = rememberNodes()

    // Track persistent ship nodes by ShipType so live 90-degree rotation interpolates smoothly
    val shipNodes = remember { mutableMapOf<FfiShipType, Pair<Node, Float>>() }
    val pegNodes = remember { mutableListOf<Node>() }
    val activeParticles = remember { mutableStateListOf<ActiveParticle>() }
    var consoleNode by remember { mutableStateOf<Pair<FfiPlayerColor, Node>?>(null) }

    var currentEye by remember { mutableStateOf(cameraPreset.eye) }
    var currentTarget by remember { mutableStateOf(cameraPreset.target) }
    var shakeIntensity by remember { mutableStateOf(0f) }
    var shakePhase by remember { mutableStateOf(0f) }

    val cameraNode = rememberCameraNode(engine) {
        position = cameraPreset.eye
        lookAt(cameraPreset.target)
    }

    // 1. Rebuild single Red/Blue console only when player color changes
    LaunchedEffect(snapshot.localColor) {
        consoleNode?.second?.let { childNodes.remove(it) }
        val built = factory.createSingleConsoleNode(snapshot.localColor)
        childNodes.add(built)
        consoleNode = snapshot.localColor to built
    }

    // 2. Sync local fleet ships in-place (preserving node for smooth live rotation damping)
    LaunchedEffect(snapshot.ownShips) {
        val present = snapshot.ownShips.map { it.shipType }.toSet()
        val toRemove = shipNodes.keys.filter { it !in present }
        for (dead in toRemove) {
            shipNodes.remove(dead)?.first?.let { childNodes.remove(it) }
        }
        for (placement in snapshot.ownShips) {
            val (center, targetYaw) = MeshFactory.shipWorldCenterAndYaw(placement)
            val existing = shipNodes[placement.shipType]
            if (existing != null) {
                existing.first.position = center
                shipNodes[placement.shipType] = existing.first to targetYaw
            } else {
                val built = factory.createShipNode(placement)
                childNodes.add(built)
                shipNodes[placement.shipType] = built to targetYaw
            }
        }
    }

    // 3. Sync upright radar pegs (Ghosty-Grey / Red / White) & lower incoming pegs
    LaunchedEffect(snapshot.trackingGrid, snapshot.ownIncomingGrid) {
        pegNodes.forEach { childNodes.remove(it) }
        pegNodes.clear()

        snapshot.trackingGrid.forEachIndexed { idx, state ->
            if (state != FfiPegState.EMPTY) {
                val coord = FfiCoord(row = (idx / 10).toUByte(), col = (idx % 10).toUByte())
                factory.createPegNode(coord, state, onUprightRadar = true)?.let { node ->
                    childNodes.add(node)
                    pegNodes.add(node)
                }
            }
        }
        snapshot.ownIncomingGrid.forEachIndexed { idx, state ->
            if (state != FfiPegState.EMPTY) {
                val coord = FfiCoord(row = (idx / 10).toUByte(), col = (idx % 10).toUByte())
                factory.createPegNode(coord, state, onUprightRadar = false)?.let { node ->
                    childNodes.add(node)
                    pegNodes.add(node)
                }
            }
        }
    }

    // 4. Spawn staggered view-oriented splash / explosion particle bursts
    LaunchedEffect(pendingBursts) {
        for (req in pendingBursts) {
            if (req.delayMs > 0L) delay(req.delayMs)
            val origin = if (req.onUprightRadar) {
                MeshFactory.radarCellWorldPos(req.result.coord)
            } else {
                MeshFactory.lowerCellWorldPos(req.result.coord)
            }

            // Surface-oriented basis: upright radar erupts outward toward camera (+Z tilted);
            // lower ocean deck erupts straight upward (+Y).
            val tiltRad = Math.toRadians(MeshFactory.RADAR_TILT_DEG.toDouble()).toFloat()
            val (normal, tangentU, tangentV) = if (req.onUprightRadar) {
                Triple(
                    Position(0f, -sin(tiltRad), cos(tiltRad)),
                    Position(1f, 0f, 0f),
                    Position(0f, cos(tiltRad), sin(tiltRad)),
                )
            } else {
                Triple(
                    Position(0f, 1f, 0f),
                    Position(1f, 0f, 0f),
                    Position(0f, 0f, 1f),
                )
            }

            val gravity = Position(-normal.x * 3.8f, -normal.y * 3.8f, -normal.z * 3.8f)
            val count = if (req.result.isSunk) 24 else 16
            val coreNode = factory.createImpactParticleNode(req.result.isHit, isCore = true).apply {
                position = origin
            }
            childNodes.add(coreNode)
            activeParticles.add(
                ActiveParticle(
                    node = coreNode,
                    pos = origin,
                    vel = Position(normal.x * 0.45f, normal.y * 0.45f, normal.z * 0.45f),
                    gravity = Position(0f, 0f, 0f),
                    age = 0f,
                    lifetime = if (req.result.isSunk) 0.55f else 0.40f,
                    startScale = 0.55f,
                    endScale = if (req.result.isSunk) 2.5f else 1.8f,
                )
            )

            repeat(count) {
                val angle = Random.nextFloat() * (2f * PI.toFloat())
                val radialX = tangentU.x * cos(angle) + tangentV.x * sin(angle)
                val radialY = tangentU.y * cos(angle) + tangentV.y * sin(angle)
                val radialZ = tangentU.z * cos(angle) + tangentV.z * sin(angle)
                val outSpeed = 1.0f + Random.nextFloat() * 1.6f
                val tanSpeed = 0.35f + Random.nextFloat() * 0.95f

                val pNode = factory.createImpactParticleNode(req.result.isHit, isCore = false).apply {
                    position = origin
                }
                childNodes.add(pNode)
                activeParticles.add(
                    ActiveParticle(
                        node = pNode,
                        pos = origin,
                        vel = Position(
                            normal.x * outSpeed + radialX * tanSpeed,
                            normal.y * outSpeed + radialY * tanSpeed,
                            normal.z * outSpeed + radialZ * tanSpeed,
                        ),
                        gravity = gravity,
                        age = 0f,
                        lifetime = 0.42f + Random.nextFloat() * 0.38f,
                        startScale = 0.75f,
                        endScale = 0.08f,
                    )
                )
            }

            shakeIntensity = maxOf(
                shakeIntensity,
                when {
                    req.result.isSunk -> 0.14f
                    req.result.isHit -> 0.08f
                    else -> 0.035f
                }
            )
        }
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .pointerInput(snapshot.phase, snapshot.activeTurn, cameraPreset) {
                detectTapGestures { offset ->
                    val nx = (offset.x / size.width.coerceAtLeast(1))
                    val ny = (offset.y / size.height.coerceAtLeast(1))
                    // Map normalized portrait viewport tap to the active 10x10 grid bounds
                    when (snapshot.phase) {
                        FfiGamePhase.FLEET_PLACEMENT -> {
                            mapPortraitTapToCoord(nx, ny, minX = 0.08f, maxX = 0.92f, minY = 0.24f, maxY = 0.74f)
                                ?.let(onLowerGridTap)
                        }
                        FfiGamePhase.IN_PROGRESS -> {
                            mapPortraitTapToCoord(nx, ny, minX = 0.08f, maxX = 0.92f, minY = 0.18f, maxY = 0.68f)
                                ?.let(onRadarGridTap)
                        }
                        FfiGamePhase.FINISHED -> Unit
                    }
                }
            }
    ) {
        Scene(
            modifier = Modifier.fillMaxSize(),
            engine = engine,
            materialLoader = materialLoader,
            cameraNode = cameraNode,
            cameraManipulator = null, // Locked situation-driven camera: disable manual orbit/zoom
            childNodes = childNodes,
            onFrame = { frameTimeNanos ->
                val dt = 0.016f
                val camAlpha = 1f - exp(-6.0f * dt)
                currentEye = lerpPos(currentEye, cameraPreset.eye, camAlpha)
                currentTarget = lerpPos(currentTarget, cameraPreset.target, camAlpha)

                var finalEye = currentEye
                var finalTarget = currentTarget
                if (shakeIntensity > 0.001f) {
                    shakePhase += dt * 42f
                    val sx = sin(shakePhase * 1.13f) * shakeIntensity
                    val sy = cos(shakePhase * 1.79f) * shakeIntensity * 0.72f
                    finalEye = Position(finalEye.x + sx, finalEye.y + sy, finalEye.z)
                    finalTarget = Position(finalTarget.x + sx * 0.4f, finalTarget.y + sy * 0.4f, finalTarget.z)
                    shakeIntensity *= exp(-10.5f * dt)
                }
                cameraNode.position = finalEye
                cameraNode.lookAt(finalTarget)

                // Smooth live 90-degree rotation for ships on the setup deck
                val shipAlpha = 1f - exp(-15.0f * dt)
                for ((node, targetYaw) in shipNodes.values) {
                    val curY = node.rotation.y
                    val nextY = curY + (targetYaw - curY) * shipAlpha
                    node.rotation = Rotation(0f, nextY, 0f)
                }

                // Step active surface-oriented impact particles
                val iter = activeParticles.iterator()
                while (iter.hasNext()) {
                    val p = iter.next()
                    p.age += dt
                    if (p.age >= p.lifetime) {
                        childNodes.remove(p.node)
                        iter.remove()
                    } else {
                        val t = (p.age / p.lifetime).coerceIn(0f, 1f)
                        p.vel = Position(
                            p.vel.x + p.gravity.x * dt,
                            p.vel.y + p.gravity.y * dt,
                            p.vel.z + p.gravity.z * dt,
                        )
                        p.pos = Position(
                            p.pos.x + p.vel.x * dt,
                            p.pos.y + p.vel.y * dt,
                            p.pos.z + p.vel.z * dt,
                        )
                        val s = p.startScale + (p.endScale - p.startScale) * t
                        p.node.position = p.pos
                        p.node.scale = Scale(s.coerceAtLeast(0.02f))
                    }
                }
                @Suppress("UNUSED_EXPRESSION")
                frameTimeNanos
            },
        )
    }
}

private fun lerpPos(a: Position, b: Position, t: Float): Position =
    Position(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)

private fun mapPortraitTapToCoord(
    nx: Float,
    ny: Float,
    minX: Float,
    maxX: Float,
    minY: Float,
    maxY: Float,
): FfiCoord? {
    if (nx !in minX..maxX || ny !in minY..maxY) return null
    val col = floor(((nx - minX) / (maxX - minX)) * 10f).toInt().coerceIn(0, 9)
    val row = floor(((ny - minY) / (maxY - minY)) * 10f).toInt().coerceIn(0, 9)
    return FfiCoord(row = row.toUByte(), col = col.toUByte())
}
