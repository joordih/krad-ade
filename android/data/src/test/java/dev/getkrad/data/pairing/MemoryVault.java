package dev.getkrad.data.pairing;

import java.util.Map;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;

public final class MemoryVault implements TokenVault {
    private final Map<String, PairingToken> tokens = new ConcurrentHashMap<>();

    @Override
    public Optional<PairingToken> read(String computer) {
        return Optional.ofNullable(tokens.get(computer));
    }

    @Override
    public void save(String computer, PairingToken token) {
        tokens.put(computer, token);
    }

    @Override
    public void forget(String computer) {
        tokens.remove(computer);
    }
}
