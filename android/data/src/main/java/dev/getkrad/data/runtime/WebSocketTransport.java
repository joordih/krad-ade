package dev.getkrad.data.runtime;

import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.domain.connection.Computer;
import java.util.concurrent.Executor;
import okhttp3.Request;
import okhttp3.Response;
import okhttp3.WebSocket;
import okhttp3.WebSocketListener;
import okio.ByteString;

public final class WebSocketTransport implements RuntimeTransport {
    private static final String RUNTIME = "/runtime";
    private static final int GOING_AWAY = 1001;

    private final ComputerHttp http;
    private final Executor io;

    public WebSocketTransport(ComputerHttp http, Executor io) {
        this.http = http;
        this.io = io;
    }

    @Override
    public Line open(Computer computer, Listener listener) {
        SocketLine line = new SocketLine();
        io.execute(() -> {
            Request request = http.signed(computer, RUNTIME).build();
            line.join(http.client(computer).newWebSocket(request, new Ears(listener)));
        });
        return line;
    }

    private static final class SocketLine implements Line {
        private WebSocket socket;
        private boolean closed;

        synchronized void join(WebSocket opened) {
            socket = opened;
            if (closed) {
                opened.cancel();
            }
        }

        @Override
        public synchronized boolean send(byte[] frame) {
            return socket != null && !closed && socket.send(ByteString.of(frame));
        }

        @Override
        public synchronized void close() {
            closed = true;
            if (socket != null && !socket.close(GOING_AWAY, null)) {
                socket.cancel();
            }
        }
    }

    private static final class Ears extends WebSocketListener {
        private final Listener listener;

        private Ears(Listener listener) {
            this.listener = listener;
        }

        @Override
        public void onOpen(WebSocket socket, Response response) {
            listener.opened();
        }

        @Override
        public void onMessage(WebSocket socket, ByteString bytes) {
            listener.received(bytes.toByteArray());
        }

        @Override
        public void onClosing(WebSocket socket, int code, String reason) {
            socket.close(code, null);
            listener.closed(NO_STATUS);
        }

        @Override
        public void onFailure(WebSocket socket, Throwable failure, Response response) {
            listener.closed(response == null ? NO_STATUS : response.code());
        }
    }
}
