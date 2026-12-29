package dev.getkrad.presentation.pairing;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.ComputerRepository;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.PairComputer;
import dev.getkrad.domain.connection.PairingCode;
import dev.getkrad.domain.connection.PairingLink;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Section;
import dev.getkrad.presentation.navigation.Tool;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.Optional;
import javax.inject.Inject;

@HiltViewModel
public final class PairingViewModel extends ScreenModel<PairingState> {
    private static final String BAD_ADDRESS =
            "Enter the address Krad Connect shows, such as my-pc.tailnet.ts.net. It must use HTTPS.";
    private static final String BAD_CODE = "The code has " + PairingCode.LENGTH + " letters and numbers.";
    private static final String BAD_QR = "This is not a Krad Connect code.";
    private static final String NO_CAMERA = "The camera is not available. Type the address and the code instead.";
    private static final String UNCHECKED = " Create a new code on your computer and try again.";

    private record Local(PairingState.Step step, Computer computer, PairingCode code, String problem) {
        static final Local START = new Local(PairingState.Step.FORM, null, null, null);
    }

    private final PairComputer pairing;
    private final ComputerRepository computers;
    private final Navigator navigator;
    private final Optional<Computer> demo;
    private final MutableLiveData<String> address = new MutableLiveData<>("");
    private final MutableLiveData<String> code = new MutableLiveData<>("");
    private volatile Local local = Local.START;

    @Inject
    public PairingViewModel(
            Threads threads,
            PairComputer pairing,
            ComputerRepository computers,
            Navigator navigator,
            Optional<Computer> demo) {
        super(threads);
        this.pairing = pairing;
        this.computers = computers;
        this.navigator = navigator;
        this.demo = demo;
        begin();
    }

    @Override
    protected PairingState render() {
        Local now = local;
        return new PairingState(now.step(), now.computer(), now.problem(), demo.isPresent());
    }

    public LiveData<String> address() {
        return address;
    }

    public LiveData<String> code() {
        return code;
    }

    public void typeAddress(String text) {
        address.setValue(text);
    }

    public void typeCode(String text) {
        code.setValue(PairingCode.clean(text));
    }

    public void receive(String scanned) {
        if (local.step() == PairingState.Step.PAIRING) {
            return;
        }
        navigator.use(Tool.PAIRING);
        Optional<PairingLink> link = PairingLink.parse(scanned);
        if (link.isEmpty()) {
            fail(BAD_QR);
            return;
        }
        address.setValue(link.get().computer().origin());
        code.setValue(link.get().code());
        confirm(link.get().computer());
    }

    public void cameraDenied() {
        fail(NO_CAMERA);
    }

    public void review() {
        Optional<Computer> computer = Computer.parse(text(address));
        if (computer.isEmpty()) {
            fail(BAD_ADDRESS);
        } else {
            confirm(computer.get());
        }
    }

    private void confirm(Computer computer) {
        Optional<PairingCode> known = PairingCode.parse(text(code));
        if (known.isEmpty()) {
            fail(BAD_CODE);
        } else {
            change(new Local(PairingState.Step.CONFIRM, computer, known.get(), null));
        }
    }

    public void edit() {
        change(Local.START);
    }

    public void pair() {
        Local now = local;
        if (now.step() != PairingState.Step.CONFIRM) {
            return;
        }
        change(new Local(PairingState.Step.PAIRING, now.computer(), null, null));
        pairing.pair(now.computer(), now.code()).thenAcceptAsync(this::finish, threads.main());
    }

    private void finish(Outcome outcome) {
        code.setValue("");
        if (outcome.isAccepted()) {
            address.setValue("");
            change(Local.START);
            navigator.go(Section.HOME);
        } else {
            fail(outcome.explanation() + (outcome instanceof Outcome.Uncertain ? UNCHECKED : ""));
        }
    }

    public void tryDemo() {
        demo.ifPresent(computer -> {
            computers.save(computers.book().current().adding(computer));
            pairing.use(computer);
            navigator.go(Section.HOME);
        });
    }

    private void fail(String problem) {
        change(new Local(PairingState.Step.FORM, null, null, problem));
    }

    private void change(Local next) {
        local = next;
        refresh();
    }

    private static String text(LiveData<String> field) {
        return field.getValue() == null ? "" : field.getValue();
    }
}
