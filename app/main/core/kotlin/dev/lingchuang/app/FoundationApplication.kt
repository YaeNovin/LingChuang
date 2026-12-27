package dev.lingchuang.app

import android.app.Application
import dev.lingchuang.core.AppClient

class FoundationApplication : Application() {
    val core: AppClient by lazy { AppClient.open(noBackupFilesDir.resolve("lingchuang.db").absolutePath) }
    val secrets: SecretStore by lazy { SecretStore(this) }
}
