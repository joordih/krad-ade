use super::Runtime;

impl Runtime {
    pub(super) fn tick(&mut self) {
        if let Some(bus) = &mut self.bus {
            bus.tick(&mut self.outbox);
        }
        self.usage.tick(&self.jobs, &mut self.outbox);
        self.terminals.tick(self.clock.instant(), &mut self.outbox);
        self.type_due(self.clock.instant());
        self.watch_runner_buses();
        self.sync_runner_webhooks(self.clock.instant());
        self.hear_runner_sign_ins();
        self.keep_cloud_offsets(self.clock.instant());
        self.tick_hosts();
        self.tick_git();
        self.tick_kraddies();
        self.tick_code_hosts();
        self.uploads.tick(&mut self.outbox);
        self.prompted.tick(self.clock.instant(), &mut self.outbox);
        self.performing.tick(self.clock.instant());
        self.tick_folders();
        self.tick_archive_sweep(self.clock.instant());
    }
}
