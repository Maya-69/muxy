package io.github.maya69.muxy

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val Obsidian = Color(0xFF0F1215)
private val SlateSurface = Color(0xFF1B2228)
private val SlateCard = Color(0xFF232B32)
private val Ice = Color(0xFFE6EDF3)
private val MutedMeta = Color(0xFF8D98A5)
private val OnlineGreen = Color(0xFF4ADE80)

private val MuxyColors = darkColorScheme(
    primary = Ice,
    onPrimary = Obsidian,
    background = SlateSurface,
    onBackground = Ice,
    surface = SlateCard,
    onSurface = Ice,
)

object MuxyDefaults {
    const val DEFAULT_PORT = 47820
    const val PROTOCOL_VERSION = 1
    const val DEFAULT_DOWNLOAD_FOLDER = "Downloads/muxy"
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme(colorScheme = MuxyColors) {
                Surface(modifier = Modifier.fillMaxSize(), color = SlateSurface) {
                    MuxyHomePlaceholder()
                }
            }
        }
    }
}

@Composable
private fun MuxyHomePlaceholder() {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    colors = listOf(Color(0xFF182026), SlateSurface, Obsidian)
                )
            )
            .padding(horizontal = 20.dp, vertical = 40.dp)
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            // Top bar matching Reference #1
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "muxy",
                    color = Ice,
                    fontSize = 24.sp,
                    fontWeight = FontWeight.Bold
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(SlateCard.copy(alpha = 0.85f))
                        .border(1.dp, Color.White.copy(alpha = 0.1f), CircleShape)
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(OnlineGreen)
                    )
                    Text(
                        text = "v${BuildConfig.VERSION_NAME}",
                        color = Ice,
                        fontSize = 12.sp
                    )
                }
            }

            Spacer(modifier = Modifier.height(28.dp))

            // Rounded Hero Card (Reference #1 inspired)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(32.dp))
                    .background(Ice)
                    .padding(20.dp)
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(250.dp)
                        .clip(RoundedCornerShape(24.dp))
                        .background(
                            Brush.linearGradient(
                                colors = listOf(SlateCard, Color(0xFF2D3C49), Obsidian)
                            )
                        )
                        .padding(20.dp),
                    contentAlignment = Alignment.BottomStart
                ) {
                    Column {
                        Text(
                            text = "PHASE 0 BOOTSTRAP",
                            color = MutedMeta,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            letterSpacing = 1.sp
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = "Ready to Pair",
                            color = Ice,
                            fontSize = 26.sp,
                            fontWeight = FontWeight.Bold
                        )
                    }
                }

                Spacer(modifier = Modifier.height(16.dp))

                Text(
                    text = "Downloads default to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}. Add multiple shared folders and pair via 6-digit PIN or QR code in Phase 1.",
                    color = SlateCard,
                    fontSize = 13.sp,
                    lineHeight = 19.sp
                )

                Spacer(modifier = Modifier.height(14.dp))

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf("Direct Play", "Tailscale", "libmpv").forEach { tag ->
                        Text(
                            text = tag,
                            color = SlateCard,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Medium,
                            modifier = Modifier
                                .clip(CircleShape)
                                .border(1.dp, SlateCard.copy(alpha = 0.25f), CircleShape)
                                .padding(horizontal = 10.dp, vertical = 5.dp)
                        )
                    }
                }

                Spacer(modifier = Modifier.height(16.dp))

                Button(
                    onClick = {},
                    enabled = false,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = Obsidian,
                        contentColor = Ice,
                        disabledContainerColor = SlateCard.copy(alpha = 0.2f),
                        disabledContentColor = SlateCard.copy(alpha = 0.7f),
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(50.dp)
                ) {
                    Text(
                        text = "Pair Device (Phase 1)",
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }

        // Floating Bottom Pill Navigation (Reference #1 inspired)
        Row(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .clip(CircleShape)
                .background(Ice)
                .padding(horizontal = 24.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            listOf("Home", "Library", "Folders", "Devices").forEachIndexed { idx, label ->
                Text(
                    text = label,
                    color = if (idx == 0) Obsidian else SlateCard.copy(alpha = 0.5f),
                    fontSize = 13.sp,
                    fontWeight = if (idx == 0) FontWeight.Bold else FontWeight.Medium
                )
            }
        }
    }
}
