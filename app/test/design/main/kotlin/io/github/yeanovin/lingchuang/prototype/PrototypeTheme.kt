// SPDX-License-Identifier: AGPL-3.0-only
package io.github.yeanovin.lingchuang.prototype

import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// U02 candidate tokens; no network fonts or third-party artwork.
private val Light = lightColorScheme(
    primary = Color(0xFF3158A5), onPrimary = Color.White,
    surface = Color(0xFFF8F9FC), onSurface = Color(0xFF1B2430),
    surfaceContainer = Color(0xFFECEFF5), surfaceContainerLow = Color(0xFFF1F3F8),
    onSurfaceVariant = Color(0xFF4C5B70), error = Color(0xFFB3261E),
)
private val Dark = darkColorScheme(
    primary = Color(0xFFB2C8FF), onPrimary = Color(0xFF102B58),
    surface = Color(0xFF141920), onSurface = Color(0xFFE4E9F0),
    surfaceContainer = Color(0xFF242C38), surfaceContainerLow = Color(0xFF1B222C),
    onSurfaceVariant = Color(0xFFBBC6D9), error = Color(0xFFFFB4AB),
)

@Composable fun PrototypeTheme(dark: Boolean, content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (dark) Dark else Light, content = content)
}
