package io.github.yeanovin.lingchuang

import android.app.Application
import io.github.yeanovin.lingchuang.bridge.AppClient

class FoundationApplication : Application() {
    val core: AppClient by lazy { AppClient.open(noBackupFilesDir.resolve("lingchuang.db").absolutePath) }
    val secrets: SecretStore by lazy { SecretStore(this) }
}
