package io.github.yeanovin.lingchuang

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class SecretStore(context: Context, namespace: String = "primary") {
    private val preferences = context.getSharedPreferences("provider_secret_$namespace", Context.MODE_PRIVATE)
    // Persisted identifier and AAD: preserve existing encrypted keys across the package refactor.
    private val alias = "dev.lingchuang.provider.$namespace"
    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        return (store.getKey(alias, null) as? SecretKey) ?: KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply {
            init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
        }.generateKey()
    }
    private fun aad(binding: String) = "$alias\u0000$binding".toByteArray(Charsets.UTF_8)
    fun present(binding: String = ""): Boolean = preferences.contains("ciphertext") && preferences.getString("binding", "") == binding
    fun save(value: String, binding: String = "") {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()); updateAAD(aad(binding)) }
        val sealed = cipher.doFinal(value.toByteArray(Charsets.UTF_8))
        check(preferences.edit().putString("binding", binding).putString("iv", Base64.encodeToString(cipher.iv, Base64.NO_WRAP)).putString("ciphertext", Base64.encodeToString(sealed, Base64.NO_WRAP)).commit())
    }
    fun read(binding: String = ""): String {
        if (!present(binding)) return ""
        val encoded = preferences.getString("ciphertext", null) ?: return ""
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply {
            init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, Base64.decode(preferences.getString("iv", ""), Base64.NO_WRAP)))
            updateAAD(aad(binding))
        }
        return cipher.doFinal(Base64.decode(encoded, Base64.NO_WRAP)).toString(Charsets.UTF_8)
    }
    fun clear() { check(preferences.edit().clear().commit()) }
}
