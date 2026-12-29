package dev.getkrad.data.pairing;

import java.security.GeneralSecurityException;
import java.util.Optional;

public interface TokenVault {
    Optional<PairingToken> read(String computer);

    void save(String computer, PairingToken token) throws GeneralSecurityException;

    void forget(String computer);
}
