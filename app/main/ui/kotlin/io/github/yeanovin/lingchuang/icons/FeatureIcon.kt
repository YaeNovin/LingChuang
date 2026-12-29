package io.github.yeanovin.lingchuang

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp

@Composable fun FeatureIcon(resource: Int) { Image(painterResource(resource), contentDescription = null, modifier = Modifier.size(32.dp)) }
