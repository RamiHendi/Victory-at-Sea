package com.victoryatsea.render

import androidx.compose.ui.graphics.Color
import com.google.android.filament.Engine
import com.google.android.filament.MaterialInstance
import io.github.sceneview.loaders.MaterialLoader
import io.github.sceneview.math.Position
import io.github.sceneview.math.Rotation
import io.github.sceneview.math.Scale
import io.github.sceneview.math.Size
import io.github.sceneview.node.CubeNode
import io.github.sceneview.node.CylinderNode
import io.github.sceneview.node.Node
import io.github.sceneview.node.SphereNode
import uniffi.uniffi_bridge.FfiCoord
import uniffi.uniffi_bridge.FfiOrientation
import uniffi.uniffi_bridge.FfiPegState
import uniffi.uniffi_bridge.FfiPlayerColor
import uniffi.uniffi_bridge.FfiShipPlacement
import uniffi.uniffi_bridge.FfiShipType
import kotlin.math.cos
import kotlin.math.sin

/**
 * Procedural Filament / SceneView 3D asset factory for the 9:16 portrait tabletop console.
 * Produces classic matte anti-glare Red or Blue hinged battle cases, sculpted 5-ship warships,
 * translucent ghosty-grey / solid Red / solid White pegs, and view-oriented burst particles.
 */
class MeshFactory(
    private val engine: Engine,
    private val materialLoader: MaterialLoader,
) {
    companion object {
        const val GRID_SIZE = 10
        const val CELL_SIZE = 0.28f
        const val GRID_SPAN = CELL_SIZE * GRID_SIZE

        // Lower horizontal ocean grid center in world space (stacked vertically for 9:16 portrait)
        val LOWER_GRID_ORIGIN = Position(0f, 0.12f, 1.55f)

        // Hinge line where the upright targeting radar lid meets the lower ocean tray
        val RADAR_HINGE_ORIGIN = Position(0f, 0.18f, -0.15f)
        const val RADAR_TILT_DEG = -8.5f
        val RADAR_LOCAL_CENTER = Position(0f, 1.65f, 0.10f)

        fun lowerCellWorldPos(coord: FfiCoord): Position {
            val half = (GRID_SIZE - 1) * 0.5f
            val x = (coord.col.toFloat() - half) * CELL_SIZE
            val z = (coord.row.toFloat() - half) * CELL_SIZE
            return Position(LOWER_GRID_ORIGIN.x + x, LOWER_GRID_ORIGIN.y, LOWER_GRID_ORIGIN.z + z)
        }

        fun radarCellWorldPos(coord: FfiCoord): Position {
            val half = (GRID_SIZE - 1) * 0.5f
            val localX = (coord.col.toFloat() - half) * CELL_SIZE
            val localY = (half - coord.row.toFloat()) * CELL_SIZE
            val tiltRad = Math.toRadians(RADAR_TILT_DEG.toDouble()).toFloat()
            val ly = RADAR_LOCAL_CENTER.y + localY
            val lz = RADAR_LOCAL_CENTER.z
            val wy = RADAR_HINGE_ORIGIN.y + ly * cos(tiltRad) - lz * sin(tiltRad)
            val wz = RADAR_HINGE_ORIGIN.z + ly * sin(tiltRad) + lz * cos(tiltRad)
            return Position(RADAR_HINGE_ORIGIN.x + localX, wy, wz)
        }

        fun shipLength(type: FfiShipType): Int = when (type) {
            FfiShipType.CARRIER -> 5
            FfiShipType.BATTLESHIP -> 4
            FfiShipType.CRUISER -> 3
            FfiShipType.SUBMARINE -> 3
            FfiShipType.DESTROYER -> 2
        }

        fun shipWorldCenterAndYaw(placement: FfiShipPlacement): Pair<Position, Float> {
            val len = shipLength(placement.shipType)
            val originPos = lowerCellWorldPos(placement.origin)
            val offset = (len - 1) * 0.5f * CELL_SIZE
            return when (placement.orientation) {
                FfiOrientation.HORIZONTAL -> Position(originPos.x + offset, originPos.y + 0.02f, originPos.z) to 0f
                FfiOrientation.VERTICAL -> Position(originPos.x, originPos.y + 0.02f, originPos.z + offset) to -90f
            }
        }
    }

    // Shared anti-glare PBR materials
    val hullGreyMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xFF8F98A3),
        metallic = 0.25f,
        roughness = 0.56f,
        reflectance = 0.25f,
    )
    val deckDarkMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xFF3E4752),
        metallic = 0.16f,
        roughness = 0.76f,
        reflectance = 0.15f,
    )
    val gunmetalMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xFF565E68),
        metallic = 0.52f,
        roughness = 0.42f,
        reflectance = 0.32f,
    )
    val ghostGreyPegMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0x88AAB8C7),
        metallic = 0.05f,
        roughness = 0.48f,
        reflectance = 0.18f,
    )
    val hitRedPegMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xFFEB231F),
        metallic = 0.08f,
        roughness = 0.38f,
        reflectance = 0.28f,
    )
    val missWhitePegMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xFFF4F7FA),
        metallic = 0.05f,
        roughness = 0.44f,
        reflectance = 0.22f,
    )
    val fireCoreMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xFFFFD866),
        metallic = 0.0f,
        roughness = 0.25f,
        reflectance = 0.0f,
    )
    val emberMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xFFFF6618),
        metallic = 0.0f,
        roughness = 0.35f,
        reflectance = 0.0f,
    )
    val waterPlumeMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xD8D4F5FF),
        metallic = 0.0f,
        roughness = 0.32f,
        reflectance = 0.20f,
    )
    val waterDropMat: MaterialInstance = materialLoader.createColorInstance(
        color = Color(0xE09FE4FF),
        metallic = 0.0f,
        roughness = 0.30f,
        reflectance = 0.25f,
    )

    /** Builds the single active player's Blue or Red folding console with matte anti-glare grids. */
    fun createSingleConsoleNode(color: FfiPlayerColor): Node {
        val root = Node(engine)
        val (shellHex, trimHex) = when (color) {
            FfiPlayerColor.BLUE -> Color(0xFF17468A) to Color(0xFF0E2E5E)
            FfiPlayerColor.RED -> Color(0xFF941B21) to Color(0xFF611115)
        }
        val shellMat = materialLoader.createColorInstance(shellHex, metallic = 0.04f, roughness = 0.58f, reflectance = 0.22f)
        val trimMat = materialLoader.createColorInstance(trimHex, metallic = 0.04f, roughness = 0.68f, reflectance = 0.16f)
        val lowerOceanMat = materialLoader.createColorInstance(Color(0xFF124A7A), metallic = 0.0f, roughness = 0.90f, reflectance = 0.08f)
        val radarMat = materialLoader.createColorInstance(Color(0xFF0D365C), metallic = 0.0f, roughness = 0.92f, reflectance = 0.06f)
        val lineMat = materialLoader.createColorInstance(Color(0x70A8DCFA), metallic = 0.0f, roughness = 0.95f, reflectance = 0.04f)

        // Lower tray housing & matte ocean plate
        root.addChildNode(
            CubeNode(
                engine = engine,
                size = Size(GRID_SPAN + 0.68f, 0.20f, GRID_SPAN + 0.72f),
                materialInstance = shellMat,
            ).apply { position = Position(0f, 0.0f, LOWER_GRID_ORIGIN.z) }
        )
        root.addChildNode(
            CubeNode(
                engine = engine,
                size = Size(GRID_SPAN + 0.08f, 0.03f, GRID_SPAN + 0.08f),
                materialInstance = lowerOceanMat,
            ).apply { position = Position(0f, LOWER_GRID_ORIGIN.y - 0.01f, LOWER_GRID_ORIGIN.z) }
        )

        // Dual hinge barrels
        for (hx in listOf(-1.05f, 1.05f)) {
            root.addChildNode(
                CylinderNode(engine, radius = 0.08f, height = 0.48f, materialInstance = trimMat).apply {
                    position = Position(hx, RADAR_HINGE_ORIGIN.y, RADAR_HINGE_ORIGIN.z)
                    rotation = Rotation(0f, 0f, 90f)
                }
            )
        }

        // Upright hinged targeting lid (tilted slightly back for glare-free portrait reading)
        val lid = Node(engine).apply {
            position = RADAR_HINGE_ORIGIN
            rotation = Rotation(RADAR_TILT_DEG, 0f, 0f)
        }
        lid.addChildNode(
            CubeNode(
                engine = engine,
                size = Size(GRID_SPAN + 0.68f, GRID_SPAN + 0.62f, 0.16f),
                materialInstance = shellMat,
            ).apply { position = Position(0f, RADAR_LOCAL_CENTER.y, 0f) }
        )
        lid.addChildNode(
            CubeNode(
                engine = engine,
                size = Size(GRID_SPAN + 0.08f, GRID_SPAN + 0.08f, 0.03f),
                materialInstance = radarMat,
            ).apply { position = Position(0f, RADAR_LOCAL_CENTER.y, RADAR_LOCAL_CENTER.z - 0.01f) }
        )

        // Grid lines on upright radar & lower ocean deck
        val halfSpan = GRID_SPAN * 0.5f
        for (idx in 0..GRID_SIZE) {
            val off = -halfSpan + idx * CELL_SIZE
            lid.addChildNode(
                CubeNode(engine, Size(0.010f, GRID_SPAN, 0.008f), materialInstance = lineMat).apply {
                    position = Position(off, RADAR_LOCAL_CENTER.y, RADAR_LOCAL_CENTER.z + 0.006f)
                }
            )
            lid.addChildNode(
                CubeNode(engine, Size(GRID_SPAN, 0.010f, 0.008f), materialInstance = lineMat).apply {
                    position = Position(0f, RADAR_LOCAL_CENTER.y + off, RADAR_LOCAL_CENTER.z + 0.006f)
                }
            )
            root.addChildNode(
                CubeNode(engine, Size(GRID_SPAN, 0.008f, 0.010f), materialInstance = lineMat).apply {
                    position = Position(0f, LOWER_GRID_ORIGIN.y + 0.006f, LOWER_GRID_ORIGIN.z + off)
                }
            )
            root.addChildNode(
                CubeNode(engine, Size(0.010f, 0.008f, GRID_SPAN), materialInstance = lineMat).apply {
                    position = Position(off, LOWER_GRID_ORIGIN.y + 0.006f, LOWER_GRID_ORIGIN.z)
                }
            )
        }
        root.addChildNode(lid)
        return root
    }

    /** Creates a sculpted procedural Battleship warship mesh positioned on the lower ocean deck. */
    fun createShipNode(placement: FfiShipPlacement): Node {
        val (center, yawDeg) = shipWorldCenterAndYaw(placement)
        val fullLen = shipLength(placement.shipType) * CELL_SIZE - 0.06f
        val shipRoot = Node(engine).apply {
            position = center
            rotation = Rotation(0f, yawDeg, 0f)
        }

        when (placement.shipType) {
            FfiShipType.CARRIER -> {
                shipRoot.addChildNode(CubeNode(engine, Size(fullLen * 0.94f, 0.10f, 0.15f), materialInstance = hullGreyMat).apply {
                    position = Position(0f, 0.05f, 0f)
                })
                shipRoot.addChildNode(CubeNode(engine, Size(fullLen, 0.03f, 0.22f), materialInstance = deckDarkMat).apply {
                    position = Position(0f, 0.11f, 0f)
                })
                shipRoot.addChildNode(CubeNode(engine, Size(0.24f, 0.15f, 0.07f), materialInstance = hullGreyMat).apply {
                    position = Position(-0.10f, 0.19f, 0.07f)
                })
            }
            FfiShipType.BATTLESHIP -> {
                shipRoot.addChildNode(CubeNode(engine, Size(fullLen, 0.10f, 0.17f), materialInstance = hullGreyMat).apply {
                    position = Position(0f, 0.05f, 0f)
                })
                shipRoot.addChildNode(CubeNode(engine, Size(0.32f, 0.14f, 0.11f), materialInstance = hullGreyMat).apply {
                    position = Position(0f, 0.16f, 0f)
                })
                for (tx in listOf(0.32f, 0.18f, -0.34f)) {
                    shipRoot.addChildNode(CubeNode(engine, Size(0.09f, 0.05f, 0.08f), materialInstance = gunmetalMat).apply {
                        position = Position(tx, 0.13f, 0f)
                    })
                }
            }
            FfiShipType.CRUISER -> {
                shipRoot.addChildNode(CubeNode(engine, Size(fullLen, 0.09f, 0.14f), materialInstance = hullGreyMat).apply {
                    position = Position(0f, 0.045f, 0f)
                })
                shipRoot.addChildNode(CubeNode(engine, Size(0.22f, 0.12f, 0.09f), materialInstance = hullGreyMat).apply {
                    position = Position(0f, 0.14f, 0f)
                })
            }
            FfiShipType.SUBMARINE -> {
                shipRoot.addChildNode(CylinderNode(engine, radius = 0.068f, height = fullLen, materialInstance = deckDarkMat).apply {
                    position = Position(0f, 0.07f, 0f)
                    rotation = Rotation(0f, 0f, 90f)
                })
                shipRoot.addChildNode(CubeNode(engine, Size(0.16f, 0.11f, 0.055f), materialInstance = hullGreyMat).apply {
                    position = Position(0.05f, 0.14f, 0f)
                })
            }
            FfiShipType.DESTROYER -> {
                shipRoot.addChildNode(CubeNode(engine, Size(fullLen, 0.08f, 0.13f), materialInstance = hullGreyMat).apply {
                    position = Position(0f, 0.04f, 0f)
                })
                shipRoot.addChildNode(CubeNode(engine, Size(0.16f, 0.11f, 0.08f), materialInstance = hullGreyMat).apply {
                    position = Position(-0.02f, 0.12f, 0f)
                })
            }
        }
        return shipRoot
    }

    /** Creates a translucent ghosty-grey, solid red hit, or solid white miss peg node. */
    fun createPegNode(coord: FfiCoord, state: FfiPegState, onUprightRadar: Boolean): Node? {
        val mat = when (state) {
            FfiPegState.EMPTY -> return null
            FfiPegState.PENDING_GHOST_GREY -> ghostGreyPegMat
            FfiPegState.CONFIRMED_HIT_RED -> hitRedPegMat
            FfiPegState.CONFIRMED_MISS_WHITE -> missWhitePegMat
        }
        val pos = if (onUprightRadar) radarCellWorldPos(coord) else lowerCellWorldPos(coord)
        val rot = if (onUprightRadar) Rotation(90f + RADAR_TILT_DEG, 0f, 0f) else Rotation(0f, 0f, 0f)

        return Node(engine).apply {
            position = pos
            rotation = rot
            addChildNode(CylinderNode(engine, radius = 0.032f, height = 0.15f, materialInstance = mat).apply {
                position = Position(0f, 0.07f, 0f)
            })
            addChildNode(SphereNode(engine, radius = 0.052f, materialInstance = mat).apply {
                position = Position(0f, 0.15f, 0f)
            })
        }
    }

    /** Creates a single burst particle sphere/plume node for view-oriented impact effects. */
    fun createImpactParticleNode(isHit: Boolean, isCore: Boolean): Node {
        val mat = when {
            isHit && isCore -> fireCoreMat
            isHit -> emberMat
            isCore -> waterPlumeMat
            else -> waterDropMat
        }
        val radius = if (isCore) 0.095f else 0.042f
        return SphereNode(engine, radius = radius, materialInstance = mat).apply {
            scale = Scale(1f)
        }
    }
}
