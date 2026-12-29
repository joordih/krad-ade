package dev.getkrad.data.storage;

import static org.junit.Assert.assertEquals;

import android.content.Context;
import android.content.SharedPreferences;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.ComputerBook;
import dev.getkrad.protocol.json.JsonCodec;
import java.util.List;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 31)
public final class StoredComputersTest {
    private final SharedPreferences kept =
            RuntimeEnvironment.getApplication().getSharedPreferences("computers", Context.MODE_PRIVATE);

    @Test
    public void readsBackTheSameComputersInANewProcess() {
        Computer studio = Computer.parse("https://studio.example").orElseThrow().at("100.64.0.9");
        Computer named = new Computer("http://127.0.0.1:1", "Demo", null);
        ComputerBook book = new ComputerBook(List.of(studio, named), named.id());
        new StoredComputers(kept, new JsonCodec()).save(book);
        assertEquals(book, new StoredComputers(kept, new JsonCodec()).book().current());
    }
}
