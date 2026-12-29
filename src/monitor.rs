//! El hilo de ventanas no espera a Core Audio, WinRT ni a la enumeración de procesos.
use crate::{
    shell::{self, Entry},
    system::Status,
};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
type Snapshot = (Vec<Entry>, Status);
/// Anclados, si se agrupan, ventana activa y si hace falta medir CPU y memoria.
type Request = (Vec<Entry>, bool, isize, bool);
pub struct Sampler {
    request: SyncSender<Request>,
    samples: Receiver<Snapshot>,
}
impl Sampler {
    pub fn new(dock: isize) -> Self {
        let (request, work) = sync_channel::<Request>(1);
        let (out, samples) = sync_channel(1);
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            let mut meter = crate::system::Meter::default();
            while let Ok((pins, group, hwnd, load)) = work.recv() {
                if crate::events::paused() {
                    continue;
                }
                let mut status = Status::read(hwnd);
                if load {
                    (status.cpu, status.memory) = meter.read()
                }
                let snapshot = (shell::running(&pins, group), status);
                if out.send(snapshot).is_err() {
                    break;
                }
                crate::events::ready(dock);
            }
            if initialized {
                unsafe { CoUninitialize() }
            }
        });
        Self { request, samples }
    }
    pub fn sample(&self, pins: &[Entry], group: bool, active: isize, load: bool) {
        let _ = self.request.try_send((pins.to_vec(), group, active, load));
    }
    pub fn take(&self) -> Option<Snapshot> {
        self.samples.try_recv().ok()
    }
}
