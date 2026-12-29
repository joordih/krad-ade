package dev.getkrad.app.demo;

import dev.getkrad.data.runtime.RuntimeTransport;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.protocol.json.JsonCodec;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;

public final class DemoTransport implements RuntimeTransport {
    public static final Computer COMPUTER = new Computer("http://127.0.0.1:1", "Demo", null);

    private final RuntimeTransport real;
    private final JsonCodec codec;
    private final byte[] script;
    private final ScheduledExecutorService stage =
            Executors.newSingleThreadScheduledExecutor(step -> new Thread(step, "krad-demo"));

    public DemoTransport(RuntimeTransport real, JsonCodec codec, byte[] script) {
        this.real = real;
        this.codec = codec;
        this.script = script.clone();
    }

    @Override
    public Line open(Computer computer, Listener listener) {
        if (!computer.id().equals(COMPUTER.id())) {
            return real.open(computer, listener);
        }
        DemoLine line = new DemoLine(codec, script, stage, listener);
        stage.execute(listener::opened);
        return line;
    }
}
