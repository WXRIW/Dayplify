package com.wxriw.dayplify.data

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.io.FileNotFoundException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import org.json.JSONObject

// The selected account and its saved sessions commit atomically. The AES key never leaves Android Keystore.
class Credentials(private val directory: File) {
    private val path = File(directory, "accounts.bin")
    private val alias = "dayplify.accounts"

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(alias, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
        return generator.generateKey()
    }

    fun save(accounts: Accounts) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val encoded = cipher.iv + cipher.doFinal(accounts.encode().toString().encodeToByteArray())
        val file = AtomicFile(path)
        val stream = file.startWrite()
        try {
            stream.write(encoded)
            file.finishWrite(stream)
        } catch (e: Exception) {
            file.failWrite(stream)
            throw e
        }
    }

    fun load(): Accounts {
        // AtomicFile restores a backup left by an interrupted write when opening
        // for reading, even if the base file itself does not currently exist.
        val bytes = try {
            AtomicFile(path).readFully()
        } catch (e: FileNotFoundException) {
            if (path.exists() || File(directory, "accounts.bin.bak").exists()) throw e
            return Accounts()
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12))
        return Accounts.decode(JSONObject(cipher.doFinal(bytes, 12, bytes.size - 12).decodeToString()))
    }
}
