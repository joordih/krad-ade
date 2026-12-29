package dev.getkrad.data.pairing;

import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Optional;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

public final class KeystoreVault implements TokenVault {
    private static final String PROVIDER = "AndroidKeyStore";
    private static final String ALIAS = "krad-pairings";
    private static final String CIPHER = "AES/GCM/NoPadding";
    private static final int KEY_BITS = 256;
    private static final int TAG_BITS = 128;
    private static final int IV_BYTES = 12;

    private final SharedPreferences sealed;

    public KeystoreVault(SharedPreferences sealed) {
        this.sealed = sealed;
    }

    @Override
    public synchronized Optional<PairingToken> read(String computer) {
        String kept = sealed.getString(computer, null);
        if (kept == null) {
            return Optional.empty();
        }
        try {
            ByteBuffer bytes = ByteBuffer.wrap(Base64.decode(kept, Base64.NO_WRAP));
            byte[] iv = new byte[IV_BYTES];
            bytes.get(iv);
            byte[] body = new byte[bytes.remaining()];
            bytes.get(body);
            Cipher cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(TAG_BITS, iv));
            cipher.updateAAD(computer.getBytes(StandardCharsets.UTF_8));
            return PairingToken.parse(new String(cipher.doFinal(body), StandardCharsets.UTF_8));
        } catch (GeneralSecurityException | RuntimeException unreadable) {
            forget(computer);
            return Optional.empty();
        }
    }

    @Override
    public synchronized void save(String computer, PairingToken token) throws GeneralSecurityException {
        Cipher cipher = Cipher.getInstance(CIPHER);
        cipher.init(Cipher.ENCRYPT_MODE, key());
        cipher.updateAAD(computer.getBytes(StandardCharsets.UTF_8));
        byte[] body = cipher.doFinal(token.value().getBytes(StandardCharsets.UTF_8));
        byte[] iv = cipher.getIV();
        byte[] bytes = ByteBuffer.allocate(iv.length + body.length).put(iv).put(body).array();
        String kept = Base64.encodeToString(bytes, Base64.NO_WRAP);
        if (!sealed.edit().putString(computer, kept).commit()) {
            throw new GeneralSecurityException("the pairing could not be written");
        }
    }

    @Override
    public synchronized void forget(String computer) {
        sealed.edit().remove(computer).apply();
    }

    private static SecretKey key() throws GeneralSecurityException {
        KeyStore store = KeyStore.getInstance(PROVIDER);
        try {
            store.load(null);
        } catch (IOException unreadable) {
            throw new GeneralSecurityException(unreadable);
        }
        if (store.getKey(ALIAS, null) instanceof SecretKey known) {
            return known;
        }
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER);
        generator.init(new KeyGenParameterSpec.Builder(
                        ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(KEY_BITS)
                .build());
        return generator.generateKey();
    }
}
