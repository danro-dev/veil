//! El hilo de ventanas no espera a Core Audio, WinRT ni a la enumeración de procesos.
use crate::{
    shell::{self, Entry},
    system::Status,
};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
type Snapshot = (Vec<Entry>, Status);
pub struct Sampler {
    request: SyncSender<(Vec<Entry>, bool, isize)>,
    samples: Receiver<Snapshot>,
}
impl Sampler {
    pub fn new() -> Self {
        let (request, work) = sync_channel::<(Vec<Entry>, bool, isize)>(1);
        let (out, samples) = sync_channel(1);
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            while let Ok((pins, group, hwnd)) = work.recv() {
                let snapshot = (shell::running(&pins, group), Status::read(hwnd));
                if out.send(snapshot).is_err() {
                    break;
                }
            }
            if initialized {
                unsafe { CoUninitialize() }
            }
        });
        Self { request, samples }
    }
    pub fn sample(&self, pins: &[Entry], group: bool, active: isize) {
        let _ = self.request.try_send((pins.to_vec(), group, active));
    }
    pub fn take(&self) -> Option<Snapshot> {
        self.samples.try_recv().ok()
    }
}
