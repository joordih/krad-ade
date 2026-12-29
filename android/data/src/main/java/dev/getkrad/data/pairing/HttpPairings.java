package dev.getkrad.data.pairing;

import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.PairingCode;
import dev.getkrad.domain.connection.PairingRepository;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.security.GeneralSecurityException;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.function.Supplier;
import javax.net.ssl.SSLException;
import okhttp3.MediaType;
import okhttp3.Request;
import okhttp3.RequestBody;
import okhttp3.Response;

public final class HttpPairings implements PairingRepository {
    private static final String PAIRING = "/pairing";
    private static final MediaType JSON = MediaType.get("application/json");
    private static final int NOT_FOUND = 404;
    private static final int TOO_MANY = 429;
    private static final int FORBIDDEN = 403;
    private static final int LONGEST_DEVICE = 64;

    private final ComputerHttp http;
    private final TokenVault vault;
    private final JsonCodec codec;
    private final Executor io;
    private final Supplier<String> install;
    private final String device;

    public HttpPairings(
            ComputerHttp http, TokenVault vault, JsonCodec codec, Executor io, Supplier<String> install,
            String device) {
        this.http = http;
        this.vault = vault;
        this.codec = codec;
        this.io = io;
        this.install = install;
        this.device = device.codePoints().filter(letter -> !Character.isISOControl(letter)).limit(LONGEST_DEVICE)
                .collect(StringBuilder::new, StringBuilder::appendCodePoint, StringBuilder::append).toString();
    }

    @Override
    public CompletableFuture<Outcome> pair(Computer computer, PairingCode code) {
        return CompletableFuture.supplyAsync(() -> redeem(computer, code), io);
    }

    private Outcome redeem(Computer computer, PairingCode code) {
        try {
            JsonNode body = codec.object()
                    .put("code", code.value()).put("install", install.get()).put("device", device);
            Request request = http.request(computer, PAIRING)
                    .post(RequestBody.create(codec.write(body), JSON)).build();
            try (Response response = http.client(computer).newCall(request).execute()) {
                if (!response.isSuccessful()) {
                    return refused(response.code());
                }
                Optional<PairingToken> token = token(response);
                if (token.isEmpty()) {
                    return new Outcome.Refused("failed", "Your computer did not return a pairing.");
                }
                vault.save(computer.id(), token.get());
                return Outcome.ACCEPTED;
            }
        } catch (SSLException untrusted) {
            return new Outcome.Refused("untrusted", "The certificate of this computer could not be verified.");
        } catch (IOException unreachable) {
            return new Outcome.Refused(
                    "unreachable", "Your computer could not be reached. Check the address and the network.");
        } catch (GeneralSecurityException unsafe) {
            return new Outcome.Refused("unsafe", "The pairing could not be stored safely on this device.");
        }
    }

    private static Outcome refused(int status) {
        return new Outcome.Refused(String.valueOf(status), switch (status) {
            case NOT_FOUND -> "That code is not valid or has expired. Create a new one on your computer.";
            case TOO_MANY -> "Too many attempts. Wait a moment and create a new code on your computer.";
            case FORBIDDEN -> "Your computer does not accept this address. Use the one shown in Krad Connect.";
            default -> "Your computer could not pair this device (" + status + ").";
        });
    }

    private static Optional<PairingToken> token(Response response) {
        return response.headers("Set-Cookie").stream()
                .filter(header -> header.startsWith(ComputerHttp.cookieName()))
                .map(header -> header.substring(ComputerHttp.cookieName().length()).split(";", 2)[0].strip())
                .findFirst()
                .flatMap(PairingToken::parse);
    }

    @Override
    public CompletableFuture<Void> forget(Computer computer) {
        return CompletableFuture.runAsync(() -> {
            Optional<PairingToken> token = vault.read(computer.id());
            vault.forget(computer.id());
            token.ifPresent(known -> sayGoodbye(computer, known));
        }, io);
    }

    private void sayGoodbye(Computer computer, PairingToken token) {
        Request goodbye = ComputerHttp.sign(http.request(computer, PAIRING), token).delete().build();
        try {
            http.client(computer).newCall(goodbye).execute().close();
        } catch (IOException unreachable) {
            return;
        }
    }
}
