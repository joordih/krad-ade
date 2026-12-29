package dev.getkrad.presentation.lock;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.preferences.Toggle;
import dev.getkrad.presentation.FakePreferences;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;

public final class LockViewModelTest {
    private static final long LEFT = 1_000;

    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakePreferences preferences = new FakePreferences();
    private boolean available = true;

    @Before
    public void turnOn() {
        preferences.change(known -> known.with(Toggle.APP_LOCK, true));
    }

    private LockViewModel open() {
        return new LockViewModel(preferences, () -> available);
    }

    @Test
    public void startsLockedOnlyWhenItIsOn() {
        assertTrue(open().isLocked());
        preferences.change(known -> known.with(Toggle.APP_LOCK, false));
        assertFalse(open().isLocked());
    }

    @Test
    public void locksAgainOnlyAfterTheGrace() {
        LockViewModel lock = open();
        lock.unlock();
        lock.left(LEFT);
        lock.returned(LEFT + LockViewModel.GRACE_MILLIS - 1);
        assertFalse(lock.isLocked());
        lock.left(LEFT);
        lock.returned(LEFT + LockViewModel.GRACE_MILLIS);
        assertTrue(lock.isLocked());
    }

    @Test
    public void doesNotTrapTheUserOnceTheScreenLockIsGone() {
        LockViewModel lock = open();
        available = false;
        lock.left(LEFT);
        lock.returned(LEFT);
        assertFalse(lock.isLocked());
    }
}
