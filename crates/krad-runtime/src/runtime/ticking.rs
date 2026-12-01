use std::time::{Instant, SystemTime};

use super::Runtime;

impl Runtime {
    pub(super) fn tick(&mut self) {
        if let Some(bus) = &mut self.bus {
            bus.tick(&mut self.outbox);
        }
        self.usage.tick(&self.jobs, &mut self.outbox);
        self.tick_quota();
        self.terminals.tick(Instant::now(), &mut self.outbox);
        self.tick_antigravity(Instant::now());
        self.type_due(Instant::now());
        self.watch_runner_buses();
        self.sync_runner_webhooks(Instant::now());
        self.hear_runner_sign_ins();
        self.keep_cloud_offsets(Instant::now());
        self.tick_hosts();
        self.tick_git();
        self.tick_kraddies();
        self.tick_code_hosts();
        self.uploads.tick(&mut self.outbox);
        self.tick_folders();
    }

    fn tick_quota(&mut self) {
        let now = SystemTime::now();
        let auto_resume = self.settings.current.plan_usage.auto_resume;
        let due = self.chats.quota_due(now, auto_resume);
        let mut resumed = false;
        for (id, host, harness) in due {
            let usage = self.usage.usage(&(host, harness));
            resumed |= self.chats.resume_quota(&id, usage, now);
        }
        if resumed {
            self.flush_chats();
        }
    }
}
