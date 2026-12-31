use mukke_api::Id;
use mukke_api::entities::UserRole;
use mukke_api::ingest::IngestJob;
use mukke_api::library::ScanStatus;
use tokio::sync::broadcast;

#[derive(Clone, Debug)]
pub enum Event {
    Changed { seq: i64, user_id: Option<Id> },
    Job { user_id: Id, job: Box<IngestJob> },
    JobRemoved { user_id: Id, id: Id },
    Scan { status: ScanStatus },
    DeviceRevoked { device_id: Id },
    RoleChanged { user_id: Id, role: UserRole },
    GuestPinRevoked { pin_id: Id },
}

#[derive(Clone)]
pub struct Bus {
    tx: broadcast::Sender<Event>,
}

impl Bus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(1024);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }

    pub fn publish(&self, event: Event) {
        let _ = self.tx.send(event);
    }

    pub fn changed(&self, seq: i64, user_id: Option<Id>) {
        self.publish(Event::Changed { seq, user_id });
    }
}

impl Default for Bus {
    fn default() -> Self {
        Self::new()
    }
}
