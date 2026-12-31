//! Only encoded bytes leave the capture thread. Each lane has its own
//! bounded writer. Overload discards a GOP, never an arbitrary reference.
use super::{Frame, RenditionWriter, VideoTrackSender};
use crate::media::Error;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch},
    task::JoinHandle,
    time::Instant,
};

const MAX_AGE: Duration = Duration::from_millis(200);
const CAPACITY: usize = 6;
const BYTES: usize = ss_net::media::stream::MAX_FRAME_BYTES;

struct Unit {
    frame: Frame,
    epoch: u64,
    deadline: Instant,
    _bytes: OwnedSemaphorePermit,
}

pub(super) struct Lane {
    tx: Option<mpsc::Sender<Unit>>,
    epoch: watch::Sender<u64>,
    bytes: Arc<Semaphore>,
    repair: Arc<AtomicBool>,
    written: Arc<AtomicU64>,
    worker: JoinHandle<Result<(), Error>>,
    awaiting_idr: bool,
}

impl Lane {
    pub(super) fn new(sender: VideoTrackSender, index: u8) -> Self {
        let (tx, rx) = mpsc::channel(CAPACITY);
        let (epoch, changes) = watch::channel(0);
        let repair = Arc::default();
        let written = Arc::default();
        let worker = tokio::spawn(run(
            RenditionWriter::new(sender),
            index,
            rx,
            changes,
            Arc::clone(&repair),
            Arc::clone(&written),
        ));
        Self {
            tx: Some(tx),
            epoch,
            bytes: Arc::new(Semaphore::new(BYTES)),
            repair,
            written,
            worker,
            awaiting_idr: true,
        }
    }
    pub(super) fn idle(&mut self) {
        self.awaiting_idr = true;
        self.epoch.send_modify(|n| *n = n.wrapping_add(1));
        self.repair.store(false, Ordering::Release);
    }
    pub(super) fn needs_repair(&mut self) -> bool {
        if self.repair.swap(false, Ordering::AcqRel) {
            self.idle();
            return true;
        }
        false
    }
    pub(super) fn written(&self) -> u64 {
        self.written.load(Ordering::Relaxed)
    }
    pub(super) async fn finish(&mut self) -> Result<(), Error> {
        self.tx = None;
        (&mut self.worker).await.map_err(|_| Error::Closed)?
    }
    pub(super) fn push(&mut self, frame: Frame) -> Result<(), Error> {
        if self.awaiting_idr && !frame.keyframe {
            return Ok(());
        }
        let len = u32::try_from(frame.payload.len()).map_err(|_| Error::Frame)?;
        if frame.payload.len() > BYTES {
            return Err(Error::Frame);
        }
        let tx = self.tx.as_ref().ok_or(Error::Closed)?;
        if let Ok(permit) = self.bytes.clone().try_acquire_many_owned(len) {
            let unit = Unit {
                frame,
                deadline: Instant::now() + MAX_AGE,
                epoch: *self.epoch.borrow(),
                _bytes: permit,
            };
            match tx.try_send(unit) {
                Ok(()) => {
                    self.awaiting_idr = false;
                    return Ok(());
                }
                Err(mpsc::error::TrySendError::Closed(_)) => return Err(Error::Closed),
                Err(mpsc::error::TrySendError::Full(_)) => {}
            }
        }
        self.idle();
        self.repair.store(true, Ordering::Release);
        Ok(())
    }
}
impl Drop for Lane {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

async fn run(
    mut writer: RenditionWriter,
    index: u8,
    mut rx: mpsc::Receiver<Unit>,
    mut epoch: watch::Receiver<u64>,
    repair: Arc<AtomicBool>,
    written: Arc<AtomicU64>,
) -> Result<(), Error> {
    let slot = usize::from(index);
    loop {
        let unit = tokio::select! {
            biased;
            changed = epoch.changed() => {
                writer.writers[slot] = None;
                if changed.is_err() { return Ok(()); }
                continue;
            }
            next = rx.recv() => {
                let Some(unit) = next else { return writer.finish(index); };
                unit
            }
        };
        if unit.epoch != *epoch.borrow() || repair.load(Ordering::Acquire) {
            continue;
        }
        let result = tokio::select! {
            biased;
            _ = epoch.changed() => {writer.writers[slot] = None; continue;}
            () = tokio::time::sleep_until(unit.deadline) => None,
            result = writer.write(index, &unit.frame), if Instant::now() < unit.deadline => Some(result),
        };
        match result {
            Some(Ok(())) => written.store(writer.written(), Ordering::Relaxed),
            Some(Err(e)) => return Err(e),
            None => {
                writer.writers[slot] = None;
                repair.store(true, Ordering::Release);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    fn frame(keyframe: bool) -> Frame {
        Frame {
            timestamp: 0,
            keyframe,
            payload: Bytes::from_static(b"x"),
        }
    }

    #[tokio::test]
    async fn saturated_lane_discards_the_epoch_and_waits_for_an_idr() {
        // Hold the consumer still for deterministic queue and byte pressure.
        let (tx, mut rx) = mpsc::channel(CAPACITY);
        let (epoch, _changes) = watch::channel(0);
        let mut lane = Lane {
            tx: Some(tx),
            epoch,
            bytes: Arc::new(Semaphore::new(BYTES)),
            repair: Arc::default(),
            written: Arc::default(),
            worker: tokio::spawn(std::future::pending()),
            awaiting_idr: true,
        };
        lane.push(frame(false)).unwrap();
        assert_eq!(rx.len(), 0);
        for i in 0..=CAPACITY {
            lane.push(frame(i == 0)).unwrap();
        }
        assert_eq!(rx.len(), CAPACITY);
        assert!(lane.needs_repair());
        while let Ok(unit) = rx.try_recv() {
            assert_ne!(unit.epoch, *lane.epoch.borrow());
        }
        lane.push(frame(false)).unwrap();
        assert_eq!(rx.len(), 0);
        lane.push(frame(true)).unwrap();
        let first = rx.try_recv().unwrap();
        assert_eq!(first.epoch, *lane.epoch.borrow());
        assert!(first.frame.keyframe);
        drop(first);
        let held = lane
            .bytes
            .clone()
            .try_acquire_many_owned(u32::try_from(BYTES).unwrap())
            .unwrap();
        lane.push(frame(false)).unwrap();
        assert!(lane.needs_repair());
        drop(held);
        lane.push(frame(true)).unwrap();
        lane.idle();
        assert_ne!(rx.try_recv().unwrap().epoch, *lane.epoch.borrow());
    }
}
