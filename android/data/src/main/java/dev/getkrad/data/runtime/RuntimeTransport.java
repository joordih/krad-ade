package dev.getkrad.data.runtime;

import dev.getkrad.domain.connection.Computer;

public interface RuntimeTransport {
    int NO_STATUS = 0;

    Line open(Computer computer, Listener listener);

    interface Line {
        boolean send(byte[] frame);

        void close();
    }

    interface Listener {
        void opened();

        void received(byte[] frame);

        void closed(int httpStatus);
    }
}
